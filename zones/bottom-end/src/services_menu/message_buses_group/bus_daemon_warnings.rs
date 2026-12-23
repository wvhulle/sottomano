use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, alignment::Horizontal, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::{ReadoutBadge, badged},
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        PanelItem, PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, headed_table, shown_hover_card::HoverCard,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        latest_source_value::LatestSourceValue,
        value_cells::ValueCell,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_time::LocalizedTimeFormat,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
    },
};
use sottomano_system_readings::systemd_units_journal::journal_bus_daemon_warnings::{
    BusDaemonWarning, BusDaemonWarningsSource,
};
use sottomano_toml_config::Config;

pub const BUS_DAEMON_WARNINGS_NAME: &str = "Bus daemon warnings";

#[derive(Clone, Copy)]
pub struct DaemonWarningsFromParent<'parent> {
    pub session_daemon: &'parent LatestSourceValue<BusDaemonWarningsSource>,
    pub system_daemon: &'parent LatestSourceValue<BusDaemonWarningsSource>,
}

impl<'parent> DaemonWarningsFromParent<'parent> {
    fn all_warnings(self) -> impl Iterator<Item = &'parent BusDaemonWarning> {
        [self.session_daemon, self.system_daemon]
            .into_iter()
            .filter_map(LatestSourceValue::get)
            .flat_map(|warnings| warnings.iter())
    }

    fn status_look(self) -> StatusLook {
        StatusLook {
            severity: self
                .all_warnings()
                .map(|warning| warning.severity)
                .max()
                .unwrap_or_default(),
            ..StatusLook::default()
        }
    }

    fn badge(self) -> ReadoutBadge {
        match self.all_warnings().count() {
            0 => ReadoutBadge::Unbadged,
            total => ReadoutBadge::Counted(total),
        }
    }
}

fn warnings_section(warnings: &[BusDaemonWarning]) -> SectionBody {
    if warnings.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no warnings in the last hour".into()),
        };
    }
    SectionBody {
        caption: Caption::Uncaptioned,
        content: SectionContent::Table(headed_table(
            [ColumnHeading::titled("Message").align_x(Horizontal::Left)],
            warnings.iter().rev().map(|warning| {
                TableRecord::new(
                    ValueCell::Time {
                        at: warning.at.into(),
                        format: LocalizedTimeFormat::TimeOfDay,
                    },
                    warning.message.clone(),
                )
                .level(warning.severity)
            }),
        )),
    }
}

pub struct BusDaemonWarnings {
    pub state: IndicatorState,
}

impl PanelNode for BusDaemonWarnings {
    type Message = NodeStateMessage;
    type FromParent<'parent> = DaemonWarningsFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        let icon_view = move || -> Element<'node, NodeStateMessage> {
            status_glyph(
                Phosphor::WarningCircle(Weight::Regular).into(),
                from_parent.status_look(),
                config.theme.font.icon_size_px,
            )
        };
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view())
                    .value(Space::new())
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(badged(
                config,
                icon_view(),
                from_parent.badge(),
                from_parent.status_look(),
            ))
            .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => Space::new().into(),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
    }
}

impl CardedNode for BusDaemonWarnings {
    fn name(&self) -> NodeName {
        NodeName::fixed(BUS_DAEMON_WARNINGS_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent).hover_card([
            from_parent
                .session_daemon
                .titled_section("Session bus daemon", |warnings| warnings_section(warnings)),
            from_parent
                .system_daemon
                .titled_section("System bus daemon", |warnings| warnings_section(warnings)),
        ])
    }
}
