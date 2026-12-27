use std::collections::BTreeMap;

use sottomano_panel_nodes::group_indicators::node_tree::{
    Presence, SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::hover_cards::hover_card_body::Section;
use sottomano_system_readings::{
    Source,
    login_session_presence::{
        idle_session_actions::IdleAction, kernel_sleep_obstacles::SleepObstaclesSource,
    },
};

use super::{
    IdleChainState,
    pause_blocker_indicators::{BlockerOrigin, sleep_state_answers::sleep_state_section},
};

pub const STAGE_SCHEDULE_TITLE: &str = "Schedule";

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StageSection {
    Schedule,
    SleepStates,
    Blockers(BlockerOrigin),
}

const fn blocker_origins(stage: IdleAction) -> &'static [BlockerOrigin] {
    match stage {
        IdleAction::Lock | IdleAction::ScreenOff => &[BlockerOrigin::IdleTimers],
        IdleAction::Sleep => &[
            BlockerOrigin::SleepState,
            BlockerOrigin::SleepLock,
            BlockerOrigin::LogindIdleAction,
            BlockerOrigin::IdleTimers,
        ],
        IdleAction::Hibernate => &[
            BlockerOrigin::Kernel,
            BlockerOrigin::SleepState,
            BlockerOrigin::SleepLock,
            BlockerOrigin::IdleTimers,
        ],
        IdleAction::PowerOff => &[BlockerOrigin::ShutdownLock, BlockerOrigin::IdleTimers],
    }
}

fn origin_presence<Indicator>(
    indicator: &Indicator,
    chain_state: &IdleChainState,
    origin: BlockerOrigin,
) -> Presence
where
    for<'node> IdleAction: From<&'node Indicator>,
{
    match chain_state
        .stage_blockers(IdleAction::from(indicator), origin)
        .next()
    {
        Some(_) => Presence::Listed,
        None => Presence::Unlisted,
    }
}

fn origin_section<Indicator>(
    indicator: &Indicator,
    chain_state: &IdleChainState,
    origin: BlockerOrigin,
) -> Section
where
    for<'node> IdleAction: From<&'node Indicator>,
{
    chain_state.blocker_section(IdleAction::from(indicator), origin)
}

fn blocker_section_node<Indicator>(origin: BlockerOrigin) -> SectionNode<Indicator>
where
    Indicator: for<'parent> PanelNode<ChildInput<'parent> = &'parent IdleChainState>,
    for<'node> IdleAction: From<&'node Indicator>,
{
    let title = origin.title();
    match origin {
        BlockerOrigin::Kernel => SectionNode {
            title,
            presence: |node, input| origin_presence(node, input, BlockerOrigin::Kernel),
            draw: |node, input, _config, _clock| origin_section(node, input, BlockerOrigin::Kernel),
        },
        BlockerOrigin::SleepState => SectionNode {
            title,
            presence: |node, input| origin_presence(node, input, BlockerOrigin::SleepState),
            draw: |node, input, _config, _clock| {
                origin_section(node, input, BlockerOrigin::SleepState)
            },
        },
        BlockerOrigin::SleepLock => SectionNode {
            title,
            presence: |node, input| origin_presence(node, input, BlockerOrigin::SleepLock),
            draw: |node, input, _config, _clock| {
                origin_section(node, input, BlockerOrigin::SleepLock)
            },
        },
        BlockerOrigin::ShutdownLock => SectionNode {
            title,
            presence: |node, input| origin_presence(node, input, BlockerOrigin::ShutdownLock),
            draw: |node, input, _config, _clock| {
                origin_section(node, input, BlockerOrigin::ShutdownLock)
            },
        },
        BlockerOrigin::LogindIdleAction => SectionNode {
            title,
            presence: |node, input| origin_presence(node, input, BlockerOrigin::LogindIdleAction),
            draw: |node, input, _config, _clock| {
                origin_section(node, input, BlockerOrigin::LogindIdleAction)
            },
        },
        BlockerOrigin::IdleTimers => SectionNode {
            title,
            presence: |node, input| origin_presence(node, input, BlockerOrigin::IdleTimers),
            draw: |node, input, _config, _clock| {
                origin_section(node, input, BlockerOrigin::IdleTimers)
            },
        },
    }
}

pub fn stage_sections<Indicator>(
    stage: IdleAction,
) -> BTreeMap<StageSection, SectionNode<Indicator>>
where
    Indicator: for<'parent> PanelNode<ChildInput<'parent> = &'parent IdleChainState>,
    for<'node> IdleAction: From<&'node Indicator>,
{
    let mut sections: BTreeMap<_, _> = blocker_origins(stage)
        .iter()
        .map(|origin| {
            (
                StageSection::Blockers(*origin),
                blocker_section_node(*origin),
            )
        })
        .collect();
    sections.insert(
        StageSection::Schedule,
        SectionNode::<Indicator>::listed(STAGE_SCHEDULE_TITLE, |node, input, _config, clock| {
            input.stage_schedule_section(IdleAction::from(node), clock)
        }),
    );
    if stage == IdleAction::Sleep {
        sections.insert(
            StageSection::SleepStates,
            SectionNode::<Indicator>::listed(
                SleepObstaclesSource::NAME,
                |_node, input, _config, _clock| input.sleep_obstacles.section(sleep_state_section),
            ),
        );
    }
    sections
}
