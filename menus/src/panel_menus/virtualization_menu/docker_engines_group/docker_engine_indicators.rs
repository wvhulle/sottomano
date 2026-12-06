use std::borrow::Cow;

use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, SectionWidget, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::{
    docker_container_engine::{DockerContainerListing, DockerEngineSocket},
    podman_container_engine::libpod_running_containers::EngineReadError,
};
use sottomano_toml_config::{Config, severity::Severity};

use crate::{
    group_indicators::{
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        panel_node::{Held, Indicator, PanelNode},
    },
    panel_menus::{
        menu_routing::PanelMenusMessage,
        virtualization_menu::{
            docker_engines_group::IndicatorGroupInteraction,
            engine_containers::{engine_container_name, engine_failure_label},
        },
    },
};

pub(super) struct UnreadableEngineIndicator<'view> {
    pub(super) engine: &'view DockerEngineSocket,
    pub(super) read_failure: &'view EngineReadError,
}

impl UnreadableEngineIndicator<'_> {
    fn hover_card(&self) -> Vec<Section> {
        vec![
            Section::new(
                "Error",
                SectionWidget::paragraph(self.read_failure.to_string()),
            ),
            Section::new(
                "Connection",
                dictionary_table([LabeledValue::new(
                    "Socket",
                    self.engine.socket_path.display().to_string(),
                )]),
            ),
        ]
    }
}

pub(super) struct ListedContainerIndicator<'view> {
    pub(super) engine: &'view DockerEngineSocket,
    pub(super) listed: &'view DockerContainerListing,
}

impl ListedContainerIndicator<'_> {
    pub(super) fn hover_card(&self) -> Vec<Section> {
        vec![Section::new(
            "Status",
            dictionary_table([
                LabeledValue::new("State", self.listed.run_state.label()),
                LabeledValue::new("Engine", self.engine.owner.to_string()),
            ]),
        )]
    }
}

impl<'model> PanelNode<'model> for UnreadableEngineIndicator<'model> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(Cow::from(self.engine.owner.to_string()))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = Phosphor::Package(Weight::Regular).into();
        NodeIcon::Glyph(glyph)
    }

    fn status(&self) -> StatusLook {
        StatusLook {
            severity: Severity::Critical,
            activity: Activity::Off,
        }
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.hover_card()
    }
}

impl<'model> Indicator<'model> for UnreadableEngineIndicator<'model> {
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
        IndicatorReadout {
            label: ReadoutLabel::Labeled(engine_failure_label(self.read_failure).to_owned()),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        }
    }
}

impl<'model> PanelNode<'model> for ListedContainerIndicator<'model> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(engine_container_name(
            &self.listed.container_name,
            &self.engine.owner,
        ))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = Phosphor::Package(Weight::Regular).into();
        NodeIcon::Glyph(glyph)
    }

    fn status(&self) -> StatusLook {
        let status_look: StatusLook = self.listed.run_state.into();
        status_look
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.hover_card()
    }
}

impl<'model> Indicator<'model> for ListedContainerIndicator<'model> {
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
        IndicatorReadout {
            label: ReadoutLabel::Labeled(self.listed.run_state.label().to_owned()),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        }
    }
}
