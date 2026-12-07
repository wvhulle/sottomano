use std::borrow::Cow;

use corredo::popovers::{MenuRow, MenuRowContent};
use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::{glyph_looks, status_glyph},
        menu_row_metrics::menu_metrics,
        themed_text::panel_text,
    },
};
use sottomano_system_commands::sink_write_errors::GuestPowerError;
use sottomano_toml_config::Config;

use super::ContainerFamily;
use crate::{
    bottom_end_zone::virtualization_menu::row_power::{
        RowPower, power_change_task, power_switched,
    },
    group_indicators::node_tree::{
        HoverCarded, IndicatorState, NodeAction, NodeCard, NodeGestures, NodePlace,
        NodeStateMessage, PanelItem, PanelNode,
    },
};

pub enum MemberLabel {
    Labeled(String),
    Unlabeled,
}

pub struct FamilyMemberRow<Family: ContainerFamily> {
    pub member: Family::Member,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum FamilyMemberMessage {
    Pressed,
    PowerRefused(GuestPowerError),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for FamilyMemberMessage {
    fn from(message: NodeStateMessage) -> Self {
        FamilyMemberMessage::State(message)
    }
}

impl<Family: ContainerFamily> FamilyMemberRow<Family> {
    pub fn icon_view<'node>(&self, config: &Config) -> Element<'node, FamilyMemberMessage> {
        status_glyph(
            Family::member_glyph(&self.member),
            Family::member_look(&self.member),
            config.theme.font.icon_size_px,
        )
    }

    pub fn value_view<'node>(
        &self,
        config: &Config,
        place: NodePlace,
    ) -> Element<'node, FamilyMemberMessage> {
        let power_glyph = self.gestures(config, place).power_glyph();
        match Family::member_label(&self.member) {
            MemberLabel::Labeled(label) => power_switched(
                config,
                panel_text(&config.theme.font, label).into(),
                power_glyph,
            ),
            MemberLabel::Unlabeled => power_glyph.view(config),
        }
    }
}

impl<Family: ContainerFamily> PanelNode for FamilyMemberRow<Family> {
    type Message = FamilyMemberMessage;
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        place: NodePlace,
    ) -> Element<'node, FamilyMemberMessage> {
        match place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => self
                .gestures(config, place)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(glyph_looks(
                            Family::member_glyph(&self.member),
                            Family::member_look(&self.member),
                            config.theme.font.icon_size_px,
                        ))
                        .value(self.value_view(config, place))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(self.icon_view(config))
                .value(self.value_view(config, place))
                .pressed_by(self.gestures(config, place))
                .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config, place),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _place: NodePlace,
    ) -> NodeGestures<'node, FamilyMemberMessage> {
        Family::member_power(&self.member)
            .gestures(Family::POWER_HINTS, FamilyMemberMessage::Pressed)
    }

    fn update(
        &mut self,
        message: FamilyMemberMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<FamilyMemberMessage> {
        match message {
            FamilyMemberMessage::Pressed => match Family::member_power(&self.member) {
                RowPower::SwitchedOn(request) | RowPower::Stoppable(request) => NodeAction::Run(
                    power_change_task(Family::stop(request), FamilyMemberMessage::PowerRefused),
                ),
                RowPower::SwitchedOff(request) => NodeAction::Run(power_change_task(
                    Family::start(request),
                    FamilyMemberMessage::PowerRefused,
                )),
                RowPower::Unpowered => NodeAction::None,
            },
            FamilyMemberMessage::PowerRefused(refusal) => {
                tracing::warn!(group = Family::GROUP_NAME, error = %refusal, "power change refused");
                NodeAction::None
            }
            FamilyMemberMessage::State(message) => self.state.update(message),
        }
    }
}

impl<Family: ContainerFamily> HoverCarded for FamilyMemberRow<Family> {
    type CardInput<'input> = NodePlace;

    fn name(&self) -> NodeName {
        NodeName::Named(Cow::Owned(Family::member_name(&self.member)))
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let sections = { Family::member_sections(&self.member, clock) };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
