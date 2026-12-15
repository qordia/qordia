//! The desk's theme: its layers merged, resolved for the mode shown, and adjusted to what the
//! system asks for.

use std::collections::BTreeMap;

use qordia_manifest::{Issue, Issues};
use qordia_types::theme_contract::TOKENS;
use serde_json::json;

use crate::alias;
use crate::color;
use crate::css;
use crate::error::ThemeError;
use crate::extend;
use crate::look::{Mode, SystemLook};
use crate::package::ThemePackage;
use crate::resolver::Modes;
use crate::tree::{TokenTree, place};
use crate::value::{TokenType, TokenValue};
use qordia_core::Srgb8;

/// Resolved tokens by path: each one's type and value.
pub(crate) type Tokens = BTreeMap<String, (TokenType, TokenValue)>;

/// The token a theme's accent follows the system's in.
const ACCENT: &str = "color.accent";

/// The layers of the desk's theme, lowest first.
#[derive(Clone, Copy, Debug)]
pub struct Layers<'a> {
    /// The default theme, built into the runtime.
    pub default: &'a ThemePackage,
    /// The theme the desk's manifest names.
    pub package: Option<&'a ThemePackage>,
    /// The manifest's `theme.overrides`, for every mode.
    pub desk: Option<&'a TokenTree>,
    /// The team's tokens, for every mode.
    pub team: Option<&'a TokenTree>,
}

impl<'a> Layers<'a> {
    /// The default theme alone.
    #[must_use]
    pub const fn new(default: &'a ThemePackage) -> Self {
        Self {
            default,
            package: None,
            desk: None,
            team: None,
        }
    }
}

/// Every token of the desk's theme in one mode: its type and value.
#[derive(Clone, Debug, PartialEq)]
pub struct Resolved {
    mode: Mode,
    pub(crate) tokens: Tokens,
}

impl Resolved {
    /// The mode it was resolved for.
    #[must_use]
    pub const fn mode(&self) -> Mode {
        self.mode
    }

    /// Each token's CSS value by its path, as pages get them.
    #[must_use]
    pub fn tokens(&self) -> BTreeMap<String, String> {
        let css = self
            .tokens
            .iter()
            .map(|(path, (_, value))| (path.clone(), value.css()));
        css.collect()
    }

    /// Each token's CSS value by its custom property, such as `--q-color-text`, as the desk sets
    /// them on its pages: by [`css::property`], unescaped.
    #[must_use]
    pub fn variables(&self) -> BTreeMap<String, String> {
        let named = self
            .tokens
            .iter()
            .map(|(path, (_, value))| (css::property(path), value.css()));
        named.collect()
    }

    /// Each token as a CSS custom property, one declaration a line, such as
    /// `--q-color-text: #1b1f24;`.
    #[must_use]
    pub fn declarations(&self) -> String {
        let variables = self.variables();
        let lines = variables
            .iter()
            .map(|(name, value)| format!("{}: {value};\n", css::escaped(name)));
        lines.collect()
    }

    /// The same with each font family that `renamed` holds, by its name in lower case, after its
    /// name there.
    pub(crate) fn renamed(mut self, renamed: &BTreeMap<String, String>) -> Self {
        for (_, value) in self.tokens.values_mut() {
            value.rename(renamed);
        }
        self
    }

    /// The same with every time 0, as when the system asks for less motion.
    pub(crate) fn still(mut self) -> Self {
        for (_, value) in self.tokens.values_mut() {
            value.still();
        }
        self
    }

    /// The colour of the token at `path` in sRGB, for native chrome, which has no alpha: a
    /// translucent colour as it shows over `color.surface`, as the theme's contrast check
    /// measures it. `None` when it is not a colour, or is a system colour in high contrast.
    #[must_use]
    pub fn srgb(&self, path: &str) -> Option<Srgb8> {
        let color = |path: &str| match self.tokens.get(path) {
            Some((_, TokenValue::Color(color))) => Some(color),
            _ => None,
        };
        let surface = color("color.surface").map_or([1.0; 3], color::Color::srgb);
        color(path).map(|top| Srgb8::from_unit(color::over(top, surface)))
    }
}

