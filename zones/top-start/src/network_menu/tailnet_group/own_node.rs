use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, IndicatorNode, NodeValue, Presence, SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        value_cells::LabeledValue,
    },
    shell_theme::themed_text::panel_text,
};
use sottomano_system_readings::{
    Source,
    network_connectivity::tailscale_status::{
        NodeCapabilities, OwnCapabilities, Tailnet, Tailscale, TailscaleSource,
    },
};
use sottomano_toml_config::Config;

use super::{TailnetGroup, TailnetIndicatorMessage, TailnetInput, running_presence};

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

fn own_machine_section(tailscale: &Tailscale) -> SectionBody {
    let Tailscale::Running(tailnet) = tailscale else {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("Tailscale is not running".into()),
        };
    };
    SectionBody::from(dictionary_table([
        LabeledValue::new("Machine", tailnet.own_node.name.as_str()),
        LabeledValue::new("Tags", own_tags_text(tailnet)),
    ]))
}

fn capabilities_section(tailscale: &Tailscale) -> SectionBody {
    match OwnCapabilities::from(tailscale) {
        OwnCapabilities::Running(capabilities) => {
            let rows = capability_rows(&capabilities);
            if rows.is_empty() {
                return SectionBody {
                    caption: Caption::Uncaptioned,
                    content: SectionContent::Paragraph("no special capabilities".into()),
                };
            }
            SectionBody::from(dictionary_table(rows))
        }
        OwnCapabilities::NotRunning => SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("Tailscale is not running".into()),
        },
    }
}

pub struct OwnNode {
    pub state: ChildState,
    pub sections: BTreeMap<OwnNodeSection, SectionNode<OwnNode>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OwnNodeSection {
    Machine,
    Capabilities,
}

impl Default for OwnNode {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    OwnNodeSection::Machine,
                    SectionNode::<OwnNode>::listed(
                        TailscaleSource::NAME,
                        |_node, input, _config, _clock| {
                            input.tailscale.section(own_machine_section)
                        },
                    ),
                ),
                (
                    OwnNodeSection::Capabilities,
                    SectionNode::<OwnNode>::listed(
                        "Capabilities",
                        |_node, input, _config, _clock| {
                            input.tailscale.section(capabilities_section)
                        },
                    ),
                ),
            ]),
        }
    }
}

impl Display for OwnNode {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("This machine")
    }
}

impl Index<OwnNodeSection> for OwnNode {
    type Output = SectionNode<OwnNode>;

    fn index(&self, section: OwnNodeSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for OwnNode {
    type ChildKey = OwnNodeSection;
    type Child = SectionNode<OwnNode>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = TailnetInput<'parent>;
    type Message = TailnetIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = OwnNodeSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<TailnetGroup> for OwnNode {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: TailnetInput<'_>, _clock: Clock) -> Presence {
        running_presence(input.tailscale)
    }

    fn icon<'node>(
        &'node self,
        _input: TailnetInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, TailnetIndicatorMessage> {
        IconGlyph::from(Phosphor::IdentificationBadge(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        input: TailnetInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, TailnetIndicatorMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(input.tailscale).view(config, |tailscale| {
            match tailscale {
                Tailscale::Running(tailnet) => {
                    panel_text(&config.theme.font, tailnet.own_node.name.as_str()).into()
                }
                Tailscale::Stopped | Tailscale::Starting => Space::new().into(),
            }
        }))
    }
}
