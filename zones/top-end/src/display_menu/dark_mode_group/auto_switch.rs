use std::borrow::Cow;

use chrono::{DateTime, Utc};
use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
};
use iced::{
    Alignment, Element,
    widget::{Space, row},
};
use situo_client::GeoCoordinates;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
    NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Section, SectionBadge, SectionBody, dictionary_table,
            hover_card_source_delivery::HoverCard,
        },
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::{localized_durations::duration_text, localized_time::LocalizedTimeFormat},
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
        themed_text::panel_text,
    },
};
use sottomano_system_readings::screen_brightness_color::solar_switch_schedule::{
    ColorMode, ModeSwitch, SolarSwitchSchedule, SunEventOffsets, SunOutlook,
};
use sottomano_toml_config::Config;

use super::sqlite_dark_mode_schedule::{self, AutoSwitchArming, DarkModeSchedule};

pub(super) const AUTO_SWITCH_NAME: &str = "Dark mode auto-switch";

pub struct AutoSwitchToggle {
    pub saved_schedule: DarkModeSchedule,
    observer: Observer,
    last_switch_check: DateTime<Utc>,
}

enum Observer {
    AwaitingLocationFix,
    Located(GeoCoordinates),
}

pub enum ScheduleStatus {
    Disarmed,
    AwaitingLocationFix,
    NoSunEvents,
    Following {
        latest: ModeSwitch,
        upcoming: ModeSwitch,
    },
}

pub enum SwitchDecision {
    Apply(ColorMode),
    Hold,
}

impl AutoSwitchToggle {
    #[must_use]
    pub fn new(clock: Clock) -> Self {
        Self {
            saved_schedule: DarkModeSchedule::default(),
            observer: Observer::AwaitingLocationFix,
            last_switch_check: clock.utc(),
        }
    }

    #[must_use]
    pub fn schedule_hover_card(&self, clock: Clock) -> Vec<Section> {
        let upcoming = match self.status_at(clock.utc()) {
            ScheduleStatus::Disarmed => return vec![],
            ScheduleStatus::AwaitingLocationFix => {
                return vec![Section {
                    title: "Next switch",
                    badge: SectionBadge::ShellBuilt,
                    body: SectionBody::from(dictionary_table([LabeledValue::new(
                        "Next",
                        "waiting for a location fix",
                    )])),
                }];
            }
            ScheduleStatus::NoSunEvents => {
                return vec![Section {
                    title: "Next switch",
                    badge: SectionBadge::ShellBuilt,
                    body: SectionBody::from(dictionary_table([LabeledValue::new(
                        "Next",
                        "no sunrise or sunset soon",
                    )])),
                }];
            }
            ScheduleStatus::Following { upcoming, .. } => upcoming,
        };
        let offset = self
            .saved_schedule
            .sun_event_offsets
            .offset_for_mode(upcoming.target_mode);
        vec![Section {
            title: "Next switch",
            badge: SectionBadge::ShellBuilt,
            body: SectionBody::from(dictionary_table([
                LabeledValue::new(
                    upcoming.target_mode.sun_event_label().to_owned(),
                    ValueCell::Time {
                        at: upcoming.switch_time - offset,
                        format: LocalizedTimeFormat::TimeOfDay,
                    },
                ),
                LabeledValue::new("Offset".to_owned(), ValueCell::SignedDuration(offset)),
                LabeledValue::new(
                    format!("Switch to {}", upcoming.target_mode.umbra_name()),
                    ValueCell::Time {
                        at: upcoming.switch_time,
                        format: LocalizedTimeFormat::TimeOfDay,
                    },
                ),
            ])),
        }]
    }

    pub fn update_location(&mut self, observer_location: GeoCoordinates) {
        self.observer = Observer::Located(observer_location);
    }

    pub fn toggle_auto_switch(&mut self) {
        self.saved_schedule.auto_switch_arming = self.saved_schedule.auto_switch_arming.toggled();
    }

    pub fn change_sun_event_offsets(&mut self, offsets: SunEventOffsets) {
        self.saved_schedule.sun_event_offsets = offsets;
    }

    pub fn mark_checked(&mut self, now: DateTime<Utc>) {
        self.last_switch_check = now;
    }

