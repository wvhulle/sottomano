use corredo::{
    popovers::{MenuItem, MenuRowEmphasis, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Task};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        DrawPlacement, GroupState, NodeAction, NodeOpening, NodeStateMessage, PanelNode,
    },
    layer_appearance_controls::{AppearanceMessage, LayerAppearanceControls},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::shell_layer_appearance::ShellLayer,
};
use sottomano_toml_config::Config;

use crate::settings_menu::settings_group_header::{settings_group_header, settings_panel_strip};

#[derive(Debug, Clone)]
pub enum TooltipSettingsMessage {
    Appearance(AppearanceMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for TooltipSettingsMessage {
    fn from(message: NodeStateMessage) -> Self {
        TooltipSettingsMessage::State(message)
    }
}

pub struct TooltipSettingsGroup {
    pub layer: LayerAppearanceControls,
    pub state: GroupState,
}

impl Default for TooltipSettingsGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::sole(
            IndicatorGroupFamily::TooltipSettings,
        ));
        Self {
            layer: LayerAppearanceControls::new(ShellLayer::Tooltips, &state),
            state,
        }
    }
}

impl TooltipSettingsGroup {
    pub fn load() -> Task<TooltipSettingsMessage> {
        LayerAppearanceControls::load(ShellLayer::Tooltips).map(TooltipSettingsMessage::Appearance)
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, TooltipSettingsMessage>> {
        self.layer
            .rows_view(config, clock, layout, &self.state)
            .into_iter()
            .map(|row| row.map(TooltipSettingsMessage::Appearance))
            .collect()
    }
}

impl TooltipSettingsGroup {
    fn pinned_rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
    ) -> Vec<Element<'node, TooltipSettingsMessage>> {
        self.layer
            .pinned_views(config, clock, &self.state)
            .into_iter()
            .map(|row| row.map(TooltipSettingsMessage::Appearance))
            .collect()
    }
}

impl PanelNode for TooltipSettingsGroup {
    type Message = TooltipSettingsMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, TooltipSettingsMessage> {
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => {
                settings_group_header(
                    config,
                    layout,
                    &self.name(),
                    Phosphor::ChatCenteredText(Weight::Regular).into(),
                    self.state.toggles(config, MenuRowEmphasis::Plain),
                )
            }
            DrawPlacement::PanelItem => settings_panel_strip(
                config,
                Phosphor::ChatCenteredText(Weight::Regular).into(),
                &self.state,
                self.pinned_rows_view(config, clock),
            ),
            DrawPlacement::Handle(_) => {
                IconGlyph::from(Phosphor::ChatCenteredText(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color)
            }
        }
    }

    fn update(
        &mut self,
        message: TooltipSettingsMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<TooltipSettingsMessage> {
        match message {
            TooltipSettingsMessage::Appearance(appearance) => self
                .layer
                .update(appearance, config, clock, &self.state)
                .map(TooltipSettingsMessage::Appearance),
            TooltipSettingsMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.layer
                        .forward_to_rows(&message, config, clock, &self.state)
                        .map(TooltipSettingsMessage::Appearance),
                ])
            }
            TooltipSettingsMessage::State(message) => {
                let changed = self.state.update(message);
                if self.state.opening() == NodeOpening::Closed {
                    self.layer.close();
                }
                NodeAction::Batch(vec![
                    changed,
                    self.layer
                        .forward_to_rows(
                            &NodeStateMessage::GroupChanged,
                            config,
                            clock,
                            &self.state,
                        )
                        .map(TooltipSettingsMessage::Appearance),
                ])
            }
        }
    }
}

impl TooltipSettingsGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::TooltipSettings.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        self.layer.card(row, config, clock, &self.state)
    }
}
