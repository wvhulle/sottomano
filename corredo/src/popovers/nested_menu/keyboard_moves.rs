use std::iter::once;

use super::{
    ActionReport, MenuEntry,
    menu_entries::{EntriesBuilt, KeyboardReach, MenuItem},
};
use crate::popovers::{MenuRowEmphasis, NestedMenuAction};

pub(super) struct MenuKeyMoves<Message> {
    pub(super) up: Vec<Message>,
    pub(super) down: Vec<Message>,
    pub(super) into: Vec<Message>,
    pub(super) out: Vec<Message>,
}

#[derive(Clone, Copy)]
enum KeyCursor {
    Nowhere,
    At { depth: usize, index: usize },
}

struct OpenLevels<'entries, 'view, SubmenuKey, Message> {
    levels: Vec<&'entries [MenuEntry<'view, SubmenuKey, Message>]>,
    open_path: Vec<SubmenuKey>,
}

fn reachable<SubmenuKey, Message>(entry: &MenuEntry<'_, SubmenuKey, Message>) -> bool {
    match entry {
        MenuEntry::Submenu(_) => true,
        MenuEntry::Item(MenuItem { reach, .. }) => matches!(reach, KeyboardReach::Selectable(_)),
        MenuEntry::Divider => false,
    }
}

fn selected_item<SubmenuKey, Message>(entry: &MenuEntry<'_, SubmenuKey, Message>) -> bool {
    match entry {
        MenuEntry::Item(MenuItem {
            emphasis, reach, ..
        }) => {
            *emphasis == MenuRowEmphasis::Selected && matches!(reach, KeyboardReach::Selectable(_))
        }
        MenuEntry::Submenu(_) | MenuEntry::Divider => false,
    }
}

impl<'entries, 'view, SubmenuKey: Clone + PartialEq, Message: Clone>
    OpenLevels<'entries, 'view, SubmenuKey, Message>
{
    fn resolved(
        entries: &'entries [MenuEntry<'view, SubmenuKey, Message>],
        open_submenus: &[SubmenuKey],
    ) -> Self {
        let deeper_levels = open_submenus.iter().scan(entries, |level, open_key| {
            let open_entries = level.iter().find_map(|entry| match entry {
                MenuEntry::Submenu(submenu)
                    if submenu.key == *open_key && submenu.entries_built == EntriesBuilt::Built =>
                {
                    Some(submenu.entries.as_slice())
                }
                MenuEntry::Submenu(_) | MenuEntry::Item(_) | MenuEntry::Divider => None,
            })?;
            *level = open_entries;
            Some(open_entries)
        });
        let levels: Vec<_> = once(entries).chain(deeper_levels).collect();
        let open_path = open_submenus[..levels.len() - 1].to_vec();
        Self { levels, open_path }
    }

    fn cursor(&self) -> KeyCursor {
        let deepest = self.levels.len() - 1;
        if let Some(index) = self.levels[deepest].iter().position(selected_item) {
            return KeyCursor::At {
                depth: deepest,
                index,
            };
        }
        let Some(open_key) = self.open_path.last() else {
            return KeyCursor::Nowhere;
        };
        self.levels[deepest - 1]
            .iter()
            .position(
                |entry| matches!(entry, MenuEntry::Submenu(submenu) if submenu.key == *open_key),
            )
            .map_or(KeyCursor::Nowhere, |index| KeyCursor::At {
                depth: deepest - 1,
                index,
            })
    }

    fn opened(
        &self,
        on_action: &ActionReport<'view, SubmenuKey, Message>,
        kept_depth: usize,
    ) -> Message {
        on_action(NestedMenuAction::Opened(
            self.open_path[..kept_depth].to_vec(),
        ))
    }

    fn select(
        &self,
        on_action: &ActionReport<'view, SubmenuKey, Message>,
        depth: usize,
        index: usize,
    ) -> Vec<Message> {
        match &self.levels[depth][index] {
            MenuEntry::Submenu(submenu) => vec![on_action(NestedMenuAction::Opened(
                self.open_path[..depth]
                    .iter()
                    .cloned()
                    .chain(once(submenu.key.clone()))
                    .collect(),
            ))],
            MenuEntry::Item(MenuItem {
                reach: KeyboardReach::Selectable(selection),
                ..
            }) => {
                if self.open_path.len() > depth {
                    vec![self.opened(on_action, depth), selection.clone()]
                } else {
                    vec![selection.clone()]
                }
            }
            MenuEntry::Item(_) | MenuEntry::Divider => Vec::new(),
        }
    }

    fn select_first_where(
        &self,
        on_action: &ActionReport<'view, SubmenuKey, Message>,
        depth: usize,
        candidates: impl Iterator<Item = usize>,
    ) -> Vec<Message> {
        let level = self.levels[depth];
        candidates
            .into_iter()
            .find(|candidate| reachable(&level[*candidate]))
            .map_or_else(Vec::new, |index| self.select(on_action, depth, index))
    }

    fn moves_from(
        &self,
        on_action: &ActionReport<'view, SubmenuKey, Message>,
        depth: usize,
        index: usize,
    ) -> MenuKeyMoves<Message> {
        let level_length = self.levels[depth].len();
        let into = match &self.levels[depth][index] {
            MenuEntry::Submenu(_) if depth + 1 < self.levels.len() => {
                self.select_first_where(on_action, depth + 1, 0..self.levels[depth + 1].len())
            }
            MenuEntry::Submenu(_) | MenuEntry::Item(_) | MenuEntry::Divider => Vec::new(),
        };
        let out = match (&self.levels[depth][index], depth) {
            (MenuEntry::Item(_), 0) | (MenuEntry::Divider, _) => Vec::new(),
            (MenuEntry::Item(_), _) => vec![
                self.opened(on_action, depth - 1),
                self.opened(on_action, depth),
            ],
            (MenuEntry::Submenu(_), _) => vec![self.opened(on_action, depth)],
        };
        MenuKeyMoves {
            up: self.select_first_where(on_action, depth, (0..index).rev()),
            down: self.select_first_where(on_action, depth, index + 1..level_length),
            into,
            out,
        }
    }
}

pub(super) fn menu_key_moves<'view, SubmenuKey: Clone + PartialEq, Message: Clone>(
    entries: &[MenuEntry<'view, SubmenuKey, Message>],
    open_submenus: &[SubmenuKey],
    on_action: &ActionReport<'view, SubmenuKey, Message>,
) -> MenuKeyMoves<Message> {
    let open_levels = OpenLevels::resolved(entries, open_submenus);
    match open_levels.cursor() {
        KeyCursor::At { depth, index } => open_levels.moves_from(on_action, depth, index),
        KeyCursor::Nowhere => {
            let top_length = entries.len();
            let first = open_levels.select_first_where(on_action, 0, 0..top_length);
            MenuKeyMoves {
                up: open_levels.select_first_where(on_action, 0, (0..top_length).rev()),
                down: first.clone(),
                into: first,
                out: Vec::new(),
            }
        }
    }
}
