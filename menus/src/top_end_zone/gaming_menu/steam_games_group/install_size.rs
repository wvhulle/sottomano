use bytesize::ByteSize;
use chrono::Locale;
use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{menu_row_metrics::menu_metrics, status_look::StatusLook},
};
use sottomano_toml_config::Config;

use super::{GameActivity, GameRowInput};
use crate::group_indicators::{
    gauge::Gauge,
    node_tree::{
        HoverCarded, IndicatorState, NodeAction, NodeCard, NodePlace, NodeStateMessage, PanelItem,
        PanelNode,
    },
};

pub(super) const INSTALL_SIZE_NAME: &str = "Install size";

pub(super) fn size_text(bytes: u64, locale: Locale) -> String {
    Quantity::size(ByteSize::b(bytes)).localized_text(locale)
}

pub struct InstallSizeRow {
    pub state: IndicatorState,
}

impl InstallSizeRow {
    pub fn value_view<'node>(
        config: &Config,
        activity: GameActivity<'_>,
    ) -> Element<'node, NodeStateMessage> {
        let share = activity.installed_game().library_share;
        Gauge::new(
            share,
            StatusLook::default(),
            config.theme.font.icon_size_px,
            config.theme.line_widths.fill_gauges,
        )
        .live(share)
        .into()
    }
}

impl PanelNode for InstallSizeRow {
    type Message = NodeStateMessage;
    type Input<'input> = GameRowInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: GameRowInput<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(Phosphor::HardDrives(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(Self::value_view(config, input.activity))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(icon_view(config))
                .value(Self::value_view(config, input.activity))
                .view(&self.state, config),
            NodePlace::Handle(_) => Self::value_view(config, input.activity),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message)
    }
}

impl HoverCarded for InstallSizeRow {
    type CardInput<'input> = GameRowInput<'input>;

    fn name(&self) -> NodeName {
        NodeName::fixed(INSTALL_SIZE_NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let activity = input.activity;
        let sections = {
            let locale = config.calendar.locale;
            let installed_game = activity.installed_game();
            let installed_app = installed_game.installed_app;
            vec![Section::new(
                "Installed",
                dictionary_table([
                    LabeledValue::new(
                        "Folder",
                        installed_app.install_directory.display().to_string(),
                    ),
                    LabeledValue::new(
                        "Share of library",
                        Quantity::share(installed_game.library_share).localized_text(locale),
                    ),
                    LabeledValue::new(
                        "Free on its drive",
                        size_text(installed_game.folder_usage.free_bytes, locale),
                    ),
                    LabeledValue::new("App id", installed_app.app_id.number.to_string()),
                ]),
            )]
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
