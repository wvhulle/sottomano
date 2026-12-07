use std::time::Duration;

use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{
    Alignment, Element,
    widget::{Space, row},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::NodeName,
    localized_text::{localized_durations::duration_text, localized_quantities::Quantity},
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
        themed_text::panel_text,
    },
};
use sottomano_system_readings::{
    SnapshotSource,
    systemd_units_journal::boot_timeline::{BootTimeline, PreviousBootComparison},
};
use sottomano_toml_config::{Config, severity::Severity};

use super::boot_timeline::{StartupUnitsTimeline, boot_timeline_hover_card};
use crate::{
    bottom_end_zone::services_menu::snapshot_presence,
    group_indicators::{
        indicator_alert::NodeAlert,
        indicator_drawing::{ReadoutBadge, badged},
        node_tree::{
            HoverCarded, IndicatorState, NodeAction, NodeCard, NodePlace, NodeStateMessage,
            NodeValue, PanelItem, PanelNode, PlacedReading, Presence,
        },
        subscribed_snapshot::SubscribedSnapshot,
    },
};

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
    pub fn presence(&self, boot: &SubscribedSnapshot<BootTimeline>) -> Presence {
        snapshot_presence(boot, |_timeline| Presence::Listed)
    }
}

impl PanelNode for BootDuration {
    type Message = NodeStateMessage;
    type Input<'input> = PlacedReading<'input, SubscribedSnapshot<BootTimeline>>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, SubscribedSnapshot<BootTimeline>>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &'node Config,
            boot: &'node SubscribedSnapshot<BootTimeline>,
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
            severity: input
                .reading
                .get()
                .map_or(Severity::Normal, boot_duration_severity),
            ..StatusLook::default()
        };
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config, look))
                    .value(value_view(config, input.reading, look))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(icon_view(config, look))
                .value(value_view(config, input.reading, look))
                .view(&self.state, config),
            NodePlace::Handle(_) => value_view(config, input.reading, look),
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

impl HoverCarded for BootDuration {
    type CardInput<'input> = PlacedReading<'input, SubscribedSnapshot<BootTimeline>>;

    fn name(&self) -> NodeName {
        NodeName::fixed(BootTimeline::NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let boot = input.reading;
        let sections = { boot.sections_described_by(boot_timeline_hover_card) };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}

pub struct StartupUnits {
    pub state: IndicatorState,
}

impl StartupUnits {
    pub fn presence(&self, boot: &SubscribedSnapshot<BootTimeline>) -> Presence {
        match NodeValue::from(boot).unlisted_while_missing() {
            NodeValue::Missing(cause) => cause.presence,
            NodeValue::Fresh(_) | NodeValue::Stale(_) | NodeValue::Valueless => Presence::Listed,
        }
    }

    fn badge(&self, boot: &SubscribedSnapshot<BootTimeline>) -> ReadoutBadge {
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
    type Input<'input> = PlacedReading<'input, SubscribedSnapshot<BootTimeline>>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, SubscribedSnapshot<BootTimeline>>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &'node Config,
            boot: &'node SubscribedSnapshot<BootTimeline>,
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

        let look = input
            .reading
            .get()
            .map_or_else(StatusLook::default, |timeline| {
                StartupUnitsTimeline { timeline }.state()
            });
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config, look))
                    .value(value_view(config, input.reading))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(badged(
                config,
                row![icon_view(config, look), value_view(config, input.reading)]
                    .spacing(config.theme.spacing.item_gap)
                    .align_y(Alignment::Center)
                    .into(),
                self.badge(input.reading),
                look,
            ))
            .view(&self.state, config),
            NodePlace::Handle(_) => value_view(config, input.reading),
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

impl HoverCarded for StartupUnits {
    type CardInput<'input> = PlacedReading<'input, SubscribedSnapshot<BootTimeline>>;

    fn name(&self) -> NodeName {
        NodeName::fixed(STARTUP_UNITS_NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let boot = input.reading;
        let sections = 'sections: {
            let Some(timeline) = boot.get() else {
                break 'sections Vec::new();
            };
            boot.hover_card_with(StartupUnitsTimeline { timeline }.hover_card())
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
