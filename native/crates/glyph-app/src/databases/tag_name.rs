pub fn tag_name(tag: &str) -> &str {
    tag.strip_prefix('#').unwrap_or(tag)
}
