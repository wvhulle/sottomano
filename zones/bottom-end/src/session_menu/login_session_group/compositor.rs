use std::{iter::once, sync::Arc};

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction, NodeStateMessage,
    NodeValue, PanelItem, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::read_once_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{
            Caption, Section, SectionBody, SectionContent, dictionary_table,
            shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::{
    Source,
    login_session_presence::logind_session_facts::{SessionIdentity, SessionIdentitySource},
    systemd_units_journal::graphical_session_target::{
        DesktopName, GraphicalSession, GraphicalSessionSource, Xwayland,
    },
};
use sottomano_toml_config::Config;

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

pub struct CompositorRow {
    pub graphical: LatestSourceValue<GraphicalSessionSource>,
    pub compositor_version: CompositorVersion,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum CompositorMessage {
    Graphical(Result<Arc<GraphicalSession>, <GraphicalSessionSource as Source>::SourceError>),
    VersionReported(String),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for CompositorMessage {
    fn from(message: NodeStateMessage) -> Self {
        CompositorMessage::State(message)
    }
}

impl PanelNode for CompositorRow {
    type Message = CompositorMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<SessionIdentitySource>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, CompositorMessage> {
        fn value_view<'node>(
            config: &'node Config,
            session_identity: &'node LatestSourceValue<SessionIdentitySource>,
        ) -> Element<'node, CompositorMessage> {
            NodeValue::from(session_identity).view(config, |identity| match &identity.desktop {
                DesktopName::Named(desktop_name) => {
                    panel_text(&config.theme.font, desktop_name.clone()).into()
                }
                DesktopName::Unnamed => Space::new().into(),
            })
        }

        fn icon_view<'node>(
            config: &Config,
            session_identity: &LatestSourceValue<SessionIdentitySource>,
        ) -> Element<'node, CompositorMessage> {
            match session_identity.get() {
                Some(identity) => compositor_glyph(identity),
                None => IconGlyph::from(Phosphor::AppWindow(Weight::Regular)),
            }
            .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config, from_parent))
                    .value(value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, from_parent))
                .value(value_view(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent),
        }
    }

    fn update(
        &mut self,
        message: CompositorMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<CompositorMessage> {
        match message {
            CompositorMessage::Graphical(delivery) => {
                self.graphical.receive_read_once(delivery);
                NodeAction::None
            }
            CompositorMessage::VersionReported(version) => {
                self.compositor_version = CompositorVersion::Reported(version);
                NodeAction::None
            }
            CompositorMessage::State(message) => self.state.update(message, parent_state),
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<CompositorMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Open => {
                read_once_subscription(GraphicalSessionSource).map(CompositorMessage::Graphical)
            }
            Liveness::Shown | Liveness::Closed => Subscription::none(),
        }
    }
}

impl CardedNode for CompositorRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(COMPOSITOR_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let session_identity = from_parent;
        let sections: Vec<Section> = {
            once(session_identity.section(compositor_section))
                .chain(once(self.graphical.section(|graphical_session| {
                    graphical_session_section(graphical_session, &self.compositor_version)
                })))
                .collect()
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
