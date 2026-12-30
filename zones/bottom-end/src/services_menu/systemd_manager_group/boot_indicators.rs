use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
    time::Duration,
};

use corredo::popovers::ControlledValue;
use iced::{
    Alignment, Element,
    widget::{Space, row},
};
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::{ReadoutBadge, badged},
    node_tree::{
        ChildEvent, ChildState, IndicatorNode, NodeAction, NodeValue, Presence, SectionNode,
        panel_node::PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_keys::systemd_indicators::SystemdIndicatorKey,
    localized_text::{localized_durations::duration_text, localized_quantities::Quantity},
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook, themed_text::panel_text},
};
use sottomano_system_readings::{
    Source,
    systemd_units_journal::boot_timeline::{
        BootTimeline, BootTimelineSource, LoginStartup, PreviousBootComparison, SlowSystemUnits,
        SlowUserUnits,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{
    SystemdIndicatorMessage, SystemdInput, SystemdManagerGroup,
    boot_timeline::{
        StartupUnitsTimeline, boot_timeline_section, login_startup_section,
        slow_system_units_section, slow_user_units_section,
    },
};

fn boot_duration_severity(timeline: &BootTimeline) -> Severity {
    match &timeline.startup_comparison {
        PreviousBootComparison::Compared(comparison) => comparison.os_startup.severity,
        PreviousBootComparison::NoPreviousBoot => Severity::default(),
    }
}

fn startup_units_severity(timeline: &BootTimeline) -> Severity {
    StartupUnitsTimeline { timeline }.state().severity
}

fn boot_duration_look(boot: &LatestSourceValue<BootTimelineSource>) -> StatusLook {
    StatusLook {
        severity: boot.get().map_or(Severity::Normal, boot_duration_severity),
        ..StatusLook::default()
    }
}

fn startup_units_look(boot: &LatestSourceValue<BootTimelineSource>) -> StatusLook {
    boot.get().map_or_else(StatusLook::default, |timeline| {
        StartupUnitsTimeline { timeline }.state()
    })
}

fn slow_units_badge(boot: &LatestSourceValue<BootTimelineSource>) -> ReadoutBadge {
    match boot.get().map_or(0, |timeline| {
        StartupUnitsTimeline { timeline }.slow_unit_count()
    }) {
        0 => ReadoutBadge::Unbadged,
        count => ReadoutBadge::Counted(count),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BootDurationSection {
    Timeline,
    AfterBoot,
}

pub struct BootDuration {
    pub state: ChildState,
    pub sections: BTreeMap<BootDurationSection, SectionNode<BootDuration>>,
}

impl Default for BootDuration {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    BootDurationSection::Timeline,
                    SectionNode::<BootDuration>::listed(
                        BootTimelineSource::NAME,
                        |_node, input, _config, _clock| input.boot.section(boot_timeline_section),
                    ),
                ),
                (
                    BootDurationSection::AfterBoot,
                    SectionNode::<BootDuration>::listed(
                        "After boot",
                        |_node, input, _config, _clock| {
                            input.boot.titled_section("After boot", |timeline| {
                                login_startup_section(&LoginStartup::from(timeline))
                            })
                        },
                    ),
                ),
            ]),
        }
    }
}

impl Display for BootDuration {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        SystemdIndicatorKey::BootDuration.fmt(formatter)
    }
}

impl Index<BootDurationSection> for BootDuration {
    type Output = SectionNode<BootDuration>;

