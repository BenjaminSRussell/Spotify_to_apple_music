//! Port of `ISRCMatcher.swift`.

/// Score returned for an ISRC match. Not 1.0, because metadata can still differ
/// (for example, a different version of the same recording).
pub const ISRC_MATCH_SCORE: f64 = 0.95;

#[derive(Debug, Default, Clone, Copy)]
pub struct IsrcMatcher;

impl IsrcMatcher {
    pub fn new() -> Self {
        Self
    }

    /// True when both ISRCs are present, non-empty, and equal ignoring case.
    pub fn has_matching_isrc(&self, isrc1: Option<&str>, isrc2: Option<&str>) -> bool {
        match (non_empty(isrc1), non_empty(isrc2)) {
            (Some(a), Some(b)) => a.to_lowercase() == b.to_lowercase(),
            _ => false,
        }
    }

    pub fn match_score(&self, isrc1: Option<&str>, isrc2: Option<&str>) -> f64 {
        if self.has_matching_isrc(isrc1, isrc2) {
            ISRC_MATCH_SCORE
        } else {
            0.0
        }
    }

    /// ISRC format `CC-XXX-YY-NNNNN`: 12 characters once dashes are removed,
    /// all uppercase ASCII letters or digits.
    pub fn is_valid_isrc(&self, isrc: &str) -> bool {
        let cleaned: String = isrc.chars().filter(|c| *c != '-').collect();
        cleaned.chars().count() == 12
            && cleaned
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
    }
}

fn non_empty(s: Option<&str>) -> Option<&str> {
    s.filter(|v| !v.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matching_isrc_is_case_insensitive() {
        let m = IsrcMatcher;
        assert!(m.has_matching_isrc(Some("USRC17607839"), Some("usrc17607839")));
        assert_eq!(
            m.match_score(Some("USRC17607839"), Some("USRC17607839")),
            0.95
        );
    }

    #[test]
    fn missing_or_empty_isrc_never_matches() {
        let m = IsrcMatcher;
        assert!(!m.has_matching_isrc(None, Some("USRC17607839")));
        assert!(!m.has_matching_isrc(Some(""), Some("")));
        assert_eq!(
            m.match_score(Some("USRC17607839"), Some("GBAYE0601498")),
            0.0
        );
    }

    #[test]
    fn validates_isrc_format() {
        let m = IsrcMatcher;
        assert!(m.is_valid_isrc("US-RC1-76-07839"));
        assert!(m.is_valid_isrc("USRC17607839"));
        assert!(!m.is_valid_isrc("usrc17607839"));
        assert!(!m.is_valid_isrc("USRC1760783"));
    }
}
