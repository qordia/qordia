use qordia_core::{Classify, ErrorCode};
use qordia_manifest::{Issue, Issues};

use super::*;

#[test]
fn it_counts_and_lists_its_problems() {
    let issue = |path: &str| Issue::new(path, "it is wrong", "fix it");
    let one = ThemeError::from(issue("a"));
    assert_eq!(
        one.to_string(),
        format!("the theme has 1 problem\n{}", issue("a"))
    );
    let mut issues = Issues::default();
    issues.push(issue("a"));
    issues.push(issue("b"));
    let two = ThemeError::from(issues.finish::<()>(None).unwrap_err());
    assert!(two.to_string().starts_with("the theme has 2 problems\n"));
    assert_eq!(two.issues().len(), 2);
    assert_eq!(two.code(), ErrorCode::InvalidInput);
}