/// Resolves the desk's theme for `mode`: each layer's tokens for the mode, merged in order (a
/// later token replaces an earlier one whole), with `$extends` and aliases applied across the
/// merged tree. When the top theme follows the system's accent colour, the accent is a layer just
/// above that theme, so every alias of it follows, unless the manifest's overrides or the team's
/// tokens give `color.accent` themselves. Then, as `look` asks: every time 0 (less motion) and,
/// where the system forces its colours, every contract colour its system colour.
///
/// # Errors
///
/// [`ThemeError`] when the layers hold more than [`qordia_core::Limit::ThemeTokens`] tokens or groups, an alias
/// or `$extends` loops or names nothing, a value does not fit its type, or a contract token is
/// missing or of the wrong type.
pub fn resolve(layers: &Layers<'_>, mode: Mode, look: &SystemLook) -> Result<Resolved, ThemeError> {
    let mut issues = Issues::default();
    let tree = merged(layers, mode, look.dark, None);
    if !tree.within("theme", &mut issues) {
        return issues.finish(None).map_err(ThemeError::from);
    }
    let mut tokens = values(tree, "theme", &mut issues);
    let accent = follows(layers, mode, look).then(|| system_accent(&tokens, &look.accent));
    if let Some(accent) = accent.flatten() {
        issues = Issues::default();
        let tree = merged(layers, mode, look.dark, Some(&accent));
        tokens = values(tree, "theme", &mut issues);
    }
    contract(&tokens, "theme", &mut issues);
    clashes(&tokens, "theme", &mut issues);
    if forced(mode, look) {
        force_colors(&mut tokens);
    }
    let resolved = Resolved { mode, tokens };
    let resolved = if look.reduced_motion {
        resolved.still()
    } else {
        resolved
    };
    issues.finish(Some(resolved)).map_err(ThemeError::from)
}

/// The layers' tokens for `mode`, merged lowest first, with `accent` just above the theme.
fn merged(layers: &Layers<'_>, mode: Mode, dark: bool, accent: Option<&TokenTree>) -> TokenTree {
    let packages = [Some(layers.default), layers.package].into_iter().flatten();
    let themes = packages.map(|package| package.modes.tree(mode, dark));
    let mut tree = TokenTree::default();
    for layer in themes.chain(accent).chain(layers.desk).chain(layers.team) {
        tree.merge(layer);
    }
    tree
}

/// Whether the system's colours replace the theme's: in high contrast, unless the system asks only
/// for more contrast.
fn forced(mode: Mode, look: &SystemLook) -> bool {
    mode == Mode::HighContrast && !look.more_contrast
}

/// Whether the accent follows the system's: the top theme asks it to, the system does not force
/// its colours, and no override gives `color.accent`.
fn follows(layers: &Layers<'_>, mode: Mode, look: &SystemLook) -> bool {
    let overrides = [layers.desk, layers.team].into_iter().flatten();
    let overridden = overrides
        .into_iter()
        .any(|tree| tree.tokens.contains_key(ACCENT));
    let theme = layers.package.unwrap_or(layers.default);
    theme.system_accent() && !forced(mode, look) && !overridden
}

impl Modes {
    /// The tokens for `mode`: a theme without a high-contrast context gives its light or dark
    /// tokens, as the system is.
    pub(crate) fn tree(&self, mode: Mode, dark: bool) -> &TokenTree {
        let shown = if dark { &self.dark } else { &self.light };
        match mode {
            Mode::Light => &self.light,
            Mode::Dark => &self.dark,
            Mode::HighContrast => self.high_contrast.as_ref().unwrap_or(shown),
        }
    }
}

