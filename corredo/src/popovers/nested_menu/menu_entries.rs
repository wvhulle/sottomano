use std::mem;

use iced::Element;

use crate::popovers::MenuRowEmphasis;

pub enum MenuEntry<'view, SubmenuKey, Message> {
    Item(MenuItem<'view, Message>),
    Divider,
    Submenu(MenuSubmenu<'view, SubmenuKey, Message>),
}

impl<'view, SubmenuKey, Message> From<MenuItem<'view, Message>>
    for MenuEntry<'view, SubmenuKey, Message>
{
    fn from(item: MenuItem<'view, Message>) -> Self {
        MenuEntry::Item(item)
    }
}

impl<'view, SubmenuKey, Message> From<MenuSubmenu<'view, SubmenuKey, Message>>
    for MenuEntry<'view, SubmenuKey, Message>
{
    fn from(submenu: MenuSubmenu<'view, SubmenuKey, Message>) -> Self {
        MenuEntry::Submenu(submenu)
    }
}

type RowWrapper<'view, Message> =
    Box<dyn for<'row> FnOnce(Element<'row, Message>) -> Element<'row, Message> + 'view>;

pub(super) enum RowWrapping<'view, Message> {
    Bare,
    Wrapped(RowWrapper<'view, Message>),
}

impl<'view, Message> RowWrapping<'view, Message> {
    pub(super) fn applied(self, row: Element<'view, Message>) -> Element<'view, Message> {
        match self {
            RowWrapping::Bare => row,
            RowWrapping::Wrapped(wrapper) => wrapper(row),
        }
    }
}

pub enum BesideRow<'view, Message> {
    Nothing,
    Card(Element<'view, Message>),
}

pub(super) enum KeyboardReach<Message> {
    Unreachable,
    Selectable(Message),
}

pub struct MenuItem<'view, Message> {
    pub(super) body: Element<'view, Message>,
    pub(super) emphasis: MenuRowEmphasis,
    pub(super) beside: BesideRow<'view, Message>,
    pub(super) wrapping: RowWrapping<'view, Message>,
    pub(super) reach: KeyboardReach<Message>,
}

impl<'view, Message> MenuItem<'view, Message> {
    #[must_use]
    pub fn new(body: impl Into<Element<'view, Message>>, emphasis: MenuRowEmphasis) -> Self {
        Self {
            body: body.into(),
            emphasis,
            beside: BesideRow::Nothing,
            wrapping: RowWrapping::Bare,
            reach: KeyboardReach::Unreachable,
        }
    }

    #[must_use]
    pub fn selected_by(self, selection: Message) -> Self {
        Self {
            reach: KeyboardReach::Selectable(selection),
            ..self
        }
    }

    #[must_use]
    pub fn beside(self, card: impl Into<Element<'view, Message>>) -> Self {
        Self {
            beside: BesideRow::Card(card.into()),
            ..self
        }
    }

