use std::collections::BTreeMap;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, NodeValue,
    PanelItem, PanelNode, Presence,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, dictionary_table, shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::network_connectivity::tailscale_status::{
    NodeCapabilities, OwnCapabilities, Tailnet, Tailscale,
};
use sottomano_toml_config::Config;

use super::running_presence;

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

    pub fn presence(&self, tailscale: &LatestSourceValue<Tailscale>) -> Presence {
        running_presence(tailscale)
    }
}

impl PanelNode for OwnNode {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<Tailscale>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &'node Config,
            tailscale: &'node LatestSourceValue<Tailscale>,
        ) -> Element<'node, NodeStateMessage> {
            NodeValue::from(tailscale).view(config, |tailscale| match tailscale {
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

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config))
                .value(value_view(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
    }
}

impl CardedNode for OwnNode {
    fn name(&self) -> NodeName {
        NodeName::fixed(Self::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let tailscale = from_parent;
        let sections = [
            tailscale.section(|tailscale| {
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
            }),
            tailscale.titled_section("Capabilities", |tailscale_value| {
                let own = &OwnCapabilities::from(tailscale_value);
                match own {
                    OwnCapabilities::Running(capabilities) => {
                        let rows = capability_rows(capabilities);
                        if rows.is_empty() {
                            return SectionBody {
                                caption: Caption::Uncaptioned,
                                content: SectionContent::Paragraph(
                                    "no special capabilities".into(),
                                ),
                            };
                        }
                        SectionBody::from(dictionary_table(rows))
                    }
                    OwnCapabilities::NotRunning => SectionBody {
                        caption: Caption::Uncaptioned,
                        content: SectionContent::Paragraph("Tailscale is not running".into()),
                    },
                }
            }),
        ];
        self.gestures(config, from_parent).hover_card(sections)
    }
}
