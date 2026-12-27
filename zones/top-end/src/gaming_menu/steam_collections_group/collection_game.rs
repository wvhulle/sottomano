use bytesize::ByteSize;
use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
};
use iced::Element;
use sottomano_compositor_model::program_launches::ProgramLaunch;
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    node_tree::{
        CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
        NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table, shown_hover_card::HoverCard},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    icon_catalog::drawable_icon_catalog::IconCatalog,
    indicator_group_key::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{menu_row_metrics::menu_metrics, status_look::StatusLook},
};
use sottomano_system_commands::steam_client_pages::SteamClientPage;
use sottomano_system_readings::steam_client_files::{
    steam_library_usage::SteamLibraryUsageSource, steam_log_lines::SteamAppId,
};
use sottomano_toml_config::Config;
use uom::si::f64::Ratio;

use super::super::steam_library_entries::{LibraryEntry, steam_game_icon_request};

pub struct CollectionGame {
    pub app_id: SteamAppId,
    pub app_name: String,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum CollectionGameMessage {
    OpenSteamPage,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for CollectionGameMessage {
    fn from(message: NodeStateMessage) -> Self {
        CollectionGameMessage::State(message)
    }
}

#[derive(Clone, Copy)]
pub struct CollectionGameFromParent<'parent> {
    pub library_entry: LibraryEntry<'parent>,
    pub library_share: Ratio,
    pub library: &'parent LatestSourceValue<SteamLibraryUsageSource>,
    pub icon_catalog: &'parent IconCatalog,
}

impl CollectionGame {
    fn icon_view<'node>(
        &self,
        config: &Config,
        icon_catalog: &IconCatalog,
    ) -> Element<'node, CollectionGameMessage> {
        icon_catalog
            .drawable_icon(&steam_game_icon_request(self.app_id))
            .view(config.theme.font.icon_size_px, config)
    }
}

fn share_view<'node>(
    config: &Config,
    library_share: Ratio,
) -> Element<'node, CollectionGameMessage> {
    Gauge::new(
        library_share,
        StatusLook::default(),
        config.theme.font.icon_size_px,
        config.theme.line_widths.fill_gauges,
    )
    .live(library_share)
    .into()
}

impl PanelNode for CollectionGame {
    type Message = CollectionGameMessage;
    type FromParent<'parent> = CollectionGameFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, CollectionGameMessage> {
        match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => self
                .gestures(config, from_parent)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| self.icon_view(config, from_parent.icon_catalog))
                        .value(share_view(config, from_parent.library_share))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                PanelItem::new(self.icon_view(config, from_parent.icon_catalog))
                    .pressed_by(self.gestures(config, from_parent))
                    .view(&self.state, parent_state, config)
            }
            DrawPlacement::Handle(_) => self.icon_view(config, from_parent.icon_catalog),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, CollectionGameMessage> {
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: "open this game's page in Steam".into(),
                response: GestureResponse::Sends(CollectionGameMessage::OpenSteamPage),
            }],
        }
    }

    fn update(
        &mut self,
        message: CollectionGameMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<CollectionGameMessage> {
        match message {
            CollectionGameMessage::OpenSteamPage => {
                ProgramLaunch::from(SteamClientPage::GameDetails(self.app_id)).into()
            }
            CollectionGameMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for CollectionGame {
    fn name(&self) -> NodeName {
        NodeName::Named(self.app_name.clone().into())
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let locale = config.calendar.locale;
        let installed_app = from_parent.library_entry.installed_app;
        let free_bytes = from_parent.library_entry.folder_usage.free_bytes;
        self.gestures(config, from_parent)
            .hover_card([from_parent.library.titled_section("Installed", |_| {
                SectionBody::from(dictionary_table([
                    LabeledValue::new(
                        "Folder",
                        installed_app.install_directory.display().to_string(),
                    ),
                    LabeledValue::new(
                        "Size",
                        Quantity::size(ByteSize::b(installed_app.size_on_disk_bytes))
                            .localized_text(locale),
                    ),
                    LabeledValue::new(
                        "Share of library",
                        Quantity::share(from_parent.library_share).localized_text(locale),
                    ),
                    LabeledValue::new(
                        "Free on its drive",
                        Quantity::size(ByteSize::b(free_bytes)).localized_text(locale),
                    ),
                    LabeledValue::new("App id", installed_app.app_id.number.to_string()),
                ]))
            })])
    }
}
