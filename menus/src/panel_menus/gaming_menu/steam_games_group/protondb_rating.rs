use std::collections::BTreeMap;

use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::{
    SnapshotSource,
    steam_client_files::{
        protondb_compatibility_summary::{
            ProtonDbCompatibility, ProtonDbSummary, ProtonDbTier, ReportConfidence,
            compatibility_page_url,
        },
        steam_log_lines::SteamAppId,
    },
};
use sottomano_toml_config::Config;

use super::SteamGamesMessage;
use crate::{
    group_indicators::{
        indicator_drawing::NodeIcon,
        panel_node::{ErasedNode, Held, Indicator, PanelNode, SharedSource},
        subscribed_snapshot::SubscribedSnapshot,
    },
    panel_menus::{
        gaming_menu::steam_games_group::SteamGamesInteraction, menu_routing::PanelMenusMessage,
    },
};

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

fn compatibility_sections(
    app_id: SteamAppId,
    compatibility: &ProtonDbCompatibility,
) -> Vec<Section> {
    let page_link = LabeledValue::new(
        "Reports page",
        ValueCell::Link {
            label: "ProtonDB".to_owned(),
            url: compatibility_page_url(app_id),
        },
    );
    match compatibility {
        ProtonDbCompatibility::Rated(summary) => vec![Section::new(
            "Proton compatibility",
            dictionary_table(rating_rows(summary).into_iter().chain([page_link])),
        )],
        ProtonDbCompatibility::Unreported => vec![Section::new(
            "Proton compatibility",
            dictionary_table([LabeledValue::new("Rating", "no reports yet"), page_link]),
        )],
    }
}

pub struct ProtonDbRating<'model> {
    pub app_id: SteamAppId,
    pub compatibility_summaries:
        &'model BTreeMap<SteamAppId, SubscribedSnapshot<ProtonDbCompatibility>>,
}

impl<'model> PanelNode<'model> for ProtonDbRating<'model> {
    type Message = SteamGamesMessage;
    type Interaction = SteamGamesInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed("ProtonDB")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::LinuxLogo(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let app_id = self.app_id;
        let sections = match self.compatibility_summaries.get(&app_id) {
            Some(summary) => summary.sections_described_by(|compatibility| {
                compatibility_sections(app_id, compatibility)
            }),
            None => SubscribedSnapshot::<ProtonDbCompatibility>::default().sections_described_by(
                |compatibility| compatibility_sections(app_id, compatibility),
            ),
        };
        sections
            .into_iter()
            .map(ErasedNode::from)
            .chain([SharedSource::listed(
                ProtonDbCompatibility::NAME,
                move || {
                    snapshot_subscription::<ProtonDbCompatibility>(app_id)
                        .with(app_id)
                        .map(|(app_id, delivery)| {
                            SteamGamesMessage::CompatibilityFetched(app_id, delivery)
                        })
                        .map(PanelMenusMessage::from)
                },
            )])
            .collect()
    }
}

impl<'model> Indicator<'model> for ProtonDbRating<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }
}
