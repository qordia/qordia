//! The team's defaults, as the desk starts: their file, from where the desk's manifest says and
//! policy lets it come, checked, then laid over the desk's settings, keys and theme.

use std::collections::BTreeSet;
use std::path::Path;

use qordia_audit::{Event, Failure};
use qordia_core::{Classify, Limit};
use qordia_manifest::{Manifest, TeamDefaults, TeamFile, parse_team};
use qordia_modules::Registry;
use qordia_permissions::Principal;
use qordia_strings::{Catalogs, Locale, Strings, StringsPackage};
use qordia_theme::ThemeStack;
use url::Url;

use crate::load::{Fetch, Fetched, LoadError, Oversight, Package, read_checked};
use crate::pinned::{load_pinned, team_name};
use crate::runtime::{RoleDefaults, with_tokens};
use crate::strings::desk_strings;

/// The team's defaults that a desk loaded.
#[derive(Debug, Default, PartialEq)]
pub struct Team {
    /// Those for everyone.
    pub everyone: TeamDefaults,
    /// Those over them for some.
    pub roles: RoleDefaults,
    /// Why others are refused, so the desk does without them.
    pub refused: Vec<String>,
}

/// The team's defaults the desk's `manifest` names, once policy lets them come from where they
/// are, after any redirect, and they match the integrity that pins them, if any. A copy of those is
/// kept in `cache`, if the desk has one, and used while it matches. The auditor records whether each
/// file loaded, and from where.
pub async fn load_team(
    manifest: &Manifest,
    fetch: &impl Fetch,
    oversight: Oversight<'_>,
    cache: Option<&Path>,
) -> Team {
    let mut loaded = Team::default();
    let Some(team) = manifest.team() else {
        return loaded;
    };
    let roles = team.roles.iter().map(|(role, file)| (Some(role), file));
    let loads = [(None, &team.file)].into_iter().chain(roles);
    let loads =
        loads.map(async |(role, file)| (role, load_file(file, fetch, oversight, cache).await));
    for (role, defaults) in futures_util::future::join_all(loads).await {
        match (role, defaults) {
            (None, Ok(defaults)) => loaded.everyone = defaults,
            (Some(role), Ok(defaults)) => drop(loaded.roles.insert(role.clone(), defaults)),
            (_, Err(reason)) => loaded.refused.push(reason),
        }
    }
    loaded
}

/// The defaults in `file`, recorded, or why they are refused.
async fn load_file(
    file: &TeamFile,
    fetch: &impl Fetch,
    oversight: Oversight<'_>,
    cache: Option<&Path>,
) -> Result<TeamDefaults, String> {
    let policies = oversight.policies;
    let loaded = if let Some(integrity) = &file.integrity {
        let pinned = (&file.url, integrity, Package::Team);
        let copy = cache.map(|cache| cache.join(team_name(integrity)));
        let copy = (copy.as_deref(), Limit::ManifestBytes.max());
        let check = |url: &Url| Ok(policies.check_team(url, true)?);
        load_pinned(pinned, copy, fetch, || None, check).await
    } else {
        let check = |url: &Url| policies.check_team(url, false);
        read_checked(&file.url, check, fetch).await
    };
    match loaded.and_then(|loaded| parsed(&file.url, loaded)) {
        Ok((defaults, url)) => {
            oversight.audit.record(&Event::TeamLoaded { url: &url });
            Ok(defaults)
        }
        Err(error) => {
            let reason = error.to_string();
            let why = Failure {
                code: error.code(),
                reason: &reason,
            };
            let url = &file.url;
            oversight.audit.record(&Event::TeamRejected { url, why });
            Err(reason)
        }
    }
}

/// The defaults in the file at `url`, which `loaded`, and where they came from after any redirect.
fn parsed(url: &Url, loaded: Fetched) -> Result<(TeamDefaults, Url), LoadError> {
    let defaults = parse_team(&loaded.body).map_err(|source| LoadError::Team {
        location: url.clone(),
        source,
    })?;
    Ok((defaults, loaded.url))
}

/// The desk's theme and strings, once what loads alongside its modules has: the one `theme`
/// loaded, or none when it is refused, with the defaults of `team` for everyone laid over it and
/// over `modules`; and its strings with those of each of the string packages `strings` loaded over
/// them, whose locales `modules` offers. With them, the defaults for roles, without the tokens that
/// do not resolve. Adds what the desk does without to `left_out`, for people, each also logged.
pub fn settle(
    modules: &mut Registry,
    theme: Result<Option<(ThemeStack, Catalogs)>, String>,
    strings: Vec<Result<StringsPackage, String>>,
    mut team: Team,
    left_out: &mut Vec<String>,
) -> (Option<ThemeStack>, Strings, RoleDefaults) {
    let loaded = theme.unwrap_or_else(|reason| {
        tracing::warn!(%reason, "the desk's theme is left out");
        left_out.push(reason);
        None
    });
    let (mut theme, theirs) = loaded.unzip();
    let strings = desk_strings(theirs.unwrap_or_default(), strings, left_out);
    // Before the team's values, whose locale is one of these.
    modules.set_locales(strings.locales().map(Locale::as_str));
    let mut reasons = team.refused;
    reasons.extend(lay(
        &mut team.everyone,
        "the team's defaults",
        modules,
        &mut theme,
    ));
    for (role, defaults) in &mut team.roles {
        let whose = format!("the team's defaults for the role `{role}`");
        // As a user with this role alone has the desk.
        let theirs = BTreeSet::from([role.clone()]);
        let mut modules = modules.only(|loaded| Principal::Module(loaded).is_for(&theirs));
        let mut theme = theme.clone();
        reasons.extend(lay(defaults, &whose, &mut modules, &mut theme));
    }
    for reason in &reasons {
        tracing::warn!(%reason, "some of the team's defaults are left out");
    }
    left_out.extend(reasons);
    (theme, strings, team.roles)
}

/// Gives `modules` the values for settings and keys for commands of `team`, and lays its tokens over
/// `theme`, or over the default theme when the desk has none. Takes out of `team` the tokens that do
/// not resolve there. Returns what is left out, for people, who know the file as `whose`.
fn lay(
    team: &mut TeamDefaults,
    whose: &str,
    modules: &mut Registry,
    theme: &mut Option<ThemeStack>,
) -> Vec<String> {
    let issues = modules.add_team(team).into_iter();
    let mut left_out: Vec<String> = issues.map(|issue| format!("in {whose}, {issue}")).collect();
    if team.theme.is_empty() {
        return left_out;
    }
    match with_tokens(theme.as_ref(), &team.theme) {
        Ok(laid) => *theme = Some(laid),
        Err(error) => {
            left_out.push(format!("the theme in {whose} is left out\n{error}"));
            team.theme.clear();
        }
    }
    left_out
}
