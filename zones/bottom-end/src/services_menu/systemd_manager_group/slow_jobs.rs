use std::{borrow::Cow, sync::Arc, time::Duration};

use chrono::{DateTime, Utc};
use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
};
use iced::{
    Alignment, Element, Subscription,
    alignment::Horizontal,
    widget::{Space, row},
};
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::NodeAlert,
    indicator_drawing::{ReadoutBadge, badged},
    node_tree::{
        BusLink, CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, Liveness,
        NodeAction, NodeGesture, NodeGestures, NodeStateMessage, NodeValue, PanelItem, PanelNode,
        Presence,
    },
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::pushed_subscription, clock::Clock, terminal_command::TerminalCommand,
    },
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
    localized_text::{localized_durations::duration_text, localized_time::LocalizedTimeFormat},
    notification_toasts::{
        ongoing_toast::{OngoingToast, moment_text},
        toast_body::definition_list,
    },
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
    },
};
use sottomano_system_readings::{
    Source,
    system_protocol_clients::dbus_desktop_buses::{OnBus, ScopeBus},
    systemd_units_journal::{
        SystemdUnitScope,
        slow_running_jobs::{SlowJob, SlowJobs, SlowJobsWatch},
    },
};
use sottomano_toml_config::{
    Config,
    severity::{Crossing, Severity},
};

use super::unit_toast_key;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct SlowJobsSettings {
    scope: SystemdUnitScope,
    slow_after: Duration,
}

const SLOW_JOBS_GLYPH: Phosphor = Phosphor::HourglassMedium(Weight::Regular);

fn slow_job_table_row(slow_job: &SlowJob) -> TableRecord<2> {
    TableRecord::with_cells(
        slow_job.unit.clone(),
        [
            slow_job.job_type.clone().into(),
            ValueCell::Time {
                at: slow_job.started_at.into(),
                format: LocalizedTimeFormat::TimeOfDay,
            },
        ],
    )
    .level(Severity::Warning)
}

pub(super) fn slow_jobs_alert(
    jobs: &SlowJobs,
    config: &Config,
    clock: Clock,
) -> NodeAlert<SlowJobsMessage> {
    let open_log = |args| SlowJobsMessage::OpenLog(TerminalCommand::journal(config, args));
    let locale = config.calendar.locale;
    let slow_job_toasts = jobs.jobs.iter().map(|job| {
        let activity = match job.job_type.as_str() {
            "start" => Cow::Borrowed("starting"),
            "stop" => Cow::Borrowed("stopping"),
            "restart" => Cow::Borrowed("restarting"),
            "reload" => Cow::Borrowed("reloading"),
            other => Cow::Owned(format!("running its {other} job")),
        };
        let scope_name = match jobs.scope {
            SystemdUnitScope::UserSession => "user",
            SystemdUnitScope::SystemWide => "system",
        };
        OngoingToast::new(
            slow_jobs_name(jobs),
            unit_toast_key(slow_jobs_name(jobs), job.unit.clone()),
            Severity::Warning,
            Cow::Owned(format!("{} {activity} slowly", job.unit)),
            job.started_at,
            open_log(jobs.scope.follow_units_log_args([job.unit.as_str()])),
        )
        .with_body(definition_list([
            (
                "Since",
                moment_text(DateTime::<Utc>::from(job.started_at), clock.utc(), locale),
            ),
            ("Scope", scope_name.to_owned()),
        ]))
    });
    NodeAlert::from(Severity::Warning)
        .warning_past(
            Crossing::Above,
            &config.panel_menus.services.systemd_manager.slow_job,
            |slow_after| format!("{} of running", duration_text(*slow_after, locale)),
        )
        .with_ongoing_toasts(slow_job_toasts)
}

pub(super) fn slow_jobs_name(jobs: &SlowJobs) -> Cow<'static, str> {
    Cow::Borrowed(match jobs.scope {
        SystemdUnitScope::UserSession => "Slow user jobs",
        SystemdUnitScope::SystemWide => "Slow system jobs",
    })
}

pub(super) fn slow_jobs_section(jobs: &SlowJobs) -> SectionBody {
    if jobs.jobs.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no slow jobs".into()),
        };
    }
    SectionBody {
        caption: Caption::Captioned(
            "Start or stop jobs still running after slow_job_secs; each also raises a toast."
                .into(),
        ),
        content: SectionContent::Table(headed_table(
            [
                ColumnHeading::titled("Job").align_x(Horizontal::Left),
                ColumnHeading::titled("Since"),
            ],
            jobs.jobs.iter().map(slow_job_table_row),
        )),
    }
}

pub struct SlowJobsRow {
    pub scope: SystemdUnitScope,
    pub jobs: LatestSourceValue<SlowJobs>,
    pub state: IndicatorState,
    pub scope_bus: BusLink<ScopeBus>,
}

