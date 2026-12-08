use corredo::popovers::MenuItem;
use iced::Element;
use sottomano_surfaces::indicator_group_identity::IndicatorGroupIdentity;

pub struct CascadeGroup<'node, Message> {
    pub identity: IndicatorGroupIdentity,
    pub header: Element<'node, Message>,
    pub rows: Vec<MenuItem<'node, Message>>,
}

impl<'node, Message: 'node> CascadeGroup<'node, Message> {
    #[must_use]
    pub fn map<Lifted: 'node>(
        self,
        lift: impl Fn(Message) -> Lifted + Clone + 'node,
    ) -> CascadeGroup<'node, Lifted> {
        CascadeGroup {
            identity: self.identity,
            header: self.header.map(lift.clone()),
            rows: self
                .rows
                .into_iter()
                .map(|row| row.map(lift.clone()))
                .collect(),
        }
    }
}
