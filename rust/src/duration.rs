//! Port of `DurationMatcher.swift`.

/// Default tolerance in seconds (+/- 5 seconds).
pub const DEFAULT_TOLERANCE_SECONDS: i64 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DurationMatcher {
    tolerance_seconds: i64,
}

impl Default for DurationMatcher {
    fn default() -> Self {
        Self::new(DEFAULT_TOLERANCE_SECONDS)
    }
}

impl DurationMatcher {
    pub fn new(tolerance_seconds: i64) -> Self {
        Self { tolerance_seconds }
    }

    pub fn tolerance_seconds(&self) -> i64 {
        self.tolerance_seconds
    }

    /// True when the durations are within tolerance. A missing duration never filters.
    pub fn matches_within_tolerance(&self, d1: Option<i64>, d2: Option<i64>) -> bool {
        match (d1, d2) {
            (Some(a), Some(b)) => (a - b).abs() <= self.tolerance_seconds,
            _ => true,
        }
    }

    /// 1.0 for an exact match, linear decay to 0.0 at the tolerance edge, 0.0 beyond it.
    /// A missing duration is neutral (0.5).
    pub fn duration_score(&self, d1: Option<i64>, d2: Option<i64>) -> f64 {
        match (d1, d2) {
            (Some(a), Some(b)) => {
                let diff = (a - b).abs();
                if diff == 0 {
                    1.0
                } else if diff <= self.tolerance_seconds {
                    1.0 - diff as f64 / self.tolerance_seconds as f64
                } else {
                    0.0
                }
            }
            _ => 0.5,
        }
    }

    pub fn duration_difference(&self, d1: Option<i64>, d2: Option<i64>) -> Option<i64> {
        match (d1, d2) {
            (Some(a), Some(b)) => Some((a - b).abs()),
            _ => None,
        }
    }

    /// Stricter check for high-confidence matches: strict mode halves the tolerance
    /// (integer division, as in the Swift code).
    pub fn is_acceptable_difference(
        &self,
        d1: Option<i64>,
        d2: Option<i64>,
        strict_mode: bool,
    ) -> bool {
        match (d1, d2) {
            (Some(a), Some(b)) => {
                let tolerance = if strict_mode {
                    self.tolerance_seconds / 2
                } else {
                    self.tolerance_seconds
                };
                (a - b).abs() <= tolerance
            }
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_match_scores_one() {
        let m = DurationMatcher::default();
        assert!(m.matches_within_tolerance(Some(180), Some(180)));
        assert_eq!(m.duration_score(Some(180), Some(180)), 1.0);
    }

    #[test]
    fn within_tolerance_decays_linearly() {
        let m = DurationMatcher::default();
        assert!(m.matches_within_tolerance(Some(180), Some(183)));
        assert!((m.duration_score(Some(180), Some(183)) - 0.4).abs() < 1e-9);
    }

    #[test]
    fn outside_tolerance_scores_zero() {
        let m = DurationMatcher::default();
        assert!(!m.matches_within_tolerance(Some(180), Some(190)));
        assert_eq!(m.duration_score(Some(180), Some(190)), 0.0);
    }

    #[test]
    fn missing_duration_is_neutral() {
        let m = DurationMatcher::default();
        assert!(m.matches_within_tolerance(None, Some(180)));
        assert!(m.matches_within_tolerance(Some(180), None));
        assert_eq!(m.duration_score(None, Some(180)), 0.5);
        assert_eq!(m.duration_difference(None, Some(180)), None);
    }

    #[test]
    fn difference_is_absolute() {
        let m = DurationMatcher::default();
        assert_eq!(m.duration_difference(Some(190), Some(180)), Some(10));
    }

    #[test]
    fn strict_mode_halves_tolerance() {
        let m = DurationMatcher::default(); // tolerance 5, strict 2 (integer division)
        assert!(m.is_acceptable_difference(Some(180), Some(185), false));
        assert!(!m.is_acceptable_difference(Some(180), Some(185), true));
        assert!(m.is_acceptable_difference(Some(180), Some(182), true));
    }
}
