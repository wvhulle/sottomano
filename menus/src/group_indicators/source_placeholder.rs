use std::marker::PhantomData;

use sottomano_surfaces::{
    background_runtime::clock::Clock, glyph_icons::icon_glyph::IconGlyph,
    hover_cards::hover_card_body::Section, indicator_group_identity::NodeName,
};
use sottomano_system_readings::SnapshotSource;
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        indicator_drawing::NodeIcon,
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{Held, Indicator, PanelNode, Presence, Refresh},
        subscribed_snapshot::SubscribedSnapshot,
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

pub struct SourcePlaceholder<'model, Source: SnapshotSource> {
    pub snapshot: &'model SubscribedSnapshot<Source>,
    pub glyph: IconGlyph,
    pub refresh: Refresh<PanelMenusMessage, IndicatorGroupInteraction>,
    pub source: PhantomData<Source>,
}

impl<'model, Source: SnapshotSource> PanelNode<'model> for SourcePlaceholder<'model, Source> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(Source::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(self.glyph)
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.snapshot.sections_described_by(|_| Vec::new())
    }
}

impl<'model, Source: SnapshotSource> Indicator<'model> for SourcePlaceholder<'model, Source> {
    type Reading = Source;

    fn reading(&self) -> Held<'model, Source> {
        Held::from(self.snapshot)
    }

    fn listed(&self, _reading: &'model Source) -> Presence {
        Presence::Unlisted
    }

    fn refresh(&self, _config: &Config) -> Refresh<PanelMenusMessage, IndicatorGroupInteraction> {
        match &self.refresh {
            Refresh::Unrefreshable | Refresh::Fetch(_) => Refresh::Unrefreshable,
            Refresh::Interaction(interaction) => Refresh::Interaction(interaction.clone()),
        }
    }
}
