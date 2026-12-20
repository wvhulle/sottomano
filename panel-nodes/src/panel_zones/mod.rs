use iced::{Alignment, Element, widget::Row};
use sottomano_surfaces::{
    desktop_panels::{panel_frame::PanelGroupFrames, panel_zone_items::PanelZoneItem},
    hover_cards::{HoverCardHost, HoverCardMessage, HoverTarget},
    icon_catalog::window_icons::WindowAssets,
    menu_handles::node_key::NodeKey,
};
use sottomano_toml_config::{Config, screen_edges::Position};

use crate::group_menus::{
    group_menu_state::{GroupMenuTopic, NodeStates},
    group_menu_view::{MenuHandleBadge, TopicMenuNode},
};

pub mod row_alert_summaries;

use self::row_alert_summaries::RowAlertSummaries;

#[derive(Clone, Copy)]
pub struct ZoneHandles<'parent> {
    pub group_menus: &'parent NodeStates,
    pub assets: WindowAssets<'parent>,
    pub alerts: &'parent RowAlertSummaries,
    pub hover_card: &'parent HoverCardHost,
    pub output: &'parent str,
    pub position: Position,
    pub frames: PanelGroupFrames,
}

impl<'parent> ZoneHandles<'parent> {
    pub fn menu_pill<Message: Clone + 'parent>(
        self,
        config: &'parent Config,
        topic: GroupMenuTopic,
        handle_badge: MenuHandleBadge,
        on_handle_hover: impl Fn(HoverCardMessage) -> Message + 'parent,
        pinned_items: Element<'parent, Message>,
    ) -> Element<'parent, Message> {
        let menu_with_pins = PanelZoneItem::Group(
            TopicMenuNode {
                topic,
                group_menus: self.group_menus,
                config,
                assets: self.assets,
                handle_badge,
                alerts: self.alerts.topic(topic),
                handle_expansion: self
                    .hover_card
                    .menu_expansion(&HoverTarget::Node(NodeKey::Menu(topic)), self.output),
                handle_engagement: self
                    .hover_card
                    .handle_engagement(&HoverTarget::Node(NodeKey::Menu(topic)), self.output),
                hint_letters: self.hover_card.menu_hints.letters_on(self.output),
            }
            .panel_view(pinned_items, on_handle_hover),
        );
        match self.frames {
            PanelGroupFrames::SeparatePills(group_frame) => menu_with_pins.framed(&group_frame),
            PanelGroupFrames::SharedStrip => menu_with_pins.unframed(),
        }
    }

    pub fn strip<Message: 'parent>(
        self,
        config: &Config,
        menu_pills: impl IntoIterator<Item = Element<'parent, Message>>,
    ) -> Element<'parent, Message> {
        let gap = match self.frames {
            PanelGroupFrames::SeparatePills(_) => config.theme.spacing.item_gap,
            PanelGroupFrames::SharedStrip => config.theme.spacing.group_gap,
        };
        Row::with_children(menu_pills)
            .spacing(gap)
            .align_y(Alignment::Center)
            .into()
    }
}
