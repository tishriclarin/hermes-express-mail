//! Attachment presentation policy; never launches or writes files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presentation {
    PlainText,
    DownloadOnly,
}

/// Only explicitly declared plain text may be rendered, and only as inert text.
/// The caller must enforce byte limits and must not interpret markup or URLs.
pub fn presentation(content_type: &str, size: u64, limit: u64) -> Presentation {
    if size <= limit && content_type.trim().eq_ignore_ascii_case("text/plain") {
        Presentation::PlainText
    } else {
        Presentation::DownloadOnly
    }
}

/// Return a conservative display/export name. Never use this as a unique
/// storage key; export must use exclusive creation and explicit user consent.
pub fn safe_name(input: &str) -> String {
    let name: String = input
        .chars()
        .take(100)
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let name = name.trim_matches('.');
    if name.is_empty() {
        "attachment".into()
    } else {
        format!("attachment-{name}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_content_is_not_previewed() {
        for mime in ["text/html", "image/svg+xml", "application/pdf", ""] {
            assert_eq!(presentation(mime, 1, 100), Presentation::DownloadOnly);
        }
        assert_eq!(
            presentation("text/plain", 101, 100),
            Presentation::DownloadOnly
        );
        assert_eq!(
            presentation("TEXT/PLAIN", 100, 100),
            Presentation::PlainText
        );
    }

    #[test]
    fn names_are_conservative() {
        for input in [
            "../../secret",
            "C:\\Windows\\file",
            "CON",
            "a\u{202e}exe",
            "...",
        ] {
            let name = safe_name(input);
            assert!(name.starts_with("attachment"));
            assert!(name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')));
        }
    }
}
