use std::collections::BTreeMap;

use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
};
use sottomano_system_readings::network_connectivity::tailscale_status::{
    NodeCapabilities, Tailnet, Tailscale,
};
use sottomano_toml_config::Config;

use super::{TailnetGroup, TailnetInteraction, TailnetMessage};
use crate::group_indicators::{
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
    panel_node::{Held, Indicator, PanelNode, Presence, Refresh},
};

const NO_TAGS_TEXT: &str = "none";
const BARE_WORD_TEXT: &str = "enabled";
const UNGROUPED_FEATURES_LABEL: &str = "Features";
const SHARED_WORD_MINIMUM: usize = 2;

#[derive(Clone, Copy)]
pub(super) struct OwnNodeIndicator<'view> {
    tailnet: &'view Tailnet,
}

impl<'view> OwnNodeIndicator<'view> {
    pub(super) fn running_own_node(tailscale: &'view Tailscale) -> Option<Self> {
        match tailscale {
            Tailscale::Running(tailnet) => Some(Self { tailnet }),
            Tailscale::Stopped | Tailscale::Starting => None,
        }
    }

    pub(super) fn own_tags_text(self) -> String {
        match self.tailnet.own_node.tags.as_slice() {
            [] => NO_TAGS_TEXT.to_owned(),
            tags => tags.join(", "),
        }
    }

    pub(super) fn hover_card(self) -> Vec<Section> {
        vec![
            Section::new(
                "Identity",
                dictionary_table([
                    LabeledValue::new("Machine", self.tailnet.own_node.name.as_str()),
                    LabeledValue::new("Tags", self.own_tags_text()),
                ]),
            ),
            Section::new(
                "Capabilities",
                dictionary_table(capability_rows(&self.tailnet.own_capabilities)),
            ),
        ]
    }
}

fn capitalized_word(word: &str) -> String {
    let mut characters = word.chars();
    characters
        .next()
        .map(|first_character| first_character.to_uppercase().chain(characters).collect())
        .unwrap_or_default()
}

struct FeatureGroups<'features> {
    by_leading_word: BTreeMap<&'features str, Vec<&'features str>>,
    ungrouped: Vec<&'features str>,
}

fn features_grouped_by_leading_word(features: &[String]) -> FeatureGroups<'_> {
    let mut leading_word_counts: BTreeMap<&str, usize> = BTreeMap::new();
    for feature in features {
        let leading_word = feature
            .split_once('-')
            .map_or(feature.as_str(), |(word, _)| word);
        *leading_word_counts.entry(leading_word).or_default() += 1;
    }
    let mut feature_groups = FeatureGroups {
        by_leading_word: BTreeMap::new(),
        ungrouped: Vec::new(),
    };
    for feature in features {
        let (leading_word, remainder) = feature
            .split_once('-')
            .unwrap_or((feature.as_str(), BARE_WORD_TEXT));
        if leading_word_counts[leading_word] >= SHARED_WORD_MINIMUM {
            feature_groups
                .by_leading_word
                .entry(leading_word)
                .or_default()
                .push(remainder);
        } else {
            feature_groups.ungrouped.push(feature);
        }
    }
    feature_groups
}

fn capability_rows(capabilities: &NodeCapabilities) -> Vec<LabeledValue> {
    let feature_groups = features_grouped_by_leading_word(&capabilities.unscoped_features);
    let mut rows: Vec<LabeledValue> = capabilities
        .scoped_by_namespace
        .iter()
        .map(|(namespace, scoped_names)| {
            LabeledValue::new(capitalized_word(namespace), scoped_names.join(", "))
        })
        .chain(
            feature_groups
                .by_leading_word
                .iter()
                .map(|(leading_word, remainders)| {
                    LabeledValue::new(capitalized_word(leading_word), remainders.join(", "))
                }),
        )
        .collect();
    if !feature_groups.ungrouped.is_empty() {
        rows.push(LabeledValue::new(
            UNGROUPED_FEATURES_LABEL,
            feature_groups.ungrouped.join(", "),
        ));
    }
    rows
}

pub struct OwnNode<'model> {
    pub tailnet_group: &'model TailnetGroup,
}

impl<'model> PanelNode<'model> for OwnNode<'model> {
    type Message = TailnetMessage;
    type Interaction = TailnetInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("This machine")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::IdentificationBadge(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        let Some(own_node) = self
            .tailnet_group
            .tailscale
            .get()
            .and_then(OwnNodeIndicator::running_own_node)
        else {
            return Vec::new();
        };
        self.tailnet_group
            .tailscale
            .hover_card_with(own_node.hover_card())
    }
}

impl<'model> Indicator<'model> for OwnNode<'model> {
    type Reading = Tailscale;

    fn reading(&self) -> Held<'model, Tailscale> {
        Held::from(&self.tailnet_group.tailscale).unlisted_while_absent()
    }

    fn listed(&self, tailscale: &'model Tailscale) -> Presence {
        match tailscale {
            Tailscale::Running(_) => Presence::Listed,
            Tailscale::Stopped | Tailscale::Starting => Presence::Unlisted,
        }
    }

    fn readout(
        &self,
        tailscale: &'model Tailscale,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        match OwnNodeIndicator::running_own_node(tailscale) {
            Some(own_node) => IndicatorReadout {
                label: ReadoutLabel::Labeled(own_node.own_tags_text()),
                ..IndicatorReadout::default()
            },
            None => IndicatorReadout::default(),
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<TailnetMessage, TailnetInteraction> {
        Refresh::Interaction(TailnetInteraction::Refresh)
    }
}
