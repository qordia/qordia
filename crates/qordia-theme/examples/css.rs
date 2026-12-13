//! What `cargo xtask codegen` needs from this crate to write `@qordia/theme`'s files, on stdout as
//! JSON: the default theme as a stylesheet, and each contract token's CSS custom property by its
//! path. Codegen runs it once it has written the types this crate builds on; run that instead.

use std::collections::BTreeMap;
use std::error::Error;
use std::io::Write as _;

use qordia_theme::{Layers, css_variable, default_theme, stylesheet};
use qordia_types::theme_contract::TOKENS;
use serde_json::json;

fn main() -> Result<(), Box<dyn Error>> {
    let default = default_theme()?;
    let variables: BTreeMap<&str, String> = TOKENS
        .iter()
        .map(|token| (token.path, css_variable(token.path)))
        .collect();
    let printed = json!({
        "stylesheet": stylesheet(&Layers::new(&default))?,
        "variables": variables,
    });
    std::io::stdout().write_all(printed.to_string().as_bytes())?;
    Ok(())
}