    #[must_use]
    pub fn map<Lifted: 'view>(
        self,
        lift: impl Fn(Message) -> Lifted + Clone + 'view,
    ) -> MenuItem<'view, Lifted>
    where
        Message: 'view,
    {
        MenuItem {
            body: self.wrapping.applied(self.body).map(lift.clone()),
            emphasis: self.emphasis,
            beside: match self.beside {
                BesideRow::Nothing => BesideRow::Nothing,
                BesideRow::Card(card) => BesideRow::Card(card.map(lift.clone())),
            },
            wrapping: RowWrapping::Bare,
            reach: match self.reach {
                KeyboardReach::Unreachable => KeyboardReach::Unreachable,
                KeyboardReach::Selectable(selection) => KeyboardReach::Selectable(lift(selection)),
            },
        }
    }

    #[must_use]
    pub fn wrapped(
        self,
        wrapper: impl for<'row> FnOnce(Element<'row, Message>) -> Element<'row, Message> + 'view,
    ) -> Self {
        Self {
            wrapping: RowWrapping::Wrapped(Box::new(wrapper)),
            ..self
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum EntriesBuilt {
    Built,
    Unbuilt,
}

pub struct MenuSubmenu<'view, SubmenuKey, Message> {
    pub(super) key: SubmenuKey,
    pub(super) opening_row: Element<'view, Message>,
    pub(super) entries: Vec<MenuEntry<'view, SubmenuKey, Message>>,
    pub(super) entries_built: EntriesBuilt,
}

impl<'view, SubmenuKey, Message> MenuSubmenu<'view, SubmenuKey, Message> {
    #[must_use]
    pub fn new(key: SubmenuKey, opening_row: impl Into<Element<'view, Message>>) -> Self {
        Self {
            key,
            opening_row: opening_row.into(),
            entries: Vec::new(),
            entries_built: EntriesBuilt::Unbuilt,
        }
    }

    #[must_use]
    pub fn empty(key: SubmenuKey, opening_row: impl Into<Element<'view, Message>>) -> Self {
        Self {
            key,
            opening_row: opening_row.into(),
            entries: Vec::new(),
            entries_built: EntriesBuilt::Built,
        }
    }
}

pub(super) fn with_open_submenu_entries<'view, SubmenuKey: PartialEq, Message>(
    entries: Vec<MenuEntry<'view, SubmenuKey, Message>>,
    open_submenus: &[SubmenuKey],
    submenu_entries: &mut impl FnMut(&SubmenuKey) -> Vec<MenuEntry<'view, SubmenuKey, Message>>,
) -> Vec<MenuEntry<'view, SubmenuKey, Message>> {
    entries
        .into_iter()
        .map(|entry| match entry {
            MenuEntry::Submenu(submenu)
                if submenu.entries_built == EntriesBuilt::Unbuilt
                    && open_submenus.contains(&submenu.key) =>
            {
                let produced_entries = submenu_entries(&submenu.key);
                MenuEntry::Submenu(MenuSubmenu {
                    entries: with_open_submenu_entries(
                        produced_entries,
                        open_submenus,
                        submenu_entries,
                    ),
                    entries_built: EntriesBuilt::Built,
                    ..submenu
                })
            }
            MenuEntry::Item(_) | MenuEntry::Divider | MenuEntry::Submenu(_) => entry,
        })
        .collect()
}

pub(super) fn with_card_beside_selected<'view, SubmenuKey, Message>(
    entries: Vec<MenuEntry<'view, SubmenuKey, Message>>,
    card: &mut BesideRow<'view, Message>,
) -> Vec<MenuEntry<'view, SubmenuKey, Message>> {
    entries
        .into_iter()
        .map(|entry| match entry {
            MenuEntry::Item(item) if item.emphasis == MenuRowEmphasis::Selected => {
                MenuEntry::Item(MenuItem {
                    beside: match mem::replace(card, BesideRow::Nothing) {
                        BesideRow::Card(taken_card) => BesideRow::Card(taken_card),
                        BesideRow::Nothing => item.beside,
                    },
                    ..item
                })
            }
            MenuEntry::Submenu(submenu) => MenuEntry::Submenu(MenuSubmenu {
                entries: with_card_beside_selected(submenu.entries, card),
                ..submenu
            }),
            MenuEntry::Item(_) | MenuEntry::Divider => entry,
        })
        .collect()
}

pub(super) fn without_redundant_dividers<SubmenuKey, Message>(
    entries: Vec<MenuEntry<'_, SubmenuKey, Message>>,
) -> Vec<MenuEntry<'_, SubmenuKey, Message>> {
    let mut kept = entries.into_iter().fold(Vec::new(), |mut kept, entry| {
        let leading_divider = matches!(entry, MenuEntry::Divider)
            && kept
                .last()
                .is_none_or(|last| matches!(last, MenuEntry::Divider));
        if !leading_divider {
            kept.push(entry);
        }
        kept
    });
    if kept
        .last()
        .is_some_and(|last| matches!(last, MenuEntry::Divider))
    {
        kept.pop();
    }
    kept
}

impl<'view, SubmenuKey, Message: 'view> MenuEntry<'view, SubmenuKey, Message> {
    #[must_use]
    pub fn map<Lifted: 'view>(
        self,
        lift: impl Fn(Message) -> Lifted + Clone + 'view,
    ) -> MenuEntry<'view, SubmenuKey, Lifted> {
        match self {
            MenuEntry::Item(item) => MenuEntry::Item(item.map(lift)),
            MenuEntry::Divider => MenuEntry::Divider,
            MenuEntry::Submenu(submenu) => MenuEntry::Submenu(MenuSubmenu {
                key: submenu.key,
                opening_row: submenu.opening_row.map(lift.clone()),
                entries: submenu
                    .entries
                    .into_iter()
                    .map(|entry| entry.map(lift.clone()))
                    .collect(),
                entries_built: submenu.entries_built,
            }),
        }
    }
}
