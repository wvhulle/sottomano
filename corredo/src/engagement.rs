#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Engagement {
    #[default]
    AtRest,
    Engaged,
}
