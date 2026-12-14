use std::borrow::Cow;

use corredo::popovers::{MenuRow, MenuRowContent};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeGestures,
    NodeStateMessage, PanelItem, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        hover_card_body::shown_hover_card::HoverCard, latest_source_value::LatestSourceValue,
    },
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
use crate::virtualization_menu::row_power::{RowPower, power_change_task, power_switched};

pub enum MemberLabel {
    Labeled(String),
    Unlabeled,
}

pub struct FamilyMemberRow<Family: ContainerFamily> {
    pub member: Family::Member,
    pub state: IndicatorState,
}

pub struct FamilyReadings<'parent, Family: ContainerFamily> {
    pub listings: &'parent LatestSourceValue<Family::Listings>,
    pub detail: &'parent LatestSourceValue<Family::Detail>,
}

impl<Family: ContainerFamily> Clone for FamilyReadings<'_, Family> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<Family: ContainerFamily> Copy for FamilyReadings<'_, Family> {}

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
        family_readings: FamilyReadings<'_, Family>,
    ) -> Element<'node, FamilyMemberMessage> {
        let power_glyph = self.gestures(config, family_readings).power_glyph();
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
    type FromParent<'parent> = FamilyReadings<'parent, Family>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, FamilyMemberMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, from_parent)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(glyph_looks(
                            Family::member_glyph(&self.member),
                            Family::member_look(&self.member),
                            config.theme.font.icon_size_px,
                        ))
                        .value(self.value_view(config, from_parent))
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config))
                .value(self.value_view(config, from_parent))
                .pressed_by(self.gestures(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config, from_parent),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, FamilyMemberMessage> {
        Family::member_power(&self.member)
            .gestures(Family::POWER_HINTS, FamilyMemberMessage::Pressed)
    }

    fn update(
        &mut self,
        message: FamilyMemberMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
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
                tracing::warn!(group = Family::FAMILY.title(), error = %refusal, "power change refused");
                NodeAction::None
            }
            FamilyMemberMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl<Family: ContainerFamily> CardedNode for FamilyMemberRow<Family> {
    fn name(&self) -> NodeName {
        NodeName::Named(Cow::Owned(Family::member_name(&self.member)))
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = {
            Family::member_sections(
                &self.member,
                from_parent.listings,
                from_parent.detail,
                clock,
            )
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