    fn index(&self, section: BootDurationSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for BootDuration {
    type ChildKey = BootDurationSection;
    type Child = SectionNode<BootDuration>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = SystemdInput<'parent>;
    type Message = SystemdIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = BootDurationSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<SystemdManagerGroup> for BootDuration {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: SystemdInput<'_>, _clock: Clock) -> Presence {
        NodeValue::from(input.boot).presence(|_timeline| Presence::Listed)
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::RocketLaunch(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: SystemdInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, SystemdIndicatorMessage> {
        status_glyph(
            self.node_glyph(),
            self.state
                .indicator()
                .recovery
                .shown_look(boot_duration_look(input.boot), clock),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: SystemdInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> ControlledValue<'node, SystemdIndicatorMessage> {
        let locale = config.calendar.locale;
        let look = self
            .state
            .indicator()
            .recovery
            .shown_look(boot_duration_look(input.boot), clock);
        ControlledValue::Uncontrolled(NodeValue::from(input.boot).view(config, |timeline| {
            panel_text(
                &config.theme.font,
                match &timeline.startup_comparison {
                    PreviousBootComparison::Compared(comparison) => {
                        Quantity::signed_share(comparison.os_startup.change).localized_text(locale)
                    }
                    PreviousBootComparison::NoPreviousBoot => duration_text(
                        Duration::from_secs(timeline.phases.os_startup.total().as_secs()),
                        locale,
                    ),
                },
            )
            .style(look.text_style())
            .into()
        }))
    }

    fn reading_changed(
        &mut self,
        input: SystemdInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<SystemdIndicatorMessage>> {
        match input.boot.get() {
            Some(timeline) => {
                self.state
                    .indicator_mut()
                    .observed(boot_duration_severity(timeline), config, clock)
            }
            None => NodeAction::None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StartupUnitsSection {
    SystemUnits,
    UserUnits,
}

pub struct StartupUnits {
    pub state: ChildState,
    pub sections: BTreeMap<StartupUnitsSection, SectionNode<StartupUnits>>,
}

impl Default for StartupUnits {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    StartupUnitsSection::SystemUnits,
                    SectionNode::<StartupUnits>::listed(
                        "Slowest system units at boot",
                        |_node, input, _config, _clock| {
                            input
                                .boot
                                .titled_section("Slowest system units at boot", |timeline| {
                                    slow_system_units_section(&SlowSystemUnits::from(timeline))
                                })
                        },
                    ),
                ),
                (
                    StartupUnitsSection::UserUnits,
                    SectionNode::<StartupUnits>::listed(
                        "Slowest user units at login",
                        |_node, input, _config, _clock| {
                            input
                                .boot
                                .titled_section("Slowest user units at login", |timeline| {
                                    slow_user_units_section(&SlowUserUnits::from(timeline))
                                })
                        },
                    ),
                ),
            ]),
        }
    }
}

impl Display for StartupUnits {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        SystemdIndicatorKey::StartupUnits.fmt(formatter)
    }
}

impl Index<StartupUnitsSection> for StartupUnits {
    type Output = SectionNode<StartupUnits>;

    fn index(&self, section: StartupUnitsSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for StartupUnits {
    type ChildKey = StartupUnitsSection;
    type Child = SectionNode<StartupUnits>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = SystemdInput<'parent>;
    type Message = SystemdIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = StartupUnitsSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<SystemdManagerGroup> for StartupUnits {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: SystemdInput<'_>, _clock: Clock) -> Presence {
        NodeValue::from(input.boot)
            .unlisted_while_missing()
            .presence(|_timeline| Presence::Listed)
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Stack(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: SystemdInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, SystemdIndicatorMessage> {
        status_glyph(
            self.node_glyph(),
            self.state
                .indicator()
                .recovery
                .shown_look(startup_units_look(input.boot), clock),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: SystemdInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, SystemdIndicatorMessage> {
        ControlledValue::Uncontrolled(
            NodeValue::from(input.boot)
                .unlisted_while_missing()
                .view(config, |_timeline| Space::new().into()),
        )
    }

    fn pinned_view<'node>(
        &'node self,
        input: SystemdInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, SystemdIndicatorMessage> {
        let look = self
            .state
            .indicator()
            .recovery
            .shown_look(startup_units_look(input.boot), clock);
        badged(
            config,
            row![
                self.icon(input, config, clock),
                self.value(input, config, clock)
                    .joined(config.theme.spacing.item_gap)
            ]
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
            .into(),
            slow_units_badge(input.boot),
            look,
        )
    }

    fn reading_changed(
        &mut self,
        input: SystemdInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<SystemdIndicatorMessage>> {
        match input.boot.get() {
            Some(timeline) => {
                self.state
                    .indicator_mut()
                    .observed(startup_units_severity(timeline), config, clock)
            }
            None => NodeAction::None,
        }
    }
}
