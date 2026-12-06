use std::borrow::Cow;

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
    localized_text::localized_time::LocalizedTimeFormat,
};
use sottomano_system_readings::systemd_units_journal::{
    SystemdTimestamp, user_service_manager::UserServiceManager,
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

pub struct ServiceManagerIndicator;

impl ServiceManagerIndicator {
    pub fn hover_card() -> Vec<Section> {
        vec![Section::new(
            SectionTitle::captioned(
                "Per-user service manager",
                "Starts and supervises your services, the compositor included.",
            ),
            dictionary_table([
                LabeledValue::new("Service manager", "systemd --user"),
                LabeledValue::new(
                    "Wiki",
                    ValueCell::BrandedLink {
                        label: "systemd/User".to_owned(),
                        url: "https://wiki.archlinux.org/title/Systemd/User".to_owned(),
                        glyph: SimpleIcon::ArchLinux.into(),
                    },
                ),
            ]),
        )]
    }
}

pub fn user_service_manager_sections(user_service_manager: &UserServiceManager) -> Vec<Section> {
    let mut entries = vec![
        LabeledValue::new("systemd version", user_service_manager.version.clone()),
        LabeledValue::new("State", user_service_manager.state.clone()),
    ];
    if let SystemdTimestamp::At(at) = user_service_manager.started_at {
        entries.push(LabeledValue::new(
            "Running since",
            ValueCell::Time {
                at,
                format: LocalizedTimeFormat::DateAndTime,
            },
        ));
    }
    vec![Section::new(
        SectionTitle::captioned(
            "Status",
            "One instance per user; it outlives this login and stops at your last logout.",
        ),
        dictionary_table(entries),
    )]
}

impl<'model> PanelNode<'model> for ServiceManagerIndicator {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(Cow::from("Service manager"))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = Phosphor::GearSix(Weight::Regular).into();
        NodeIcon::Glyph(glyph)
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        Self::hover_card()
    }
}

impl<'model> Indicator<'model> for ServiceManagerIndicator {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }
}
