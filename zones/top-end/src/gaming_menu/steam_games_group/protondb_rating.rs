use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, ChildState, IndicatorNode, Liveness, NodeAction, SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_keys::steam_game_indicators::SteamGameIndicatorKey,
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::{
    Source,
    steam_client_files::{
        protondb_compatibility_summary::{
            ProtonDbCompatibility, ProtonDbCompatibilitySource, ProtonDbSummary, ProtonDbTier,
            ReportConfidence, compatibility_page_url,
        },
        steam_log_lines::SteamAppId,
    },
};
use sottomano_toml_config::Config;

use super::{RunningGameActivity, SteamGame, SteamGameIndicatorMessage};
const fn tier_text(tier: ProtonDbTier) -> &'static str {
    match tier {
        ProtonDbTier::Platinum => "Platinum",
        ProtonDbTier::Gold => "Gold",
        ProtonDbTier::Silver => "Silver",
        ProtonDbTier::Bronze => "Bronze",
        ProtonDbTier::Borked => "Borked",
        ProtonDbTier::Pending => "Pending",
    }
}

const fn confidence_text(confidence: ReportConfidence) -> &'static str {
    match confidence {
        ReportConfidence::Strong => "strong",
        ReportConfidence::Good => "good",
        ReportConfidence::Moderate => "moderate",
        ReportConfidence::Low => "low",
        ReportConfidence::Inadequate => "inadequate",
    }
}

fn rating_rows(summary: &ProtonDbSummary) -> [LabeledValue; 4] {
    [
        LabeledValue::new(
            "Rating",
            format!(
                "{} ({} confidence)",
                tier_text(summary.tier),
                confidence_text(summary.confidence)
            ),
        ),
        LabeledValue::new("Trending", tier_text(summary.trending_tier)),
        LabeledValue::new("Best reported", tier_text(summary.best_reported_tier)),
        LabeledValue::new("Reports", Quantity::count(u64::from(summary.total))),
    ]
}

fn compatibility_section(app_id: SteamAppId, compatibility: &ProtonDbCompatibility) -> SectionBody {
    let page_link = LabeledValue::new(
        "Reports page",
        ValueCell::Link {
            label: "ProtonDB".to_owned(),
            url: compatibility_page_url(app_id),
        },
    );
    match compatibility {
        ProtonDbCompatibility::Rated(summary) => SectionBody::from(dictionary_table(
            rating_rows(summary).into_iter().chain([page_link]),
        )),
        ProtonDbCompatibility::Unreported => SectionBody::from(dictionary_table([
            LabeledValue::new("Rating", "no reports yet"),
            page_link,
        ])),
    }
}

pub struct ProtonDbRating {
    pub state: ChildState,
    pub app_id: SteamAppId,
    pub compatibility: LatestSourceValue<ProtonDbCompatibilitySource>,
    pub sections: BTreeMap<ProtonDbSection, SectionNode<ProtonDbRating>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProtonDbSection {
    Compatibility,
}

impl From<SteamAppId> for ProtonDbRating {
    fn from(app_id: SteamAppId) -> Self {
        Self {
            state: ChildState::default(),
            app_id,
            compatibility: LatestSourceValue::default(),
            sections: BTreeMap::from([(
                ProtonDbSection::Compatibility,
                SectionNode::<ProtonDbRating>::listed(
                    ProtonDbCompatibilitySource::NAME,
                    |node, _activity, _config, _clock| {
                        node.compatibility.section(|compatibility| {
                            compatibility_section(node.app_id, compatibility)
                        })
                    },
                ),
            )]),
        }
    }
}

impl Display for ProtonDbRating {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        SteamGameIndicatorKey::ProtonDb.fmt(formatter)
    }
}

impl Index<ProtonDbSection> for ProtonDbRating {
    type Output = SectionNode<ProtonDbRating>;

    fn index(&self, section: ProtonDbSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for ProtonDbRating {
    type ChildKey = ProtonDbSection;
    type Child = SectionNode<ProtonDbRating>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = RunningGameActivity<'parent>;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = ProtonDbSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<SteamGame> for ProtonDbRating {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn icon<'node>(
        &'node self,
        _input: RunningGameActivity<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, SteamGameIndicatorMessage> {
        IconGlyph::from(Phosphor::LinuxLogo(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn update(
        &mut self,
        message: SteamGameIndicatorMessage,
        _activity: RunningGameActivity<'_>,
        _config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<SteamGameIndicatorMessage>> {
        match message {
            SteamGameIndicatorMessage::Compatibility(delivery) => {
                self.compatibility.receive(delivery, clock);
            }
            SteamGameIndicatorMessage::OpenPage(_) => {}
        }
        NodeAction::None
    }

    fn subscription(
        &self,
        _activity: RunningGameActivity<'_>,
        liveness: Liveness,
        _config: &Config,
    ) -> Subscription<SteamGameIndicatorMessage> {
        match liveness {
            Liveness::Open => source_subscription(ProtonDbCompatibilitySource {
                steam_app_id: self.app_id,
            })
            .map(SteamGameIndicatorMessage::Compatibility),
            Liveness::Shown | Liveness::Closed => Subscription::none(),
        }
    }
}
