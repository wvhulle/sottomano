use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::failure_marker,
    node_tree::{ChildState, IndicatorNode, Presence, SectionNode, panel_node::PanelNode},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, Section, SectionBody, SectionContent},
        latest_source_value::LatestSourceValue,
    },
    indicator_keys::controller_discovery_indicators::ControllerDiscoveryIndicatorKey,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::gamepad_steer_properties::DeviceDiscoverySource;
use sottomano_toml_config::{Config, severity::Severity};

use super::controller_discovery_group::DiscoveryGroup;

pub(super) const FAILED_LOOK: StatusLook = StatusLook {
    activity: Activity::Off,
    severity: Severity::Critical,
};

pub(super) type DiscoveryReading = LatestSourceValue<DeviceDiscoverySource>;

pub struct DiscoveryFailure {
    pub state: ChildState,
    pub sections: BTreeMap<DiscoveryFailureSection, SectionNode<DiscoveryFailure>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiscoveryFailureSection {
    Error,
    Hotplug,
}

impl Default for DiscoveryFailure {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    DiscoveryFailureSection::Error,
                    SectionNode::<DiscoveryFailure>::listed(
                        "Error",
                        |_node, discovery, _config, _clock| {
                            discovery.titled_section("Error", |_| SectionBody {
                                caption: Caption::Uncaptioned,
                                content: SectionContent::Paragraph(
                                    "gamepad-steer stopped watching for controllers".to_owned(),
                                ),
                            })
                        },
                    ),
                ),
                (
                    DiscoveryFailureSection::Hotplug,
                    SectionNode {
                        title: "Hotplug",
                        presence: |_node: &DiscoveryFailure, discovery| match discovery
                            .get()
                            .and_then(|discovery| discovery.note())
                        {
                            Some(_) => Presence::Listed,
                            None => Presence::Unlisted,
                        },
                        draw: |_node, discovery, _config, _clock| match discovery
                            .get()
                            .and_then(|discovery| discovery.note())
                        {
                            Some(note) => Section::from(note),
                            None => {
                                Section::note("Hotplug", "gamepad-steer watches for controllers")
                            }
                        },
                    },
                ),
            ]),
        }
    }
}

impl Display for DiscoveryFailure {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        ControllerDiscoveryIndicatorKey::Failure.fmt(formatter)
    }
}

impl Index<DiscoveryFailureSection> for DiscoveryFailure {
    type Output = SectionNode<DiscoveryFailure>;

    fn index(&self, section: DiscoveryFailureSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for DiscoveryFailure {
    type ChildKey = DiscoveryFailureSection;
    type Child = SectionNode<DiscoveryFailure>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent DiscoveryReading;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = DiscoveryFailureSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<DiscoveryGroup> for DiscoveryFailure {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::GameController(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        _discovery: &'node DiscoveryReading,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, Infallible> {
        status_glyph(
            self.node_glyph(),
            FAILED_LOOK,
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        _discovery: &'node DiscoveryReading,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, Infallible> {
        ControlledValue::Uncontrolled(failure_marker(config, FAILED_LOOK))
    }
}
