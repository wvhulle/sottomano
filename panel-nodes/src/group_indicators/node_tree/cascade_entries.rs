use corredo::popovers::MenuItem;
use iced::Element;
use sottomano_surfaces::{indicator_group_key::IndicatorGroupKey, menu_handles::node_key::NodeKey};

pub struct CascadeGroup<'node, Message> {
    pub key: IndicatorGroupKey,
    pub group_row: Element<'node, Message>,
    pub rows: Vec<MenuItem<'node, Message>>,
}

impl<'node, Message: 'node> CascadeGroup<'node, Message> {
    #[must_use]
    pub fn with_rows_when_open(
        key: IndicatorGroupKey,
        group_row: Element<'node, Message>,
        open_submenus: &[NodeKey],
        rows: impl FnOnce() -> Vec<MenuItem<'node, Message>>,
    ) -> Self {
        let opened = open_submenus
            .iter()
            .any(|open_node| matches!(open_node, NodeKey::Group(open_group) if *open_group == key));
        let rows = if opened { rows() } else { Vec::new() };
        Self {
            key,
            group_row,
            rows,
        }
    }

    #[must_use]
    pub fn map<Lifted: 'node>(
        self,
        lift: impl Fn(Message) -> Lifted + Clone + 'node,
    ) -> CascadeGroup<'node, Lifted> {
        CascadeGroup {
            key: self.key,
            group_row: self.group_row.map(lift.clone()),
            rows: self
                .rows
                .into_iter()
                .map(|row| row.map(lift.clone()))
                .collect(),
        }
    }
}
