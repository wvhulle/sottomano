use iced::advanced::widget::Tree;

use crate::notification_toasts::toast_identity::ToastId;

#[derive(Default)]
pub(super) struct ChildOrder {
    keys: Vec<ToastId>,
}

impl ChildOrder {
    pub(super) fn rekey(&mut self, ids: &[ToastId], children: &mut Vec<Tree>) {
        if self.keys == ids {
            return;
        }
        let mut retired: Vec<Option<Tree>> = children.drain(..).map(Some).collect();
        *children = ids
            .iter()
            .map(|id| {
                self.keys
                    .iter()
                    .position(|key| key == id)
                    .and_then(|index| retired[index].take())
                    .unwrap_or_else(Tree::empty)
            })
            .collect();
        self.keys.clear();
        self.keys.extend_from_slice(ids);
    }
}
