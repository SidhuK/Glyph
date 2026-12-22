pub fn interpolate(template: &str, values: &[(&str, String)]) -> String {
    let mut output = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        output.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else {
            output.push_str(&rest[start..]);
            return output;
        };
        let name = after[..end].trim();
        match values.iter().find(|(key, _)| *key == name) {
            Some((_, value)) => output.push_str(value),
            None => output.push_str(&rest[start..start + end + 4]),
        }
        rest = &after[end + 2..];
    }
    output.push_str(rest);
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_named_values_and_keeps_unknown_ones() {
        let values = [("name", "Inbox".to_owned()), ("count", "3".to_owned())];
        assert_eq!(
            interpolate("{{name}} has {{ count }} of {{total}}", &values),
            "Inbox has 3 of {{total}}"
        );
        assert_eq!(interpolate("open {{name", &values), "open {{name");
    }
}
