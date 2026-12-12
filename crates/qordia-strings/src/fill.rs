//! Placeholders in a string, each a name in braces such as `{count}`, filled with their values.

/// `text` with each `{name}` of `values` filled, in one pass, so a value that holds a `{name}`
/// stays as it is; a placeholder `values` does not name stays too.
#[must_use]
pub fn fill(text: &str, values: &[(&str, &str)]) -> String {
    let mut filled = String::with_capacity(text.len());
    let mut rest = text;
    // Each turn takes at least the `{` from the rest.
    while let Some((before, after)) = rest.split_once('{') {
        filled.push_str(before);
        let named = after.split_once('}').and_then(|(name, after)| {
            let (_, value) = values.iter().find(|(each, _)| *each == name)?;
            Some((*value, after))
        });
        let (value, after) = named.unwrap_or(("{", after));
        filled.push_str(value);
        rest = after;
    }
    filled.push_str(rest);
    filled
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_placeholder_is_filled_once_and_one_with_no_value_stays() {
        let values = [("app", "Chart {title}"), ("title", "Filled")];
        let filled = fill("{app}: {title} {count} {", &values);
        assert_eq!(filled, "Chart {title}: Filled {count} {");
    }
}
