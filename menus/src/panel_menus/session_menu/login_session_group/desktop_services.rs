use std::borrow::Cow;

use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, SectionTitle, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_time::LocalizedTimeFormat,
};
use sottomano_system_readings::systemd_units_journal::{
    SystemdTimestamp, graphical_session_target::GraphicalSessionTarget,
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        indicator_drawing::NodeIcon,
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{Held, Indicator, PanelNode},
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

pub struct DesktopServicesIndicator;

impl DesktopServicesIndicator {
    pub fn hover_card() -> Vec<Section> {
        vec![Section::new(
            SectionTitle::captioned(
                "Services that need the desktop",
                "The panel, notifications and other services that need a running compositor.",
            ),
            dictionary_table([LabeledValue::new("Started by", "systemd --user")]),
        )]
    }
}

pub fn graphical_session_target_sections(
    graphical_session_target: &GraphicalSessionTarget,
) -> Vec<Section> {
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
    vec![Section::new(
        SectionTitle::captioned(
            "Target state",
            "graphical-session.target is reached once the compositor is ready for services.",
        ),
        dictionary_table(entries),
    )]
}

impl<'model> PanelNode<'model> for DesktopServicesIndicator {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(Cow::from("Desktop services"))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = Phosphor::ListChecks(Weight::Regular).into();
        NodeIcon::Glyph(glyph)
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        Self::hover_card()
    }
}

impl<'model> Indicator<'model> for DesktopServicesIndicator {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }
}
