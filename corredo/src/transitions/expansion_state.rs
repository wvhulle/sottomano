#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExpansionState {
    Expanded,
    #[default]
    Collapsed,
}
