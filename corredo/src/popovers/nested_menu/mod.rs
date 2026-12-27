use std::{rc::Rc, time::Duration};

use iced::{Color, Element, Theme, border::Radius, widget::Space};

use crate::{
    popovers::{
        CascadeDirection, CascadeOrientation, MenuRowMetrics, NestedMenuAction, NestedMenuLayout,
        NestedMenuPresentation, NestedMenuState, NotchedPanelRegions, PopupGrowth,
        PublishedRegions, RegionsUnpublished, SubmenuConnector, cascade_row, regions_unpublished,
    },
    selection_scroll::ScrollPacing,
    theming::FrameStyle,
};

const DEFAULT_MORPH: Duration = Duration::from_millis(160);
const DEFAULT_REVEAL_DELAY: Duration = Duration::from_millis(180);
const DEFAULT_WHEEL_LINE_PX: f32 = 40.0;

mod accordion_rows;
mod cascading_panels;
mod keyboard_handler;
mod keyboard_moves;
mod menu_builder;
mod menu_entries;
mod submenu_header;

use keyboard_handler::{DeeperArrow, moved_by_keyboard};
use keyboard_moves::menu_key_moves;
use menu_builder::MenuBuilder;
pub use menu_entries::{BesideRow, MenuEntry, MenuItem, MenuSubmenu};
use menu_entries::{with_card_beside_selected, with_open_submenu_entries};
use submenu_header::text_caret;
pub use submenu_header::{CaretPointing, submenu_header_emphasis};

pub struct NestedMenuSurfaces<'view, Message> {
    pub primary: Element<'view, Message>,
    pub satellites: Vec<Element<'view, Message>>,
}

