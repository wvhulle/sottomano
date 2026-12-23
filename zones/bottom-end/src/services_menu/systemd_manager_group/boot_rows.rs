use std::time::Duration;

use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{
    Alignment, Element,
    widget::{Space, row},
};
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::NodeAlert,
    indicator_drawing::{ReadoutBadge, badged},
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        NodeValue, PanelItem, PanelNode, Presence,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::shown_hover_card::HoverCard, latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::NodeName,
    localized_text::{localized_durations::duration_text, localized_quantities::Quantity},
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
        themed_text::panel_text,
    },
};
use sottomano_system_readings::{
    Source,
    systemd_units_journal::boot_timeline::{
        BootTimeline, BootTimelineSource, LoginStartup, PreviousBootComparison, SlowSystemUnits,
        SlowUserUnits,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::boot_timeline::{
    StartupUnitsTimeline, boot_timeline_section, login_startup_section, slow_system_units_section,
    slow_user_units_section,
};
use crate::services_menu::snapshot_presence;

pub const STARTUP_UNITS_NAME: &str = "Startup units";

const BOOT_TIMELINE_GLYPH: Phosphor = Phosphor::RocketLaunch(Weight::Regular);

fn boot_duration_severity(timeline: &BootTimeline) -> Severity {
    match &timeline.startup_comparison {
        PreviousBootComparison::Compared(comparison) => comparison.os_startup.severity,
        PreviousBootComparison::NoPreviousBoot => Severity::default(),
    }
}

pub fn boot_duration_alert(timeline: &BootTimeline) -> NodeAlert<NodeStateMessage> {
    NodeAlert::from(boot_duration_severity(timeline))
}

pub fn startup_units_alert(timeline: &BootTimeline) -> NodeAlert<NodeStateMessage> {
    NodeAlert::from(StartupUnitsTimeline { timeline }.state())
}

pub struct BootDuration {
    pub state: IndicatorState,
}

impl BootDuration {
    pub fn presence(boot: &LatestSourceValue<BootTimelineSource>) -> Presence {
        snapshot_presence(boot, |_timeline| Presence::Listed)
    }
}

impl PanelNode for BootDuration {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<BootTimelineSource>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &'node Config,
            boot: &'node LatestSourceValue<BootTimelineSource>,
            look: StatusLook,
        ) -> Element<'node, NodeStateMessage> {
            let locale = config.calendar.locale;
            NodeValue::from(boot).view(config, |timeline| {
                panel_text(
                    &config.theme.font,
                    match &timeline.startup_comparison {
                        PreviousBootComparison::Compared(comparison) => {
                            Quantity::signed_share(comparison.os_startup.change)
                                .localized_text(locale)
                        }
                        PreviousBootComparison::NoPreviousBoot => duration_text(
                            Duration::from_secs(timeline.phases.os_startup.total().as_secs()),
                            locale,
                        ),
                    },
                )
                .style(look.text_style())
                .into()
            })
        }

        fn icon_view<'node>(config: &Config, look: StatusLook) -> Element<'node, NodeStateMessage> {
            status_glyph(
                BOOT_TIMELINE_GLYPH.into(),
                look,
                config.theme.font.icon_size_px,
            )
        }

        let look = StatusLook {
            severity: from_parent
                .get()
                .map_or(Severity::Normal, boot_duration_severity),
            ..StatusLook::default()
        };
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config, look))
                    .value(value_view(config, from_parent, look))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, look))
                .value(value_view(config, from_parent, look))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent, look),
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

impl CardedNode for BootDuration {
    fn name(&self) -> NodeName {
        NodeName::fixed(BootTimelineSource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let boot = from_parent;
        self.gestures(config, from_parent).hover_card([
            boot.section(boot_timeline_section),
            boot.titled_section("After boot", |boot_timeline| {
                login_startup_section(&LoginStartup::from(boot_timeline))
            }),
        ])
    }
}

pub struct StartupUnits {
    pub state: IndicatorState,
}

impl StartupUnits {
    pub fn presence(boot: &LatestSourceValue<BootTimelineSource>) -> Presence {
        match NodeValue::from(boot).unlisted_while_missing() {
            NodeValue::Missing(cause) => cause.presence(),
            NodeValue::Fresh(_) | NodeValue::Stale(_) | NodeValue::Valueless => Presence::Listed,
        }
    }

    fn badge(boot: &LatestSourceValue<BootTimelineSource>) -> ReadoutBadge {
        match boot.get().map_or(0, |timeline| {
            StartupUnitsTimeline { timeline }.slow_unit_count()
        }) {
            0 => ReadoutBadge::Unbadged,
            count => ReadoutBadge::Counted(count),
        }
    }
}

impl PanelNode for StartupUnits {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<BootTimelineSource>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &'node Config,
            boot: &'node LatestSourceValue<BootTimelineSource>,
        ) -> Element<'node, NodeStateMessage> {
            NodeValue::from(boot)
                .unlisted_while_missing()
                .view(config, |_timeline| Space::new().into())
        }

        fn icon_view<'node>(config: &Config, look: StatusLook) -> Element<'node, NodeStateMessage> {
            status_glyph(
                Phosphor::Stack(Weight::Regular).into(),
                look,
                config.theme.font.icon_size_px,
            )
        }

        let look = from_parent
            .get()
            .map_or_else(StatusLook::default, |timeline| {
                StartupUnitsTimeline { timeline }.state()
            });
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config, look))
                    .value(value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(badged(
                config,
                row![icon_view(config, look), value_view(config, from_parent)]
                    .spacing(config.theme.spacing.item_gap)
                    .align_y(Alignment::Center)
                    .into(),
                StartupUnits::badge(from_parent),
                look,
            ))
            .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent),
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

impl CardedNode for StartupUnits {
    fn name(&self) -> NodeName {
        NodeName::fixed(STARTUP_UNITS_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let boot = from_parent;
        self.gestures(config, from_parent).hover_card([
            boot.titled_section("Slowest system units at boot", |boot_timeline| {
                slow_system_units_section(&SlowSystemUnits::from(boot_timeline))
            }),
            boot.titled_section("Slowest user units at login", |boot_timeline| {
                slow_user_units_section(&SlowUserUnits::from(boot_timeline))
            }),
        ])
    }
}
