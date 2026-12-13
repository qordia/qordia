//! The default theme built into the runtime.

use qordia_theme::{Mode, SystemLook, check, default_theme};
use qordia_types::theme_contract::TOKENS;

use crate::support::over_default;

#[test]
fn the_default_theme_loads_and_checks_clean() {
    let theme = default_theme().unwrap();
    assert_eq!(
        (theme.about().id(), theme.about().name()),
        ("qordia.default", "Qordia")
    );
    assert_eq!(
        theme.product(),
        "Qordia",
        "the runtime's name, as it names no other"
    );
    let report = check(&theme);
    assert_eq!(report.errors, vec![], "{report:#?}");
    assert_eq!(report.warnings, vec![], "{report:#?}");
}

#[test]
fn the_default_theme_fills_every_contract_token_in_every_mode() {
    for mode in Mode::ALL {
        let resolved = over_default(None, None, None, mode, &SystemLook::default()).unwrap();
        let tokens = resolved.tokens();
        for token in TOKENS {
            assert!(
                tokens.contains_key(token.path),
                "{} in {mode:?}",
                token.path
            );
        }
    }
}
