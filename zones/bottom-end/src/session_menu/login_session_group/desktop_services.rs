use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, ChildState, IndicatorNode, Liveness, NodeAction, Presence, SectionNode,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_keys::login_session_indicators::LoginSessionIndicatorKey,
    localized_text::localized_time::LocalizedTimeFormat,
};
use sottomano_system_readings::{
    Source,
    login_session_presence::logind_session_facts::SessionIdentitySource,
    systemd_units_journal::{
        SystemdTimestamp,
        graphical_session_target::{GraphicalSessionTarget, GraphicalSessionTargetSource},
    },
};
use sottomano_toml_config::Config;

use super::{LoginSessionGroup, LoginSessionInput, LoginSessionReading};

fn desktop_services_section() -> SectionBody {
    SectionBody {
        caption: Caption::Captioned(
            "The panel, notifications and other services that need a running compositor.".into(),
        ),
        content: SectionContent::Table(dictionary_table([LabeledValue::new(
            "Started by",
            "systemd --user",
        )])),
    }
}

fn graphical_session_target_section(
    graphical_session_target: &GraphicalSessionTarget,
) -> SectionBody {
    let mut entries = vec![LabeledValue::new(
        "State",
        graphical_session_target.state.clone(),
    )];
    if let SystemdTimestamp::At(at) = graphical_session_target.reached_at {
        entries.push(LabeledValue::new(
            "Ready since",
            ValueCell::Time {
                at,
                format: LocalizedTimeFormat::DateAndTime,
            },
        ));
    }
    SectionBody {
        caption: Caption::Captioned(
            "graphical-session.target is reached once the compositor is ready for services.".into(),
        ),
        content: SectionContent::Table(dictionary_table(entries)),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DesktopServicesIndicatorSection {
    StartedServices,
    GraphicalTarget,
}

pub struct DesktopServicesIndicator {
    pub state: ChildState,
    pub graphical_target: LatestSourceValue<GraphicalSessionTargetSource>,
    pub sections: BTreeMap<DesktopServicesIndicatorSection, SectionNode<DesktopServicesIndicator>>,
}

impl Default for DesktopServicesIndicator {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            graphical_target: LatestSourceValue::default(),
            sections: BTreeMap::from([
                (
                    DesktopServicesIndicatorSection::StartedServices,
                    SectionNode::<DesktopServicesIndicator>::listed(
                        SessionIdentitySource::NAME,
                        |_node, input, _config, _clock| {
                            input
                                .identity
                                .section(|_identity| desktop_services_section())
                        },
                    ),
                ),
                (
                    DesktopServicesIndicatorSection::GraphicalTarget,
                    SectionNode::<DesktopServicesIndicator>::listed(
                        GraphicalSessionTargetSource::NAME,
                        |node, _input, _config, _clock| {
                            node.graphical_target
                                .section(graphical_session_target_section)
                        },
                    ),
                ),
            ]),
        }
    }
}

impl Display for DesktopServicesIndicator {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        LoginSessionIndicatorKey::DesktopServices.fmt(formatter)
    }
}

impl Index<DesktopServicesIndicatorSection> for DesktopServicesIndicator {
    type Output = SectionNode<DesktopServicesIndicator>;

    fn index(&self, section: DesktopServicesIndicatorSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for DesktopServicesIndicator {
    type ChildKey = DesktopServicesIndicatorSection;
    type Child = SectionNode<DesktopServicesIndicator>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = LoginSessionInput<'parent>;
    type Message = LoginSessionReading;

    fn child_keys(&self) -> impl Iterator<Item = DesktopServicesIndicatorSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<LoginSessionGroup> for DesktopServicesIndicator {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: LoginSessionInput<'_>, _clock: Clock) -> Presence {
        input.identity_presence()
    }

    fn icon<'node>(
        &'node self,
        _input: LoginSessionInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, LoginSessionReading> {
        IconGlyph::from(Phosphor::ListChecks(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn update(
        &mut self,
        message: LoginSessionReading,
        _input: LoginSessionInput<'_>,
        _config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<LoginSessionReading>> {
        if let LoginSessionReading::GraphicalTarget(delivery) = message {
            self.graphical_target.receive(delivery, clock);
        }
        NodeAction::None
    }

    fn subscription(
        &self,
        input: LoginSessionInput<'_>,
        liveness: Liveness,
        _config: &Config,
    ) -> Subscription<LoginSessionReading> {
        match liveness {
            Liveness::Open => input
                .session_bus
                .subscription(|session_bus| {
                    source_subscription(GraphicalSessionTargetSource { session_bus })
                })
                .map(LoginSessionReading::GraphicalTarget),
            Liveness::Shown | Liveness::Closed => Subscription::none(),
        }
    }
}
