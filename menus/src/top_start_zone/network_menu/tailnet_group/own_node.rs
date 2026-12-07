use std::collections::BTreeMap;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::network_connectivity::tailscale_status::{
    NodeCapabilities, Tailnet, Tailscale,
};
use sottomano_toml_config::Config;

use super::{TailnetReadings, running_presence};
use crate::group_indicators::node_tree::{
    HoverCarded, IndicatorState, NodeAction, NodeCard, NodePlace, NodeStateMessage, NodeValue,
    PanelItem, PanelNode, PlacedReading, Presence,
};

const NO_TAGS_TEXT: &str = "none";
const BARE_WORD_TEXT: &str = "enabled";
const UNGROUPED_FEATURES_LABEL: &str = "Features";
const SHARED_WORD_MINIMUM: usize = 2;

fn own_tags_text(tailnet: &Tailnet) -> String {
    match tailnet.own_node.tags.as_slice() {
        [] => NO_TAGS_TEXT.to_owned(),
        tags => tags.join(", "),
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
    let leading_word_counts = features.iter().fold(
        BTreeMap::new(),
        |mut leading_word_counts: BTreeMap<&str, usize>, feature| {
            let leading_word = feature
                .split_once('-')
                .map_or(feature.as_str(), |(word, _)| word);
            *leading_word_counts.entry(leading_word).or_default() += 1;
            leading_word_counts
        },
    );
    features.iter().fold(
        FeatureGroups {
            by_leading_word: BTreeMap::new(),
            ungrouped: Vec::new(),
        },
        |mut feature_groups, feature| {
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
            feature_groups
        },
    )
}

fn capability_rows(capabilities: &NodeCapabilities) -> Vec<LabeledValue> {
    let feature_groups = features_grouped_by_leading_word(&capabilities.unscoped_features);
    let ungrouped = (!feature_groups.ungrouped.is_empty()).then(|| {
        LabeledValue::new(
            UNGROUPED_FEATURES_LABEL,
            feature_groups.ungrouped.join(", "),
        )
    });
    capabilities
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
        .chain(ungrouped)
        .collect()
}

pub struct OwnNode {
    pub state: IndicatorState,
}

impl OwnNode {
    pub const NAME: &str = "This machine";

    pub fn presence(&self, readings: &TailnetReadings) -> Presence {
        running_presence(&readings.tailscale)
    }
}

impl PanelNode for OwnNode {
    type Message = NodeStateMessage;
    type Input<'input> = PlacedReading<'input, TailnetReadings>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, TailnetReadings>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &'node Config,
            readings: &'node TailnetReadings,
        ) -> Element<'node, NodeStateMessage> {
            NodeValue::from(&readings.tailscale).view(config, |tailscale| match tailscale {
                Tailscale::Running(tailnet) => {
                    panel_text(&config.theme.font, own_tags_text(tailnet)).into()
                }
                Tailscale::Stopped | Tailscale::Starting => Space::new().into(),
            })
        }

        fn icon_view<'node>(config: &Config) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(Phosphor::IdentificationBadge(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(value_view(config, input.reading))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(icon_view(config))
                .value(value_view(config, input.reading))
                .view(&self.state, config),
            NodePlace::Handle(_) => value_view(config, input.reading),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message)
    }
}

impl HoverCarded for OwnNode {
    type CardInput<'input> = PlacedReading<'input, TailnetReadings>;

    fn name(&self) -> NodeName {
        NodeName::fixed(Self::NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let readings = input.reading;
        let sections = 'sections: {
            let Some(Tailscale::Running(tailnet)) = readings.tailscale.get() else {
                break 'sections Vec::new();
            };
            let capabilities = capability_rows(&tailnet.own_capabilities);
            let mut sections = vec![Section::new(
                    "Identity",
                    dictionary_table([
                        LabeledValue::new("Machine", tailnet.own_node.name.as_str()),
                        LabeledValue::new("Tags", own_tags_text(tailnet)),
                    ]),
                )];
            if !capabilities.is_empty() {
                sections.push(Section::new("Capabilities", dictionary_table(capabilities)));
            }
            readings.tailscale.hover_card_with(sections)
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
