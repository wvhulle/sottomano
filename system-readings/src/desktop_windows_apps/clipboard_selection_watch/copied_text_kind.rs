use std::path::{Path, PathBuf};

use url::Url;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CopiedTextKind {
    Link(Url),
    FilePath(PathBuf),
    Plain,
}

#[must_use]
pub fn classify_copied_text(text: &str) -> CopiedTextKind {
    let trimmed = text.trim();
    if trimmed.lines().count() != 1 {
        return CopiedTextKind::Plain;
    }
    if let Ok(link) = Url::parse(trimmed)
        && link.has_host()
    {
        return CopiedTextKind::Link(link);
    }
    let path = Path::new(trimmed);
    if !path.is_absolute() {
        return CopiedTextKind::Plain;
    }
    match path.try_exists() {
        Ok(true) => CopiedTextKind::FilePath(path.to_owned()),
        Ok(false) => CopiedTextKind::Plain,
        Err(stat_failure) => {
            tracing::debug!(path = %path.display(), error = %stat_failure, "copied path cannot be checked");
            CopiedTextKind::Plain
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_web_address_is_a_link() {
        assert!(matches!(
            classify_copied_text(" https://sottomano.work/guide/ \n"),
            CopiedTextKind::Link(_)
        ));
    }

    #[test]
    fn a_scheme_like_word_without_host_is_plain() {
        assert_eq!(
            classify_copied_text("note: remember"),
            CopiedTextKind::Plain
        );
    }

    #[test]
    fn several_lines_are_plain() {
        assert_eq!(
            classify_copied_text("https://a.example\nhttps://b.example"),
            CopiedTextKind::Plain
        );
    }
}
