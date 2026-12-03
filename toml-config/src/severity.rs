use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Quiet,
    #[default]
    Normal,
    Good,
    Warning,
    Critical,
}

#[cfg(test)]
mod tests {
    use super::Severity;

    #[test]
    fn good_ranks_above_normal_and_below_warnings() {
        assert!(Severity::Quiet < Severity::Normal);
        assert!(Severity::Normal < Severity::Good);
        assert!(Severity::Good < Severity::Warning);
        assert!(Severity::Warning < Severity::Critical);
    }
}