    #[must_use]
    pub fn status_at(&self, now: DateTime<Utc>) -> ScheduleStatus {
        let saved = self.saved_schedule;
        if saved.auto_switch_arming == AutoSwitchArming::Disarmed {
            return ScheduleStatus::Disarmed;
        }
        let Observer::Located(observer_location) = self.observer else {
            return ScheduleStatus::AwaitingLocationFix;
        };
        let schedule = SolarSwitchSchedule {
            observer_location,
            sun_event_offsets: saved.sun_event_offsets,
        };
        match schedule.outlook_at(now) {
            SunOutlook::NoSunEvents => ScheduleStatus::NoSunEvents,
            SunOutlook::Alternating { latest, upcoming } => {
                ScheduleStatus::Following { latest, upcoming }
            }
        }
    }

    #[must_use]
    pub fn switch_decision_at(&self, now: DateTime<Utc>) -> SwitchDecision {
        match self.status_at(now) {
            ScheduleStatus::Following { latest, .. }
                if self.last_switch_check < latest.switch_time =>
            {
                SwitchDecision::Apply(latest.target_mode)
            }
            ScheduleStatus::Following { .. }
            | ScheduleStatus::Disarmed
            | ScheduleStatus::AwaitingLocationFix
            | ScheduleStatus::NoSunEvents => SwitchDecision::Hold,
        }
    }
}

pub struct AutoSwitch {
    pub schedule: AutoSwitchToggle,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum AutoSwitchMessage {
    Pressed,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for AutoSwitchMessage {
    fn from(message: NodeStateMessage) -> Self {
        AutoSwitchMessage::State(message)
    }
}

impl AutoSwitch {
    fn icon_view<'node>(&self, config: &Config) -> Element<'node, AutoSwitchMessage> {
        status_glyph(
            Phosphor::Clock(Weight::Regular).into(),
            StatusLook::from(self.schedule.saved_schedule.auto_switch_arming),
            config.theme.font.icon_size_px,
        )
    }

    fn value_view<'node>(
        &self,
        config: &Config,
        clock: Clock,
    ) -> Element<'node, AutoSwitchMessage> {
        let now = clock.utc();
        match self.schedule.status_at(now) {
            ScheduleStatus::Following { upcoming, .. } => panel_text(
                &config.theme.font,
                duration_text(upcoming.switch_time - now, config.calendar.locale),
            )
            .into(),
            ScheduleStatus::Disarmed
            | ScheduleStatus::AwaitingLocationFix
            | ScheduleStatus::NoSunEvents => Space::new().into(),
        }
    }
}

impl PanelNode for AutoSwitch {
    type Message = AutoSwitchMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, AutoSwitchMessage> {
        let gestures = self.gestures(config, ());
        let value: Element<'node, AutoSwitchMessage> = row![
            self.value_view(config, clock),
            gestures.power_glyph().view(config)
        ]
        .spacing(config.theme.spacing.item_gap)
        .align_y(Alignment::Center)
        .into();
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => gestures
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| self.icon_view(config))
                        .value(value)
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(
                row![self.icon_view(config), value]
                    .spacing(config.theme.spacing.item_gap)
                    .align_y(Alignment::Center)
                    .into(),
            )
            .pressed_by(gestures)
            .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value,
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, AutoSwitchMessage> {
        let arming = self.schedule.saved_schedule.auto_switch_arming;
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: Cow::Borrowed(match arming {
                    AutoSwitchArming::Armed => {
                        "stop switching between light and dark at sunrise and sunset"
                    }
                    AutoSwitchArming::Disarmed => {
                        "switch to light at sunrise and to dark at sunset"
                    }
                }),
                response: GestureResponse::Switches {
                    position: arming.into(),
                    message: AutoSwitchMessage::Pressed,
                },
            }],
        }
    }

    fn update(
        &mut self,
        message: AutoSwitchMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<AutoSwitchMessage> {
        match message {
            AutoSwitchMessage::Pressed => {
                self.schedule.toggle_auto_switch();
                logged_failure_task(
                    "dark mode schedule: save".to_owned(),
                    sqlite_dark_mode_schedule::save(self.schedule.saved_schedule),
                )
                .into()
            }
            AutoSwitchMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for AutoSwitch {
    fn name(&self) -> NodeName {
        NodeName::fixed(AUTO_SWITCH_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent)
            .hover_card(self.schedule.schedule_hover_card(clock))
    }
}
