// Keep the display suffix in sync with flutter/lib/utils/about_version.dart.
pub(crate) fn display(upstream: &str) -> String {
    format_version(upstream, option_env!("RUSTDESK_WS_TAG").unwrap_or_default())
}

fn format_version(upstream: &str, tag: &str) -> String {
    let project = tag
        .strip_prefix('v')
        .filter(|s| s.starts_with(|c: char| c.is_ascii_digit()))
        .unwrap_or(tag);
    let project = if project.is_empty() { "dev" } else { project };
    format!("{upstream}-{project}")
}

#[cfg(test)]
mod tests {
    use super::format_version;

    #[test]
    fn version_matches_about() {
        assert_eq!(format_version("1.5.5", "v0.0.8"), "1.5.5-0.0.8");
        assert_eq!(format_version("1.1.17", "0.1.0-rc.1"), "1.1.17-0.1.0-rc.1");
        assert_eq!(format_version("1.5.5", ""), "1.5.5-dev");
    }
}
