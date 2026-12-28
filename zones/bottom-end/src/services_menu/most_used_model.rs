use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, IndicatorNode, Presence, SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::{Caption, Section, SectionBody, SectionContent},
    localized_text::amount_text::spend_text,
    shell_theme::themed_text::panel_text,
};
use sottomano_toml_config::Config;

use super::model_spend_ranking_table::ModelSpendRanking;
const MOST_USED_MODEL_NAME: &str = "Most used model";

const MOST_USED_SPEND_NAME: &str = "Most used model spend";

pub type UsageRanking<Group, const SPANS: usize> =
    fn(<Group as PanelNode>::ChildInput<'_>) -> Option<ModelSpendRanking<SPANS>>;

pub type RankedSection<Group> = fn(<Group as PanelNode>::ChildInput<'_>, SectionBody) -> Section;

fn unranked_body() -> SectionBody {
    SectionBody {
        caption: Caption::Uncaptioned,
        content: SectionContent::Paragraph("no usage in these spans".into()),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MostUsedModelSection {
    SpendPerModel,
    Tokens,
}

pub struct MostUsedModel<Group: PanelNode + 'static, const SPANS: usize> {
    pub state: ChildState,
    pub ranking: UsageRanking<Group, SPANS>,
    pub ranked_section: RankedSection<Group>,
    pub sections: BTreeMap<MostUsedModelSection, SectionNode<MostUsedModel<Group, SPANS>>>,
}

impl<Group: PanelNode + 'static, const SPANS: usize> MostUsedModel<Group, SPANS> {
    #[must_use]
    pub fn new(
        source_title: &'static str,
        ranking: UsageRanking<Group, SPANS>,
        ranked_section: RankedSection<Group>,
    ) -> Self {
        Self {
            state: ChildState::default(),
            ranking,
            ranked_section,
            sections: BTreeMap::from([
                (
                    MostUsedModelSection::SpendPerModel,
                    SectionNode::<Self>::listed(source_title, |node, input, _config, _clock| {
                        (node.ranked_section)(
                            input,
                            match (node.ranking)(input) {
                                Some(ranking) => SectionBody::from(&ranking),
                                None => unranked_body(),
                            },
                        )
                    }),
                ),
                (
                    MostUsedModelSection::Tokens,
                    SectionNode::<Self>::listed("Tokens", |node, input, _config, _clock| {
                        (node.ranked_section)(
                            input,
                            match (node.ranking)(input) {
                                Some(ranking) => ranking.token_table(),
                                None => unranked_body(),
                            },
                        )
                    }),
                ),
            ]),
        }
    }
}

impl<Group: PanelNode + 'static, const SPANS: usize> Display for MostUsedModel<Group, SPANS> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(MOST_USED_MODEL_NAME)
    }
}

impl<Group: PanelNode + 'static, const SPANS: usize> Index<MostUsedModelSection>
    for MostUsedModel<Group, SPANS>
{
    type Output = SectionNode<MostUsedModel<Group, SPANS>>;

    fn index(&self, section: MostUsedModelSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl<Group: PanelNode + 'static, const SPANS: usize> PanelNode for MostUsedModel<Group, SPANS> {
    type ChildKey = MostUsedModelSection;
    type Child = SectionNode<MostUsedModel<Group, SPANS>>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = Group::ChildInput<'parent>;
    type Message = Group::ChildMessage;

    fn child_keys(&self) -> impl Iterator<Item = MostUsedModelSection> {
        self.sections.keys().copied()
    }
}

impl<Group: PanelNode + 'static, const SPANS: usize> IndicatorNode<Group>
    for MostUsedModel<Group, SPANS>
{
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: Group::ChildInput<'_>, _clock: Clock) -> Presence {
        match (self.ranking)(input) {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    fn icon<'node>(
        &'node self,
        _input: Group::ChildInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, Group::ChildMessage> {
        IconGlyph::from(Phosphor::Sparkle(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        input: Group::ChildInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, Group::ChildMessage> {
        match (self.ranking)(input)
            .as_ref()
            .and_then(ModelSpendRanking::top)
        {
            Some(spend) => ControlledValue::Uncontrolled(
                panel_text(&config.theme.font, spend.model.clone()).into(),
            ),
            None => ControlledValue::Absent,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MostUsedSpendSection {
    ShareOfSpend,
}

pub struct MostUsedSpend<Group: PanelNode + 'static, const SPANS: usize> {
    pub state: ChildState,
    pub ranking: UsageRanking<Group, SPANS>,
    pub ranked_section: RankedSection<Group>,
    pub sections: BTreeMap<MostUsedSpendSection, SectionNode<MostUsedSpend<Group, SPANS>>>,
}

impl<Group: PanelNode + 'static, const SPANS: usize> MostUsedSpend<Group, SPANS> {
    #[must_use]
    pub fn new(
        source_title: &'static str,
        ranking: UsageRanking<Group, SPANS>,
        ranked_section: RankedSection<Group>,
    ) -> Self {
        Self {
            state: ChildState::default(),
            ranking,
            ranked_section,
            sections: BTreeMap::from([(
                MostUsedSpendSection::ShareOfSpend,
                SectionNode::<Self>::listed(source_title, |node, input, _config, _clock| {
                    (node.ranked_section)(
                        input,
                        match (node.ranking)(input) {
                            Some(ranking) => ranking.top_model_share(),
                            None => unranked_body(),
                        },
                    )
                }),
            )]),
        }
    }
}

impl<Group: PanelNode + 'static, const SPANS: usize> Display for MostUsedSpend<Group, SPANS> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(MOST_USED_SPEND_NAME)
    }
}

impl<Group: PanelNode + 'static, const SPANS: usize> Index<MostUsedSpendSection>
    for MostUsedSpend<Group, SPANS>
{
    type Output = SectionNode<MostUsedSpend<Group, SPANS>>;

    fn index(&self, section: MostUsedSpendSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl<Group: PanelNode + 'static, const SPANS: usize> PanelNode for MostUsedSpend<Group, SPANS> {
    type ChildKey = MostUsedSpendSection;
    type Child = SectionNode<MostUsedSpend<Group, SPANS>>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = Group::ChildInput<'parent>;
    type Message = Group::ChildMessage;

    fn child_keys(&self) -> impl Iterator<Item = MostUsedSpendSection> {
        self.sections.keys().copied()
    }
}

impl<Group: PanelNode + 'static, const SPANS: usize> IndicatorNode<Group>
    for MostUsedSpend<Group, SPANS>
{
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: Group::ChildInput<'_>, _clock: Clock) -> Presence {
        match (self.ranking)(input) {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    fn icon<'node>(
        &'node self,
        _input: Group::ChildInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, Group::ChildMessage> {
        IconGlyph::from(Phosphor::Coins(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        input: Group::ChildInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, Group::ChildMessage> {
        match (self.ranking)(input)
            .as_ref()
            .and_then(ModelSpendRanking::top)
        {
            Some(spend) => ControlledValue::Uncontrolled(
                panel_text(&config.theme.font, spend_text(&spend.cost)).into(),
            ),
            None => ControlledValue::Absent,
        }
    }
}
