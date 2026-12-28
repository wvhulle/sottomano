use std::borrow::Cow;

use iced::Task;
use sottomano_compositor_model::{
    compositor_requests::CompositorRequest, program_launches::ProgramLaunch,
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::logged_failure_task, clock::Clock, terminal_command::TerminalCommand,
    },
    hover_cards::hover_card_body::shown_hover_card::{AlertLine, AlertWatch},
    node_paths::IndicatorPath,
    notification_toasts::{ongoing_toast::ToastPanelPin, toast_requests::ToastRequests},
};
use sottomano_system_commands::login_session_presence::logind_session_commands::{
    SessionActionRoute, restart_shell, routed_session_action,
};
use sottomano_system_readings::login_session_presence::session_power_actions::SessionAction;
use sottomano_toml_config::Config;

use super::NodeStateMessage;
use crate::{
    group_indicators::{
        group_notices::{ActionableShellNotice, ShellNotice},
        indicator_alert::NodeAlert,
    },
    menu_update::ShellRequest,
};

#[derive(Debug, Clone)]
pub struct NodeAlerts<Message> {
    pub path: IndicatorPath,
    pub panel_pin: ToastPanelPin,
    pub watch: AlertWatch,
    pub toasts: ToastRequests<Message>,
    pub lines: Vec<AlertLine>,
}

pub struct RaisedAlert<Message> {
    pub name: Cow<'static, str>,
    pub panel_pin: ToastPanelPin,
    pub watch: AlertWatch,
    pub alert: NodeAlert<Message>,
}

#[must_use]
pub enum NodeAction<Message> {
    None,
    Run(Task<Message>),
    Alerts(NodeAlerts<Message>),
    Raised(RaisedAlert<Message>),
    Notify(ShellNotice),
    NotifyWithActions(ActionableShellNotice<Message>),
    Shell(ShellRequest<Message>),
    Batch(Vec<NodeAction<Message>>),
}

impl<Message: Send + 'static> NodeAction<Message> {
    pub fn map<Lifted: Send + 'static>(
        self,
        lift: impl Fn(Message) -> Lifted + Clone + Send + 'static,
    ) -> NodeAction<Lifted> {
        match self {
            NodeAction::None => NodeAction::None,
            NodeAction::Run(task) => NodeAction::Run(task.map(lift)),
            NodeAction::Alerts(alerts) => NodeAction::Alerts(NodeAlerts {
                path: alerts.path,
                panel_pin: alerts.panel_pin,
                watch: alerts.watch,
                toasts: alerts.toasts.map_messages(lift),
                lines: alerts.lines,
            }),
            NodeAction::Raised(raised) => NodeAction::Raised(RaisedAlert {
                name: raised.name,
                panel_pin: raised.panel_pin,
                watch: raised.watch,
                alert: raised.alert.map(&lift),
            }),
            NodeAction::Notify(notice) => NodeAction::Notify(notice),
            NodeAction::NotifyWithActions(actionable) => {
                NodeAction::NotifyWithActions(actionable.map_action_message(lift))
            }
            NodeAction::Shell(request) => NodeAction::Shell(request.map(lift.clone())),
            NodeAction::Batch(actions) => NodeAction::Batch(
                actions
                    .into_iter()
                    .map(|action| action.map(lift.clone()))
                    .collect(),
            ),
        }
    }
}

impl<Message: From<NodeStateMessage> + Clone> NodeAction<Message> {
    pub fn addressed(self, indicator_path: &IndicatorPath, config: &Config, clock: Clock) -> Self {
        match self {
            NodeAction::Raised(raised) => NodeAction::Alerts(NodeAlerts {
                path: indicator_path.clone(),
                panel_pin: raised.panel_pin,
                watch: raised.watch,
                lines: raised
                    .alert
                    .alert_lines(&raised.name, indicator_path.clone(), raised.watch),
                toasts: raised.alert.toast_requests(
                    raised.name,
                    indicator_path.clone(),
                    Message::from(NodeStateMessage::Inspected(indicator_path.clone())),
                    config.calendar.locale,
                    clock,
                ),
            }),
            NodeAction::Batch(actions) => actions
                .into_iter()
                .map(|action| action.addressed(indicator_path, config, clock))
                .collect(),
            unaddressed => unaddressed,
        }
    }
}

impl<Message> FromIterator<NodeAction<Message>> for NodeAction<Message> {
    fn from_iter<Actions: IntoIterator<Item = NodeAction<Message>>>(actions: Actions) -> Self {
        NodeAction::Batch(actions.into_iter().collect())
    }
}

impl<Message> From<TerminalCommand> for NodeAction<Message> {
    fn from(terminal: TerminalCommand) -> Self {
        NodeAction::Shell(ShellRequest::Compositor(CompositorRequest::from(terminal)))
    }
}

impl<Message> From<ProgramLaunch> for NodeAction<Message> {
    fn from(launch: ProgramLaunch) -> Self {
        NodeAction::Shell(ShellRequest::Compositor(CompositorRequest::Spawn(launch)))
    }
}

impl<Message: Send + 'static> From<SessionAction> for NodeAction<Message> {
    fn from(session_action: SessionAction) -> Self {
        match routed_session_action(session_action) {
            SessionActionRoute::Compositor(request) => {
                NodeAction::Shell(ShellRequest::CompositorLogged(request))
            }
            SessionActionRoute::ShellRestart => NodeAction::Run(logged_failure_task(
                "restart the shell".to_owned(),
                restart_shell(),
            )),
            SessionActionRoute::SystemServices(service_action) => {
                NodeAction::Shell(ShellRequest::SystemServiceAction(service_action))
            }
        }
    }
}

impl<Message> From<Task<Message>> for NodeAction<Message> {
    fn from(task: Task<Message>) -> Self {
        NodeAction::Run(task)
    }
}
