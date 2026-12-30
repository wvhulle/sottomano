use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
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
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_keys::voice_dictation_indicators::VoiceDictationIndicatorKey,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::{
    Source,
    voice_dictation_input::notulist_dbus_interface_mismatch::{
        NotulistInterfaceMismatch, NotulistInterfaceMismatchSource,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{VoiceDictationGroup, VoiceDictationReadings, VoiceIndicatorMessage};

const MISMATCH_LOOK: StatusLook = StatusLook {
    activity: Activity::Off,
    severity: Severity::Critical,
};

const MISMATCH_REMEDY: &str =
    "build sottomano and notulist against the same notulist-dictation-proxy revision";

fn notulist_interface_mismatch_section(mismatch: &NotulistInterfaceMismatch) -> SectionBody {
    SectionBody::from(dictionary_table(interface_mismatch_rows(mismatch)))
}

fn interface_mismatch_rows(mismatch: &NotulistInterfaceMismatch) -> [LabeledValue; 3] {
    let offered_description = if mismatch.offered_versions.is_empty() {
        "no version of this interface".to_owned()
    } else {
        mismatch.offered_versions.join(", ")
    };
    [
        LabeledValue::new("Expected", mismatch.expected_interface.clone()),
        LabeledValue::new("Offered", offered_description),
        LabeledValue::new("Fix", MISMATCH_REMEDY),
    ]
}

pub struct InterfaceMismatch {
    pub state: ChildState,
    pub mismatch: LatestSourceValue<NotulistInterfaceMismatchSource>,
    pub sections: BTreeMap<InterfaceMismatchSection, SectionNode<InterfaceMismatch>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InterfaceMismatchSection {
    Versions,
}

impl Default for InterfaceMismatch {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            mismatch: LatestSourceValue::default(),
            sections: BTreeMap::from([(
                InterfaceMismatchSection::Versions,
                SectionNode::<InterfaceMismatch>::listed(
                    NotulistInterfaceMismatchSource::NAME,
                    |node, _input, _config, _clock| {
                        node.mismatch.section(notulist_interface_mismatch_section)
                    },
                ),
            )]),
        }
    }
}

impl Display for InterfaceMismatch {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        VoiceDictationIndicatorKey::InterfaceMismatch.fmt(formatter)
    }
}

impl Index<InterfaceMismatchSection> for InterfaceMismatch {
    type Output = SectionNode<InterfaceMismatch>;

    fn index(&self, section: InterfaceMismatchSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for InterfaceMismatch {
    type ChildKey = InterfaceMismatchSection;
    type Child = SectionNode<InterfaceMismatch>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent VoiceDictationReadings;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = InterfaceMismatchSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<VoiceDictationGroup> for InterfaceMismatch {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, _input: &VoiceDictationReadings, _clock: Clock) -> Presence {
        NodeValue::from(&self.mismatch).presence(|_| Presence::Listed)
    }
    fn node_glyph(&self) -> IconGlyph {
        Phosphor::LinkBreak(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        _input: &'node VoiceDictationReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, VoiceIndicatorMessage> {
        status_glyph(
            self.node_glyph(),
            MISMATCH_LOOK,
            config.theme.font.icon_size_px,
        )
    }
    fn value<'node>(
        &'node self,
        _input: &'node VoiceDictationReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, VoiceIndicatorMessage> {
        ControlledValue::Uncontrolled(
            NodeValue::from(&self.mismatch).view(config, |_| Space::new().into()),
        )
    }

    fn update(
        &mut self,
        message: VoiceIndicatorMessage,
        _input: &VoiceDictationReadings,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<VoiceIndicatorMessage>> {
        let VoiceIndicatorMessage::InterfaceMismatch(delivery) = message else {
            return NodeAction::None;
        };
        self.mismatch.receive(delivery, clock);
        match self.mismatch.get() {
            Some(_) => self
                .state
                .indicator_mut()
                .observed(MISMATCH_LOOK.severity, config, clock),
            None => NodeAction::None,
        }
    }

    fn subscription(
        &self,
        input: &VoiceDictationReadings,
        liveness: Liveness,
        _config: &Config,
    ) -> Subscription<VoiceIndicatorMessage> {
        match liveness {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => input
                .session_bus
                .subscription(|session_bus| {
                    source_subscription(NotulistInterfaceMismatchSource { session_bus })
                })
                .map(VoiceIndicatorMessage::InterfaceMismatch),
        }
    }
}
