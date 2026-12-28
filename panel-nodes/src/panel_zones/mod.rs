use iced::{Alignment, Element, widget::Row};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    desktop_panels::{panel_frame::PanelGroupFrames, panel_zone_items::PanelZoneItem},
    hover_cards::{HoverCardHost, HoverCardMessage, HoverTarget},
    icon_catalog::window_icons::WindowAssets,
    menu_handles::node_key::NodeKey,
};
use sottomano_toml_config::{Config, screen_edges::Position};

use crate::{
    group_indicators::node_tree::{Presence, ZoneMenu, panel_node::PanelNode},
    group_menus::{
        group_menu_state::{GroupMenuTopic, NodeStates},
        group_menu_view::{MenuHandleLook, TopicMenuNode},
    },
};

pub mod row_alert_lines;

use self::row_alert_lines::RowAlertLines;

#[derive(Clone, Copy)]
pub struct ZoneHandles<'parent> {
    pub group_menus: &'parent NodeStates,
    pub assets: WindowAssets<'parent>,
    pub alert_lines: &'parent RowAlertLines,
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
        handle_look: MenuHandleLook,
        on_handle_hover: impl Fn(HoverCardMessage) -> Message + 'parent,
        pinned_items: Element<'parent, Message>,
    ) -> Element<'parent, Message> {
        let menu_with_pins = PanelZoneItem::Group(
            TopicMenuNode {
                topic,
                group_menus: self.group_menus,
                config,
                assets: self.assets,
                handle_look,
                alert_lines: self.alert_lines.topic_lines(topic),
                handle_expansion: self
                    .hover_card
                    .menu_expansion(&HoverTarget::Node(NodeKey::Menu(topic)), self.output),
                hint_letters: self.hover_card.menu_hints.letters_on(self.output),
            }
            .panel_view(pinned_items, on_handle_hover),
        );
        match self.frames {
            PanelGroupFrames::SeparatePills(group_frame) => menu_with_pins.framed(&group_frame),
            PanelGroupFrames::SharedStrip => menu_with_pins.unframed(),
        }
    }

    pub fn zone_view<Zone>(
        self,
        zone: &'parent Zone,
        input: Zone::ChildInput<'parent>,
        config: &'parent Config,
        clock: Clock,
    ) -> Element<'parent, Zone::Message>
    where
        Zone: PanelNode<
                ChildKey: Copy + Into<GroupMenuTopic>,
                Child: ZoneMenu<Zone>,
                Message: From<HoverCardMessage>,
            >,
    {
        self.strip(
            config,
            zone.child_keys()
                .filter(|menu_key| zone[*menu_key].presence() == Presence::Listed)
                .map(|menu_key| {
                    let menu = &zone[menu_key];
                    self.menu_pill(
                        config,
                        menu_key.into(),
                        menu.handle_look(input),
                        Zone::Message::from,
                        menu.view(input, config, clock),
                    )
                }),
        )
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
