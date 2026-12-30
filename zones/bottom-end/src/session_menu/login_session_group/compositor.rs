use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, ChildState, IndicatorNode, Liveness, NodeAction, NodeValue, Presence, SectionNode,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_keys::login_session_indicators::LoginSessionIndicatorKey,
    shell_theme::themed_text::panel_text,
};
use sottomano_system_readings::{
    Source,
    login_session_presence::logind_session_facts::{SessionIdentity, SessionIdentitySource},
    systemd_units_journal::graphical_session_target::{
        DesktopName, GraphicalSession, GraphicalSessionSource, Xwayland,
    },
};
use sottomano_toml_config::Config;

use super::{LoginSessionGroup, LoginSessionInput, LoginSessionReading};

fn compositor_glyph(identity: &SessionIdentity) -> IconGlyph {
    let DesktopName::Named(desktop_name) = &identity.desktop else {
        return Phosphor::AppWindow(Weight::Regular).into();
    };
    match desktop_name.to_ascii_lowercase().as_str() {
        "niri" => SimpleIcon::niri.into(),
        "hyprland" => SimpleIcon::Hyprland.into(),
        "sway" => SimpleIcon::Sway.into(),
        "i3" => SimpleIcon::i3.into(),
        "gnome" => SimpleIcon::GNOME.into(),
        "kde" => SimpleIcon::KDEPlasma.into(),
        _ => Phosphor::AppWindow(Weight::Regular).into(),
    }
}

fn compositor_section(identity: &SessionIdentity) -> SectionBody {
    SectionBody {
        caption: Caption::Captioned(
            "The compositor draws every window and routes input; apps connect to it.".into(),
        ),
        content: SectionContent::Table(dictionary_table([
            LabeledValue::new("Protocol", identity.session_type.clone()),
            LabeledValue::new(
                "Wiki",
                ValueCell::BrandedLink {
                    label: "Wayland".to_owned(),
                    url: "https://wiki.archlinux.org/title/Wayland".to_owned(),
                    glyph: SimpleIcon::ArchLinux.into(),
                },
            ),
        ])),
    }
}

fn graphical_session_section(
    graphical_session: &GraphicalSession,
    compositor_version: &CompositorVersion,
) -> SectionBody {
    let mut entries = Vec::new();
    if let CompositorVersion::Reported(version) = compositor_version {
        entries.push(LabeledValue::new("Runs", version.clone()));
    }
    entries.push(LabeledValue::new(
        "Wayland apps connect to",
        graphical_session.wayland_display.clone(),
    ));
    if let Xwayland::Serving(x11_display) = &graphical_session.x11_display {
        entries.push(LabeledValue::new(
            "X11 apps connect to",
            x11_display.clone(),
        ));
    }
    if let DesktopName::Named(desktop_name) = &graphical_session.current_desktop {
        entries.push(LabeledValue::new("Desktop name", desktop_name.clone()));
    }
    if let DesktopName::Named(session_desktop) = &graphical_session.session_desktop
        && graphical_session.session_desktop != graphical_session.current_desktop
    {
        entries.push(LabeledValue::new(
            "Session desktop name",
            session_desktop.clone(),
        ));
    }
    SectionBody {
        caption: Caption::Captioned("Apps find the compositor through these sockets.".into()),
        content: SectionContent::Table(dictionary_table(entries)),
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum CompositorVersion {
    #[default]
    Unreported,
    Reported(String),
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CompositorIndicatorSection {
    Protocol,
    GraphicalSession,
}

pub struct CompositorIndicator {
    pub state: ChildState,
    pub graphical: LatestSourceValue<GraphicalSessionSource>,
    pub compositor_version: CompositorVersion,
    pub sections: BTreeMap<CompositorIndicatorSection, SectionNode<CompositorIndicator>>,
}

impl Default for CompositorIndicator {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            graphical: LatestSourceValue::default(),
            compositor_version: CompositorVersion::Unreported,
            sections: BTreeMap::from([
                (
                    CompositorIndicatorSection::Protocol,
                    SectionNode::<CompositorIndicator>::listed(
                        SessionIdentitySource::NAME,
                        |_node, input, _config, _clock| input.identity.section(compositor_section),
                    ),
                ),
                (
                    CompositorIndicatorSection::GraphicalSession,
                    SectionNode::<CompositorIndicator>::listed(
                        GraphicalSessionSource::NAME,
                        |node, _input, _config, _clock| {
                            node.graphical.section(|graphical_session| {
                                graphical_session_section(
                                    graphical_session,
                                    &node.compositor_version,
                                )
                            })
                        },
                    ),
                ),
            ]),
        }
    }
}

impl Display for CompositorIndicator {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        LoginSessionIndicatorKey::Compositor.fmt(formatter)
    }
}

impl Index<CompositorIndicatorSection> for CompositorIndicator {
    type Output = SectionNode<CompositorIndicator>;

    fn index(&self, section: CompositorIndicatorSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for CompositorIndicator {
    type ChildKey = CompositorIndicatorSection;
    type Child = SectionNode<CompositorIndicator>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = LoginSessionInput<'parent>;
    type Message = LoginSessionReading;

    fn child_keys(&self) -> impl Iterator<Item = CompositorIndicatorSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<LoginSessionGroup> for CompositorIndicator {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: LoginSessionInput<'_>, _clock: Clock) -> Presence {
        input.identity_presence()
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::AppWindow(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: LoginSessionInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, LoginSessionReading> {
        input
            .identity
            .get()
            .map_or_else(|| self.node_glyph(), compositor_glyph)
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        input: LoginSessionInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, LoginSessionReading> {
        ControlledValue::Uncontrolled(NodeValue::from(input.identity).view(config, |identity| {
            match &identity.desktop {
                DesktopName::Named(desktop_name) => {
                    panel_text(&config.theme.font, desktop_name.clone()).into()
                }
                DesktopName::Unnamed => Space::new().into(),
            }
        }))
    }

    fn update(
        &mut self,
        message: LoginSessionReading,
        _input: LoginSessionInput<'_>,
        _config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<LoginSessionReading>> {
        match message {
            LoginSessionReading::Graphical(delivery) => self.graphical.receive(delivery, clock),
            LoginSessionReading::CompositorVersion(version) => {
                self.compositor_version = CompositorVersion::Reported(version);
            }
            LoginSessionReading::System(_)
            | LoginSessionReading::Session(_)
            | LoginSessionReading::ServiceManager(_)
            | LoginSessionReading::GraphicalTarget(_) => {}
        }
        NodeAction::None
    }

    fn subscription(
        &self,
        _input: LoginSessionInput<'_>,
        liveness: Liveness,
        _config: &Config,
    ) -> Subscription<LoginSessionReading> {
        match liveness {
            Liveness::Open => {
                source_subscription(GraphicalSessionSource).map(LoginSessionReading::Graphical)
            }
            Liveness::Shown | Liveness::Closed => Subscription::none(),
        }
    }
}
