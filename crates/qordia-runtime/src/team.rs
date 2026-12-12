//! The team's defaults, as the desk starts: their file, from where the desk's manifest says and
//! policy lets it come, checked, then laid over the desk's settings, keys and theme.

use qordia_audit::{Event, Failure};
use qordia_core::Classify;
use qordia_manifest::{DeskTeam, Manifest, TeamDefaults, parse_team};
use qordia_modules::Registry;
use qordia_policy::Policies;
use qordia_strings::{Catalogs, Locale, Strings, StringsPackage};
use qordia_theme::{ThemeError, ThemeStack, TokenTree, default_theme};
use serde_json::{Map, Value};
use url::Url;

use crate::load::{Fetch, LoadError, Oversight, read_checked};
use crate::strings::desk_strings;

/// The team's defaults the desk's `manifest` names, once policy lets them come from where they
/// are, after any redirect, and they match the integrity that pins them, if any. `None` when the
/// manifest names none. The auditor records whether they loaded, and from where.
///
/// # Errors
///
/// Why they are refused, so the desk does without them.
pub async fn load_team(
    manifest: &Manifest,
    fetch: &impl Fetch,
    oversight: Oversight<'_>,
) -> Result<Option<TeamDefaults>, String> {
    let Some(team) = manifest.team() else {
        return Ok(None);
    };
    match team_file(team, fetch, oversight.policies).await {
        Ok((defaults, url)) => {
            oversight.audit.record(&Event::TeamLoaded { url: &url });
            Ok(Some(defaults))
        }
        Err(error) => {
            let reason = error.to_string();
            let why = Failure {
                code: error.code(),
                reason: &reason,
            };
            let url = &team.url;
            oversight.audit.record(&Event::TeamRejected { url, why });
            Err(reason)
        }
    }
}

/// The team's defaults, and where they came from after any redirect.
async fn team_file(
    team: &DeskTeam,
    fetch: &impl Fetch,
    policies: &Policies,
) -> Result<(TeamDefaults, Url), LoadError> {
    let pinned = team.integrity.is_some();
    let check = |url: &Url| policies.check_team(url, pinned);
    let loaded = read_checked(&team.url, check, fetch).await?;
    let location = team.url.clone();
    if team
        .integrity
        .as_ref()
        .is_some_and(|i| !i.matches(&loaded.body))
    {
        return Err(LoadError::TeamTampered { location });
    }
    let defaults =
        parse_team(&loaded.body).map_err(|source| LoadError::Team { location, source })?;
    Ok((defaults, loaded.url))
}

/// The desk's theme and strings, once what loads alongside its modules has: the one `theme`
/// loaded, or none when it is refused, with the team's defaults that `team` loaded laid over it
/// and over `modules`; and its strings with those of each of the string packages `strings`
/// loaded over them, whose locales `modules` offers. Adds what the desk does without to `left_out`, for people, each
/// also logged.
pub fn settle(
    modules: &mut Registry,
    theme: Result<Option<(ThemeStack, Catalogs)>, String>,
    strings: Vec<Result<StringsPackage, String>>,
    team: Result<Option<TeamDefaults>, String>,
    left_out: &mut Vec<String>,
) -> (Option<ThemeStack>, Strings) {
    let loaded = theme.unwrap_or_else(|reason| {
        tracing::warn!(%reason, "the desk's theme is left out");
        left_out.push(reason);
        None
    });
    let (mut theme, theirs) = loaded.unzip();
    let strings = desk_strings(theirs.unwrap_or_default(), strings, left_out);
    // Before the team's values, whose locale is one of these.
    modules.set_locales(strings.locales().map(Locale::as_str));
    left_out.extend(apply_team(team, modules, &mut theme));
    (theme, strings)
}

/// Gives `modules` the team's values for settings and keys for commands, and lays its tokens over
/// `theme`, or over the default theme when the desk has none, from the team's defaults that
/// `loaded`, if any. Returns what is left out, each also logged.
fn apply_team(
    loaded: Result<Option<TeamDefaults>, String>,
    modules: &mut Registry,
    theme: &mut Option<ThemeStack>,
) -> Vec<String> {
    let team = match loaded {
        Ok(Some(team)) => team,
        Ok(None) => return Vec::new(),
        Err(reason) => {
            tracing::warn!(%reason, "the team's defaults are left out");
            return vec![reason];
        }
    };
    let issues = modules.set_team(&team).into_iter();
    let mut left_out: Vec<String> = issues
        .map(|issue| format!("in the team's defaults, {issue}"))
        .collect();
    if let Err(error) = with_tokens(theme, team.theme) {
        left_out.push(format!("the team's theme is left out\n{error}"));
    }
    for reason in &left_out {
        tracing::warn!(%reason, "some of the team's defaults are left out");
    }
    left_out
}

/// Lays the team's `tokens` over `theme`, once they resolve in every mode, or leaves it be.
fn with_tokens(
    theme: &mut Option<ThemeStack>,
    tokens: Map<String, Value>,
) -> Result<(), ThemeError> {
    if tokens.is_empty() {
        return Ok(());
    }
    let team = TokenTree::parse(&Value::Object(tokens), "team.theme")?;
    let under = match theme.as_ref() {
        Some(stack) => stack.clone(),
        None => ThemeStack::plain(default_theme()?),
    };
    *theme = Some(under.with_team(team)?);
    Ok(())
}
