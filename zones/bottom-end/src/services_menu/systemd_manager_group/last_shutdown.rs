use std::{borrow::Cow, sync::Arc};

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
};
use iced::{Element, Subscription, alignment::Horizontal};
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{
        CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, Liveness,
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
    localized_text::localized_durations::duration_text,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
        themed_text::panel_figures,
    },
};
use sottomano_system_readings::{
    Source,
    systemd_units_journal::journal_previous_shutdown::{
        JobResult, LastShutdown, LastShutdownSource, StopOutcome, UnitStop,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use crate::services_menu::snapshot_presence;

const LAST_SHUTDOWN_GLYPH: Phosphor = Phosphor::Power(Weight::Regular);

fn unit_stop_table_row(unit_stop: &UnitStop) -> TableRecord<2> {
    let cells = match &unit_stop.outcome {
        StopOutcome::Unfinished => ["did not finish".into(), ValueCell::Blank],
        StopOutcome::Finished {
            duration,
            job_result,
            ..
        } => [
            ValueCell::duration(*duration),
            if *job_result == JobResult::Done {
                ValueCell::Blank
            } else {
                job_result.to_string().into()
            },
        ],
    };
    TableRecord::with_cells(unit_stop.unit.name(), cells).level(unit_stop.outcome.severity())
}

pub(super) fn last_shutdown_section(shutdown: &LastShutdown) -> SectionBody {
    if shutdown.slowest_stops.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no slow stops recorded".into()),
        };
    }
    SectionBody {
        caption: Caption::Captioned(
            "From the previous boot's journal: shutdown start to its last entry. Amber stops \
             crossed slow_shutdown_stop_secs or never finished."
                .into(),
        ),
        content: SectionContent::Table(headed_table(
            [
                ColumnHeading::titled("Took"),
                ColumnHeading::titled("Result").align_x(Horizontal::Left),
            ],
            shutdown.slowest_stops.iter().map(unit_stop_table_row),
        )),
    }
}

fn shutdown_severity(shutdown: &LastShutdown) -> Severity {
    shutdown
        .slowest_stops
        .iter()
        .map(|stop| stop.outcome.severity())
        .max()
        .unwrap_or_default()
}

pub struct LastShutdownRow {
    pub shutdown: LatestSourceValue<LastShutdownSource>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum LastShutdownMessage {
    Shutdown(Result<Arc<LastShutdown>, <LastShutdownSource as Source>::SourceError>),
    OpenLog(TerminalCommand),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for LastShutdownMessage {
    fn from(message: NodeStateMessage) -> Self {
        LastShutdownMessage::State(message)
    }
}

impl LastShutdownRow {
    fn status_look(&self) -> StatusLook {
        StatusLook {
            severity: self
                .shutdown
                .get()
                .map_or(Severity::Normal, shutdown_severity),
            ..StatusLook::default()
        }
    }

    pub fn presence(&self) -> Presence {
        snapshot_presence(&self.shutdown, |_shutdown| Presence::Listed)
    }

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
        look: StatusLook,
    ) -> Element<'node, LastShutdownMessage> {
        NodeValue::from(&self.shutdown).view(config, |shutdown| {
            panel_figures(
                &config.theme.font,
                duration_text(shutdown.duration, config.calendar.locale),
            )
            .style(look.text_style())
            .into()
        })
    }
}

impl PanelNode for LastShutdownRow {
    type Message = LastShutdownMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, LastShutdownMessage> {
        fn icon_view<'node>(
            config: &Config,
            look: StatusLook,
        ) -> Element<'node, LastShutdownMessage> {
            status_glyph(
                LAST_SHUTDOWN_GLYPH.into(),
                look,
                config.theme.font.icon_size_px,
            )
        }

        let look = self.status_look();
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, ())
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| icon_view(config, look))
                        .value(self.value_view(config, look))
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, look))
                .value(self.value_view(config, look))
                .pressed_by(self.gestures(config, ()))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config, look),
        }
    }

    fn gestures<'node>(
        &'node self,
        config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, LastShutdownMessage> {
        NodeGestures {
            gestures: self
                .shutdown
                .get()
                .into_iter()
                .map(|shutdown| NodeGesture {
                    gesture: MouseGesture::LeftClick,
                    does: Cow::Borrowed(TerminalCommand::JOURNAL_PRESS_HINT),
                    response: GestureResponse::Sends(LastShutdownMessage::OpenLog(
                        TerminalCommand::journal(config, shutdown.follow_log_args()),
                    )),
                })
                .collect(),
        }
    }

    fn update(
        &mut self,
        message: LastShutdownMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<LastShutdownMessage> {
        match message {
            LastShutdownMessage::Shutdown(delivery) => {
                self.shutdown.receive_pushed(delivery);
                let Some(shutdown) = self.shutdown.get() else {
                    return NodeAction::None;
                };
                let alert = NodeAlert::from(shutdown_severity(shutdown));
                self.state
                    .raised(&alert, &self.name(), config, clock, parent_state)
            }
            LastShutdownMessage::OpenLog(command) => command.into(),
            LastShutdownMessage::State(message) => self.state.update(message, parent_state),
        }
    }

    fn subscription(
        &self,
        config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<LastShutdownMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => pushed_subscription(LastShutdownSource {
                slow_stop: config
                    .panel_menus
                    .services
                    .systemd_manager
                    .slow_shutdown_stop,
            })
            .map(LastShutdownMessage::Shutdown),
        }
    }
}

impl CardedNode for LastShutdownRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(LastShutdownSource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = { self.shutdown.section(last_shutdown_section) };
        self.gestures(config, from_parent).hover_card([sections])
    }
}
