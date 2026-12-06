use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::{
    SnapshotSource,
    voice_dictation_input::notulist_dbus_interface_mismatch::NotulistInterfaceMismatch,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{VoiceDictationGroup, VoiceDictationSource};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::NodeIcon,
        panel_node::{Held, Indicator, PanelNode, Refresh},
    },
    panel_menus::media_menu::voice_dictation_group::{
        VoiceDictationInteraction, VoiceDictationMessage,
    },
};

const MISMATCH_REMEDY: &str =
    "build sottomano and notulist against the same notulist-client revision";

pub fn notulist_interface_mismatch_hover_card(
    mismatch: &NotulistInterfaceMismatch,
) -> Vec<Section> {
    vec![Section::new(
        "Versions",
        dictionary_table(interface_mismatch_rows(mismatch)),
    )]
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

pub struct InterfaceMismatch<'model> {
    pub voice: &'model VoiceDictationGroup,
}

impl<'model> PanelNode<'model> for InterfaceMismatch<'model> {
    type Message = VoiceDictationMessage;
    type Interaction = VoiceDictationInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(NotulistInterfaceMismatch::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::LinkBreak(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.voice
            .interface_mismatch
            .sections_described_by(notulist_interface_mismatch_hover_card)
    }
}

impl<'model> Indicator<'model> for InterfaceMismatch<'model> {
    type Reading = NotulistInterfaceMismatch;

    fn reading(&self) -> Held<'model, NotulistInterfaceMismatch> {
        Held::from(&self.voice.interface_mismatch)
    }

    fn alert(
        &self,
        _mismatch: &'model NotulistInterfaceMismatch,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::new(
            NotulistInterfaceMismatch::NAME,
            StatusLook {
                activity: Activity::Off,
                severity: Severity::Critical,
            },
        )
    }

    fn refresh(
        &self,
        _config: &Config,
    ) -> Refresh<VoiceDictationMessage, VoiceDictationInteraction> {
        Refresh::Interaction(VoiceDictationGroup::refreshed_from(
            VoiceDictationSource::InterfaceMismatch,
        ))
    }
}