impl<'view, Message: 'view> NestedMenuSurfaces<'view, Message> {
    #[must_use]
    pub fn map<Mapped: 'view>(
        self,
        mapping: impl Fn(Message) -> Mapped + Clone + 'view,
    ) -> NestedMenuSurfaces<'view, Mapped> {
        NestedMenuSurfaces {
            primary: self.primary.map(mapping.clone()),
            satellites: self
                .satellites
                .into_iter()
                .map(|satellite| satellite.map(mapping.clone()))
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct NestedMenuStyle {
    pub submenu_frame: FrameStyle,
    pub side_card_frame: FrameStyle,
    pub morph: Duration,
    pub gap_to_parent_px: f32,
    pub submenu_connector: SubmenuConnector,
    pub fade_extent_px: f32,
    pub reveal_delay: Duration,
}

impl Default for NestedMenuStyle {
    fn default() -> Self {
        Self {
            submenu_frame: FrameStyle::default(),
            side_card_frame: FrameStyle::default(),
            morph: DEFAULT_MORPH,
            gap_to_parent_px: 0.0,
            submenu_connector: SubmenuConnector::default(),
            fade_extent_px: MenuRowMetrics::default().row_height_px,
            reveal_delay: DEFAULT_REVEAL_DELAY,
        }
    }
}

impl NestedMenuStyle {
    pub(crate) fn frame_corners(self) -> Radius {
        Radius::from(self.submenu_frame.corner_radius().top_left)
    }
}

pub(crate) type ActionReport<'view, SubmenuKey, Message> =
    Rc<dyn Fn(NestedMenuAction<SubmenuKey>) -> Message + 'view>;
pub(crate) type CaretGlyph<'view, Message> =
    Box<dyn Fn(CaretPointing, fn(&Theme) -> Color) -> Element<'view, Message> + 'view>;

pub struct NestedMenu<'view, SubmenuKey, Message, Publish = RegionsUnpublished<NotchedPanelRegions>>
{
    entries: Vec<MenuEntry<'view, SubmenuKey, Message>>,
    state: NestedMenuState<SubmenuKey>,
    presentation: NestedMenuPresentation,
    on_action: ActionReport<'view, SubmenuKey, Message>,
    caret: CaretGlyph<'view, Message>,
    chrome: MenuChrome,
    publish: Publish,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct MenuChrome {
    pub(crate) orientation: CascadeOrientation,
    pub(crate) metrics: MenuRowMetrics,
    pub(crate) style: NestedMenuStyle,
    pub(crate) wheel_line_px: f32,
    pub(crate) pacing: ScrollPacing,
    pub(crate) glide_decay: Duration,
}

pub fn nested_menu<'view, SubmenuKey: Clone + PartialEq, Message: 'view>(
    entries: impl IntoIterator<Item = MenuEntry<'view, SubmenuKey, Message>>,
    mut submenu_entries: impl FnMut(&SubmenuKey) -> Vec<MenuEntry<'view, SubmenuKey, Message>>,
    state: &NestedMenuState<SubmenuKey>,
    presentation: NestedMenuPresentation,
    on_action: impl Fn(NestedMenuAction<SubmenuKey>) -> Message + 'view,
) -> NestedMenu<'view, SubmenuKey, Message> {
    NestedMenu {
        entries: with_open_submenu_entries(
            entries.into_iter().collect(),
            &state.open_submenus,
            &mut submenu_entries,
        ),
        state: state.clone(),
        presentation,
        on_action: Rc::new(on_action),
        caret: Box::new(text_caret),
        chrome: MenuChrome {
            orientation: CascadeOrientation {
                direction: CascadeDirection::Rightward,
                growth: PopupGrowth::Downward,
            },
            metrics: MenuRowMetrics::default(),
            style: NestedMenuStyle::default(),
            wheel_line_px: DEFAULT_WHEEL_LINE_PX,
            pacing: ScrollPacing::Instant,
            glide_decay: Duration::ZERO,
        },
        publish: regions_unpublished,
    }
}

impl<'view, SubmenuKey, Message, Publish> NestedMenu<'view, SubmenuKey, Message, Publish> {
    fn with_chrome(self, chrome: MenuChrome) -> Self {
        Self { chrome, ..self }
    }

    #[must_use]
    pub fn beside_selected(self, card: BesideRow<'view, Message>) -> Self {
        let mut card = card;
        Self {
            entries: with_card_beside_selected(self.entries, &mut card),
            ..self
        }
    }

    #[must_use]
    pub fn metrics(self, metrics: MenuRowMetrics) -> Self {
        let chrome = MenuChrome {
            metrics,
            ..self.chrome
        };
        self.with_chrome(chrome)
    }

    #[must_use]
    pub fn orientation(self, orientation: CascadeOrientation) -> Self {
        let chrome = MenuChrome {
            orientation,
            ..self.chrome
        };
        self.with_chrome(chrome)
    }

    #[must_use]
    pub fn style(self, style: NestedMenuStyle) -> Self {
        let chrome = MenuChrome {
            style,
            ..self.chrome
        };
        self.with_chrome(chrome)
    }

    #[must_use]
    pub fn wheel_scrolling(self, wheel_line_px: f32, pacing: ScrollPacing) -> Self {
        let chrome = MenuChrome {
            wheel_line_px,
            pacing,
            ..self.chrome
        };
        self.with_chrome(chrome)
    }

    #[must_use]
    pub fn touchpad_glide(self, glide_decay: Duration) -> Self {
        let chrome = MenuChrome {
            glide_decay,
            ..self.chrome
        };
        self.with_chrome(chrome)
    }

    #[must_use]
    pub fn caret(
        self,
        caret: impl Fn(CaretPointing, fn(&Theme) -> Color) -> Element<'view, Message> + 'view,
    ) -> Self {
        Self {
            caret: Box::new(caret),
            ..self
        }
    }

    #[must_use]
    pub fn publishes_regions<Published>(
        self,
        publish: Published,
    ) -> NestedMenu<'view, SubmenuKey, Message, Published>
    where
        Published: Fn(&NotchedPanelRegions) -> PublishedRegions + Clone,
    {
        NestedMenu {
            entries: self.entries,
            state: self.state,
            presentation: self.presentation,
            on_action: self.on_action,
            caret: self.caret,
            chrome: self.chrome,
            publish,
        }
    }
}

impl<'view, SubmenuKey: Clone + PartialEq + 'view, Message: Clone + 'view, Publish>
    NestedMenu<'view, SubmenuKey, Message, Publish>
where
    Publish: Fn(&NotchedPanelRegions) -> PublishedRegions + Clone + 'view,
{
    #[must_use]
    pub fn surfaces(self) -> Option<NestedMenuSurfaces<'view, Message>> {
        let NestedMenu {
            entries,
            state,
            presentation,
            on_action,
            caret,
            chrome,
            publish,
        } = self;
        if entries.is_empty() {
            return None;
        }
        let key_moves = menu_key_moves(&entries, &state.open_submenus, &on_action);
        let deeper_arrow = match (presentation.layout, chrome.orientation.direction) {
            (NestedMenuLayout::Cascading, CascadeDirection::Leftward) => DeeperArrow::Left,
            (NestedMenuLayout::Cascading, CascadeDirection::Rightward)
            | (NestedMenuLayout::Accordion, _) => DeeperArrow::Right,
        };
        let builder = MenuBuilder {
            state,
            presentation,
            on_action,
            caret,
            chrome,
            publish,
        };
        let NestedMenuSurfaces {
            primary,
            satellites,
        } = match presentation.layout {
            NestedMenuLayout::Cascading => builder.cascading_surfaces(entries),
            NestedMenuLayout::Accordion => builder.accordion_surfaces(entries),
        };
        Some(NestedMenuSurfaces {
            primary: moved_by_keyboard(primary, key_moves, deeper_arrow),
            satellites,
        })
    }
}

impl<'view, SubmenuKey: Clone + PartialEq + 'view, Message: Clone + 'view, Publish>
    From<NestedMenu<'view, SubmenuKey, Message, Publish>> for Element<'view, Message>
where
    Publish: Fn(&NotchedPanelRegions) -> PublishedRegions + Clone + 'view,
{
    fn from(menu: NestedMenu<'view, SubmenuKey, Message, Publish>) -> Self {
        let orientation = menu.chrome.orientation;
        match menu.surfaces() {
            Some(NestedMenuSurfaces {
                primary,
                satellites,
            }) => cascade_row(primary, satellites, orientation),
            None => Space::new().into(),
        }
    }
}
