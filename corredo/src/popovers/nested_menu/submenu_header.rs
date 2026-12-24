use iced::{
    Color, Element, Theme, mouse,
    widget::{mouse_area, text, text::Shaping},
};

use super::{MenuBuilder, MenuSubmenu, menu_builder::TrackedRow, menu_entries::EntriesBuilt};
use crate::{
    popovers::{
        CascadeDirection, MenuRowEmphasis, NestedMenuAction, NestedMenuLayout, NotchedPanelRegions,
        PublishedRegions,
        menu_row::{RowHoverReaction, SatelliteReach},
    },
    theming::secondary_text_color,
    transitions::ExpansionState,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaretPointing {
    Rightward,
    Leftward,
    Downward,
    Nowhere,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SubmenuContents {
    Entries,
    Nothing,
}

impl<SubmenuKey, Message> From<&MenuSubmenu<'_, SubmenuKey, Message>> for SubmenuContents {
    fn from(submenu: &MenuSubmenu<'_, SubmenuKey, Message>) -> Self {
        match submenu.entries_built {
            EntriesBuilt::Built if submenu.entries.is_empty() => SubmenuContents::Nothing,
            EntriesBuilt::Built | EntriesBuilt::Unbuilt => SubmenuContents::Entries,
        }
    }
}

#[must_use]
pub fn submenu_header_emphasis(
    layout: NestedMenuLayout,
    expansion_state: ExpansionState,
) -> MenuRowEmphasis {
    match (layout, expansion_state) {
        (NestedMenuLayout::Cascading, ExpansionState::Expanded) => MenuRowEmphasis::Selected,
        (NestedMenuLayout::Accordion, ExpansionState::Expanded) => MenuRowEmphasis::Opened,
        (_, ExpansionState::Collapsed) => MenuRowEmphasis::Plain,
    }
}

pub(super) fn text_caret<'view, Message: 'view>(
    pointing: CaretPointing,
    color: fn(&Theme) -> Color,
) -> Element<'view, Message> {
    let glyph = match pointing {
        CaretPointing::Rightward => "\u{25b8}",
        CaretPointing::Leftward => "\u{25c2}",
        CaretPointing::Downward => "\u{25be}",
        CaretPointing::Nowhere => "\u{2205}",
    };
    text(glyph)
        .shaping(Shaping::Advanced)
        .style(move |theme| text::Style {
            color: Some(color(theme)),
        })
        .into()
}

impl<'view, SubmenuKey: Clone + PartialEq + 'view, Message: Clone + 'view, Publish>
    MenuBuilder<'view, SubmenuKey, Message, Publish>
where
    Publish: Fn(&NotchedPanelRegions) -> PublishedRegions + Clone + 'view,
{
    pub(super) fn header_row(
        &self,
        header: Element<'view, Message>,
        path: &[SubmenuKey],
        expansion_state: ExpansionState,
        satellite_reach: SatelliteReach,
        submenu_contents: SubmenuContents,
    ) -> TrackedRow<'view, Message> {
        let layout = self.presentation.layout;
        let emphasis = match submenu_contents {
            SubmenuContents::Entries => submenu_header_emphasis(layout, expansion_state),
            SubmenuContents::Nothing => MenuRowEmphasis::Unavailable,
        };
        let caret = |pointing| {
            let shown_pointing = match submenu_contents {
                SubmenuContents::Entries => pointing,
                SubmenuContents::Nothing => CaretPointing::Nowhere,
            };
            (self.caret)(shown_pointing, secondary_text_color)
        };
        let (leading, trailing) = match (layout, self.chrome.orientation.direction, expansion_state)
        {
            (NestedMenuLayout::Cascading, CascadeDirection::Leftward, _) => {
                (vec![caret(CaretPointing::Leftward)], Vec::new())
            }
            (NestedMenuLayout::Cascading, CascadeDirection::Rightward, _)
            | (NestedMenuLayout::Accordion, _, ExpansionState::Collapsed) => {
                (Vec::new(), vec![caret(CaretPointing::Rightward)])
            }
            (NestedMenuLayout::Accordion, _, ExpansionState::Expanded) => {
                (Vec::new(), vec![caret(CaretPointing::Downward)])
            }
        };
        let (body, hover_reaction) = match (submenu_contents, layout) {
            (SubmenuContents::Nothing, _) => (
                mouse_area(header)
                    .interaction(mouse::Interaction::NotAllowed)
                    .into(),
                RowHoverReaction::Highlights,
            ),
            (SubmenuContents::Entries, NestedMenuLayout::Cascading) => {
                let reveal = (self.on_action)(NestedMenuAction::Opened(path.to_vec()));
                (
                    mouse_area(header)
                        .on_press(reveal.clone())
                        .interaction(mouse::Interaction::Pointer)
                        .into(),
                    RowHoverReaction::Reveals {
                        reveal,
                        satellite_reach,
                        reveal_delay: self.chrome.style.reveal_delay,
                    },
                )
            }
            (SubmenuContents::Entries, NestedMenuLayout::Accordion) => (
                mouse_area(header)
                    .on_press((self.on_action)(
                        self.state
                            .toggling(path, self.presentation.open_group_limit()),
                    ))
                    .interaction(mouse::Interaction::Pointer)
                    .into(),
                RowHoverReaction::Highlights,
            ),
        };
        TrackedRow {
            body,
            emphasis,
            leading,
            trailing,
            hover_reaction,
        }
    }
}