/// Every token of `tree` read: `$extends` applied, aliases replaced, types settled and values
/// checked against them. A token with a problem is reported and left out.
pub(crate) fn values(mut tree: TokenTree, at: &str, issues: &mut Issues) -> Tokens {
    extend::extend(&mut tree, at, issues);
    let settled = alias::settle(&tree, at, issues);
    let mut values = BTreeMap::new();
    for (path, token) in settled {
        match TokenValue::parse(token.kind, &token.value) {
            Ok(value) => {
                values.insert(path, (token.kind, value));
            }
            Err(problem) => {
                let fix = format!("give it a value of type `{}`", token.kind.name());
                issues.push(Issue::new(place(at, &path), problem, fix));
            }
        }
    }
    values
}

/// Reports each contract token `tokens` lacks, or has of another type.
pub(crate) fn contract(tokens: &Tokens, at: &str, issues: &mut Issues) {
    for token in TOKENS {
        let kind = TokenType::parse(token.kind);
        debug_assert!(
            kind.is_some(),
            "the contract's `{}` has no type of the format",
            token.path
        );
        match tokens.get(token.path) {
            None => {
                let fix = format!("add `{}`, a `{}`", token.path, token.kind);
                issues.push(Issue::new(
                    at,
                    format!("it has no `{}`, which Qordia's modules use", token.path),
                    fix,
                ));
            }
            Some((found, _)) if Some(*found) != kind => {
                let problem = format!(
                    "`{}` is a `{}`, not a `{}`",
                    token.path,
                    found.name(),
                    token.kind
                );
                issues.push(Issue::new(
                    place(at, token.path),
                    problem,
                    format!("make it a `{}`", token.kind),
                ));
            }
            Some(_) => {}
        }
    }
}

/// Reports two tokens with one CSS name, such as `color.textMuted` and `color.text-muted`.
pub(crate) fn clashes(tokens: &Tokens, at: &str, issues: &mut Issues) {
    let mut names: BTreeMap<String, &str> = BTreeMap::new();
    for path in tokens.keys() {
        let name = css::variable(path);
        if let Some(other) = names.insert(name.clone(), path) {
            let problem = format!("`{other}` and `{path}` have the same CSS name, {name}");
            issues.push(Issue::new(at, problem, "rename one of them"));
        }
    }
}

/// A layer that makes `color.accent` the first of the system's accent `shades` with a contrast
/// of 4.5:1 on `color.surface` of `tokens`, and the text on it black or white, whichever
/// contrasts more. `None`, so the theme's accent stays, when no shade has that contrast.
fn system_accent(tokens: &Tokens, shades: &[Srgb8]) -> Option<TokenTree> {
    const AA_TEXT: f64 = 4.5;
    let Some((_, TokenValue::Color(surface))) = tokens.get("color.surface") else {
        return None;
    };
    let surface = surface.srgb();
    let accent = *shades
        .iter()
        .find(|shade| color::contrast(shade.unit(), surface) >= AA_TEXT)?;
    let on = |text: Srgb8| color::contrast(accent.unit(), text.unit());
    let text = if on(Srgb8::WHITE) >= on(Srgb8::BLACK) {
        Srgb8::WHITE
    } else {
        Srgb8::BLACK
    };
    let token = |rgb: Srgb8| {
        let value = json!({ "colorSpace": "srgb", "components": rgb.unit() });
        json!({ "$type": "color", "$value": value })
    };
    let layer = json!({ "color": { "accent": token(accent), "textOnAccent": token(text) } });
    TokenTree::parse(&layer, "the system's accent").ok()
}

/// Makes every colour of the contract its CSS system colour. A theme's other colours keep
/// theirs: where pages use them, the browser's forced colours replace them.
fn force_colors(tokens: &mut Tokens) {
    for token in TOKENS {
        if let Some(name) = token.forced {
            tokens.insert(
                token.path.to_owned(),
                (TokenType::Color, TokenValue::SystemColor(name)),
            );
        }
    }
}

#[cfg(test)]
mod tests;
