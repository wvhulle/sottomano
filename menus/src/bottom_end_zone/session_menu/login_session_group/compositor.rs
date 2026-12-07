use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, Subscription, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{Section, SectionTitle, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::{
    SnapshotDelivery,
    login_session_presence::logind_session_facts::SessionIdentity,
    systemd_units_journal::graphical_session_target::{DesktopName, GraphicalSession, Xwayland},
};
use sottomano_toml_config::Config;

use super::{LoginRowInput, LoginSessionReadings};
use crate::group_indicators::{
    node_tree::{
        IndicatorState, Liveness, NodeAction, NodeFeed, NodePlace, NodeStateMessage, NodeValue,
        PanelItem, PanelNode,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

pub(super) const COMPOSITOR_NAME: &str = "Compositor";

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

fn compositor_sections(identity: &SessionIdentity) -> Vec<Section> {
    vec![Section::new(
        SectionTitle::captioned(
            "Compositor drawing the desktop",
            "The compositor draws every window and routes input; apps connect to it.",
        ),
        dictionary_table([
            LabeledValue::new("Protocol", identity.session_type.clone()),
            LabeledValue::new(
                "Wiki",
                ValueCell::BrandedLink {
                    label: "Wayland".to_owned(),
                    url: "https://wiki.archlinux.org/title/Wayland".to_owned(),
                    glyph: SimpleIcon::ArchLinux.into(),
                },
            ),
        ]),
    )]
}

fn graphical_session_sections(graphical_session: &GraphicalSession) -> Vec<Section> {
    let mut entries = vec![
        LabeledValue::new("Runs", graphical_session.compositor_version.clone()),
        LabeledValue::new(
            "Wayland apps connect to",
            graphical_session.wayland_display.clone(),
        ),
    ];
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
    vec![Section::new(
        SectionTitle::captioned(
            "Displays",
            "Apps find the compositor through these sockets.",
        ),
        dictionary_table(entries),
    )]
}

pub struct CompositorRow {
    pub graphical: SubscribedSnapshot<GraphicalSession>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum CompositorMessage {
    Graphical(SnapshotDelivery<GraphicalSession>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for CompositorMessage {
    fn from(message: NodeStateMessage) -> Self {
        CompositorMessage::State(message)
    }
}

impl CompositorRow {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(COMPOSITOR_NAME)
    }

    pub fn sections(&self, readings: &LoginSessionReadings) -> Vec<Section> {
        readings
            .identity
            .sections_described_by(compositor_sections)
            .into_iter()
            .chain(
                self.graphical
                    .sections_described_by(graphical_session_sections),
            )
            .collect()
    }

    pub fn icon_view<'node>(
        &self,
        config: &Config,
        readings: &LoginSessionReadings,
    ) -> Element<'node, CompositorMessage> {
        match readings.identity.get() {
            Some(identity) => compositor_glyph(identity),
            None => IconGlyph::from(Phosphor::AppWindow(Weight::Regular)),
        }
        .view(config.theme.font.icon_size_px, text_color)
    }

    #[must_use]
    pub fn value_view<'node>(
        &self,
        config: &'node Config,
        readings: &'node LoginSessionReadings,
    ) -> Element<'node, CompositorMessage> {
        NodeValue::from(&readings.identity).view(config, |identity| match &identity.desktop {
            DesktopName::Named(desktop_name) => {
                panel_text(&config.theme.font, desktop_name.clone()).into()
            }
            DesktopName::Unnamed => Space::new().into(),
        })
    }
}

impl PanelNode for CompositorRow {
    type Message = CompositorMessage;
    type Input<'input> = LoginRowInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: LoginRowInput<'node>,
    ) -> Element<'node, CompositorMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config, input.readings))
                    .value(self.value_view(config, input.readings))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(self.icon_view(config, input.readings))
                .value(self.value_view(config, input.readings))
                .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config, input.readings),
        }
    }

    fn update(
        &mut self,
        message: CompositorMessage,
        _config: &Config,
        clock: Clock,
    ) -> NodeAction<CompositorMessage> {
        match message {
            CompositorMessage::Graphical(delivery) => {
                self.graphical.receive(delivery, clock);
                NodeAction::None
            }
            CompositorMessage::State(message) => self.state.update(message),
        }
    }

    fn subscription(&self, _config: &Config) -> Subscription<CompositorMessage> {
        match self.state.liveness() {
            Liveness::Open => {
                NodeFeed::snapshot_feed::<GraphicalSession>((), CompositorMessage::Graphical)
                    .subscription()
            }
            Liveness::Pinned | Liveness::Watched | Liveness::Closed => Subscription::none(),
        }
    }
}
