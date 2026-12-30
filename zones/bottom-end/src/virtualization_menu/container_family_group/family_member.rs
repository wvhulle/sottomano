use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, press_actions::PressAction};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, ChildState, IndicatorNode, NodeAction, NodeGestures, Presence, PressStates,
    SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::icon_glyph::IconGlyph,
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        latest_source_value::LatestSourceValue,
    },
    shell_theme::{engaged_looks::status_glyph, themed_text::panel_text},
};
use sottomano_toml_config::Config;

use super::{ContainerFamily, ContainerFamilyGroup};
use crate::virtualization_menu::guest_power::{
    GuestPower, GuestPowerMessage, PowerPress, power_change_task, power_press_states,
    power_switched,
};

pub enum MemberLabel {
    Labeled(String),
    Unlabeled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemberReading {
    Listed,
    Detailed,
}

#[derive(Clone)]
pub struct FamilyReadings<'parent, Family: ContainerFamily> {
    pub listings: &'parent LatestSourceValue<Family::Listings>,
    pub detail: &'parent LatestSourceValue<Family::Detail>,
}

impl<Family: ContainerFamily> Copy for FamilyReadings<'_, Family> {}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FamilyMemberSection {
    Status,
    Detail,
}

pub struct FamilyMember<Family: ContainerFamily> {
    pub state: ChildState,
    pub member: Family::Member,
    pub sections: BTreeMap<FamilyMemberSection, SectionNode<FamilyMember<Family>>>,
    pub press_states: PressStates<FamilyMember<Family>, PowerPress>,
}

impl<Family: ContainerFamily> FamilyMember<Family> {
    pub(crate) fn listed_sections()
    -> BTreeMap<FamilyMemberSection, SectionNode<FamilyMember<Family>>> {
        BTreeMap::from([
            (
                FamilyMemberSection::Status,
                SectionNode {
                    title: "Status",
                    presence: |node: &Self, _input| match Family::member_reading(&node.member) {
                        MemberReading::Listed => Presence::Listed,
                        MemberReading::Detailed => Presence::Unlisted,
                    },
                    draw: |node, input, _config, clock| {
                        input.listings.titled_section("Status", |_listings| {
                            SectionBody::from(dictionary_table(Family::member_entries(
                                &node.member,
                                clock,
                            )))
                        })
                    },
                },
            ),
            (
                FamilyMemberSection::Detail,
                SectionNode {
                    title: Family::DETAIL_TITLE,
                    presence: |node: &Self, _input| match Family::member_reading(&node.member) {
                        MemberReading::Detailed => Presence::Listed,
                        MemberReading::Listed => Presence::Unlisted,
                    },
                    draw: |node, input, _config, clock| {
                        input
                            .detail
                            .titled_section(Family::DETAIL_TITLE, |_detail| {
                                SectionBody::from(dictionary_table(Family::member_entries(
                                    &node.member,
                                    clock,
                                )))
                            })
                    },
                },
            ),
        ])
    }

    pub(crate) fn listed_presses() -> PressStates<FamilyMember<Family>, PowerPress> {
        power_press_states(
            Family::POWER_PRESSES,
            |node: &Self, _input| Family::member_power(&node.member).press_offer(),
            |_node, press, _input, _config| press.response(GuestPowerMessage::Pressed),
        )
    }
}

impl<Family: ContainerFamily> FamilyMember<Family> {
    pub fn shown(member: Family::Member) -> Self {
        Self {
            state: ChildState::default(),
            member,
            sections: Self::listed_sections(),
            press_states: Self::listed_presses(),
        }
    }
}

impl<Family: ContainerFamily> Display for FamilyMember<Family> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&Family::member_name(&self.member))
    }
}

impl<Family: ContainerFamily> Index<FamilyMemberSection> for FamilyMember<Family> {
    type Output = SectionNode<FamilyMember<Family>>;

    fn index(&self, section: FamilyMemberSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl<Family: ContainerFamily> PanelNode for FamilyMember<Family> {
    type ChildKey = FamilyMemberSection;
    type Child = SectionNode<FamilyMember<Family>>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = FamilyReadings<'parent, Family>;
    type Message = GuestPowerMessage;

    fn child_keys(&self) -> impl Iterator<Item = FamilyMemberSection> {
        self.sections.keys().copied()
    }
}

impl<Family: ContainerFamily> IndicatorNode<ContainerFamilyGroup<Family>> for FamilyMember<Family> {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Family::member_glyph(&self.member)
    }

    fn icon<'node>(
        &'node self,
        _input: FamilyReadings<'node, Family>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, GuestPowerMessage> {
        status_glyph(
            Family::member_glyph(&self.member),
            Family::member_look(&self.member),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: FamilyReadings<'node, Family>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, GuestPowerMessage> {
        let power_glyph = self.press_states.offered(self, input, config).power_glyph();
        match Family::member_label(&self.member) {
            MemberLabel::Labeled(label) => power_switched(
                config,
                panel_text(&config.theme.font, label).into(),
                power_glyph,
            ),
            MemberLabel::Unlabeled => ControlledValue::Uncontrolled(power_glyph.view(config)),
        }
    }

    fn gestures<'node>(
        &'node self,
        input: FamilyReadings<'node, Family>,
        config: &'node Config,
    ) -> NodeGestures<'node, GuestPowerMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }

    fn update(
        &mut self,
        message: GuestPowerMessage,
        _input: FamilyReadings<'_, Family>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<ChildEvent<GuestPowerMessage>> {
        match message {
            GuestPowerMessage::Pressed => match Family::member_power(&self.member) {
                GuestPower::SwitchedOn(request) | GuestPower::Stoppable(request) => {
                    NodeAction::Run(power_change_task(Family::stop(request), |refusal| {
                        ChildEvent::Node(GuestPowerMessage::PowerRefused(refusal))
                    }))
                }
                GuestPower::SwitchedOff(request) => Family::start(request),
                GuestPower::Unpowered => NodeAction::None,
            },
            GuestPowerMessage::PowerRefused(refusal) => {
                tracing::warn!(group = Family::FAMILY.title(), error = %refusal, "power change refused");
                NodeAction::None
            }
        }
    }
}
