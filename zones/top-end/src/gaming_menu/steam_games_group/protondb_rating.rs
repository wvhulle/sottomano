use std::sync::Arc;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction, NodeStateMessage,
    PanelItem, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::read_once_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table, shown_hover_card::HoverCard},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::menu_row_metrics::menu_metrics,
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

pub(super) const PROTONDB_NAME: &str = "ProtonDB";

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

pub struct ProtonDbRow {
    pub app_id: SteamAppId,
    pub compatibility: LatestSourceValue<ProtonDbCompatibilitySource>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum ProtonDbMessage {
    Compatibility(
        Result<Arc<ProtonDbCompatibility>, <ProtonDbCompatibilitySource as Source>::SourceError>,
    ),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for ProtonDbMessage {
    fn from(message: NodeStateMessage) -> Self {
        ProtonDbMessage::State(message)
    }
}

impl PanelNode for ProtonDbRow {
    type Message = ProtonDbMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, ProtonDbMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, ProtonDbMessage> {
            IconGlyph::from(Phosphor::LinuxLogo(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                PanelItem::new(icon_view(config)).view(&self.state, parent_state, config)
            }
            DrawPlacement::Handle(_) => Space::new().into(),
        }
    }

    fn update(
        &mut self,
        message: ProtonDbMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<ProtonDbMessage> {
        match message {
            ProtonDbMessage::Compatibility(delivery) => {
                self.compatibility.receive_read_once(delivery);
                NodeAction::None
            }
            ProtonDbMessage::State(message) => self.state.update(message, parent_state),
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<ProtonDbMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Open => read_once_subscription(ProtonDbCompatibilitySource {
                steam_app_id: self.app_id,
            })
            .map(ProtonDbMessage::Compatibility),
            Liveness::Shown | Liveness::Closed => Subscription::none(),
        }
    }
}

impl CardedNode for ProtonDbRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(PROTONDB_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = {
            let app_id = self.app_id;
            self.compatibility
                .section(|compatibility| compatibility_section(app_id, compatibility))
        };
        self.gestures(config, from_parent).hover_card([sections])
    }
}
