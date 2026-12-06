use std::borrow::Cow;

use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, SectionTitle, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
};
use sottomano_system_readings::login_session_presence::logind_session_facts::SessionIdentity;
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{Held, Indicator, PanelNode},
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

pub struct AccountIndicator<'view> {
    pub identity: &'view SessionIdentity,
}

impl AccountIndicator<'_> {
    pub fn hover_card(&self) -> Vec<Section> {
        vec![Section::new(
            SectionTitle::captioned(
                "Account this session runs as",
                "The user this session runs as; everything above runs with its permissions.",
            ),
            dictionary_table([
                LabeledValue::new("User", self.identity.user.clone()),
                LabeledValue::new("User id", self.identity.uid.to_string()),
            ]),
        )]
    }
}

impl<'model> PanelNode<'model> for AccountIndicator<'model> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(Cow::from("Account"))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = Phosphor::User(Weight::Regular).into();
        NodeIcon::Glyph(glyph)
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.hover_card()
    }
}

impl<'model> Indicator<'model> for AccountIndicator<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        let label_text = self.identity.user.clone();
        let label = if label_text.is_empty() {
            ReadoutLabel::Unlabeled
        } else {
            ReadoutLabel::Labeled(label_text)
        };
        IndicatorReadout {
            label,
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        }
    }
}