#[derive(Debug, Clone)]
pub enum SlowJobsMessage {
    Jobs(Result<Arc<SlowJobs>, <SlowJobs as Source>::SourceError>),
    OpenLog(TerminalCommand),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for SlowJobsMessage {
    fn from(message: NodeStateMessage) -> Self {
        SlowJobsMessage::State(message)
    }
}

impl SlowJobsRow {
    pub fn presence(&self) -> Presence {
        match NodeValue::from(&self.jobs) {
            NodeValue::Fresh(jobs) | NodeValue::Stale(jobs) if jobs.jobs.is_empty() => {
                Presence::Unlisted
            }
            NodeValue::Fresh(_) | NodeValue::Stale(_) | NodeValue::Valueless => Presence::Listed,
            NodeValue::Missing(cause) => cause.presence(),
        }
    }

    fn badge(&self) -> ReadoutBadge {
        match self.jobs.get().map_or(0, |jobs| jobs.jobs.len()) {
            0 => ReadoutBadge::Unbadged,
            count => ReadoutBadge::Counted(count),
        }
    }

    fn status_look(&self) -> StatusLook {
        match self.jobs.get() {
            Some(jobs) if !jobs.jobs.is_empty() => StatusLook {
                severity: Severity::Warning,
                ..StatusLook::default()
            },
            Some(_) | None => StatusLook::default(),
        }
    }

    fn value_view<'node>(&'node self, config: &'node Config) -> Element<'node, SlowJobsMessage> {
        NodeValue::from(&self.jobs).view(config, |_jobs| Space::new().into())
    }
}

impl PanelNode for SlowJobsRow {
    type Message = SlowJobsMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, SlowJobsMessage> {
        fn icon_view<'node>(config: &Config, look: StatusLook) -> Element<'node, SlowJobsMessage> {
            status_glyph(SLOW_JOBS_GLYPH.into(), look, config.theme.font.icon_size_px)
        }

        let look = self.status_look();
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, ())
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| icon_view(config, look))
                        .value(self.value_view(config))
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(badged(
                config,
                row![icon_view(config, look), self.value_view(config)]
                    .spacing(config.theme.spacing.item_gap)
                    .align_y(Alignment::Center)
                    .into(),
                self.badge(),
                look,
            ))
            .pressed_by(self.gestures(config, ()))
            .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config),
        }
    }

    fn gestures<'node>(
        &'node self,
        config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, SlowJobsMessage> {
        NodeGestures {
            gestures: self
                .jobs
                .get()
                .into_iter()
                .map(|jobs| NodeGesture {
                    gesture: MouseGesture::LeftClick,
                    does: Cow::Borrowed(TerminalCommand::JOURNAL_PRESS_HINT),
                    response: GestureResponse::Sends(SlowJobsMessage::OpenLog(
                        TerminalCommand::journal(config, jobs.follow_log_args()),
                    )),
                })
                .collect(),
        }
    }

    fn update(
        &mut self,
        message: SlowJobsMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<SlowJobsMessage> {
        match message {
            SlowJobsMessage::Jobs(delivery) => {
                self.jobs.receive_pushed(delivery);
                let Some(jobs) = self.jobs.get() else {
                    return NodeAction::None;
                };
                self.state.raised(
                    &slow_jobs_alert(jobs, config, clock),
                    &self.name(),
                    config,
                    clock,
                    parent_state,
                )
            }
            SlowJobsMessage::OpenLog(command) => command.into(),
            SlowJobsMessage::State(message) => {
                self.scope_bus.adopt_for_scope(self.scope, &message);
                self.state.update(message, parent_state)
            }
        }
    }

    fn subscription(
        &self,
        config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<SlowJobsMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => self
                .scope_bus
                .subscription(|bus| {
                    let subscription_key = SlowJobsSettings {
                        scope: self.scope,
                        slow_after: config.panel_menus.services.systemd_manager.slow_job,
                    };
                    let settings = subscription_key.clone();
                    pushed_subscription::<SlowJobs>(SlowJobsWatch {
                        systemd: OnBus {
                            bus,
                            inputs: settings.scope,
                        },
                        slow_after: settings.slow_after,
                    })
                    .with(subscription_key)
                })
                .map(|(_settings, delivery)| SlowJobsMessage::Jobs(delivery)),
        }
    }
}

impl CardedNode for SlowJobsRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(match self.scope {
            SystemdUnitScope::UserSession => "Slow user jobs",
            SystemdUnitScope::SystemWide => "Slow system jobs",
        })
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = { self.jobs.section(slow_jobs_section) };
        self.gestures(config, from_parent).hover_card([sections])
    }
}
