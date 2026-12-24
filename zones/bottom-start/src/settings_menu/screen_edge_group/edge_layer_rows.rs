use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::Element;
use sottomano_panel_nodes::{
    edge_layer_behaviour::{
        EdgeLayerBehaviour, EdgeLayerBehaviours, EdgeRestingForm, WindowOverlap,
    },
    group_indicators::{
        node_tree::{
            CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
            PanelNode,
        },
        toggle_control::SwitchPresses,
    },
    setting_rows::{
        SettingOrigin, pinned_view,
        setting_radio_row::{RadioRowFromParent, RadioRowMessage, SettingRadioRow},
        setting_switch_row::{SettingSwitchRow, SwitchRowFromParent, SwitchRowMessage},
    },
};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
    indicator_group_identity::NodeName,
};
use sottomano_toml_config::{Config, screen_edges::Position};

use super::{ScreenEdgeGroup, ScreenEdgeMessage, sqlite_edge_layers};

#[derive(Debug, Clone)]
pub enum EdgeLayerMessage {
    RestingForm {
        resting_form: EdgeRestingForm,
        message: RadioRowMessage,
    },
    WindowOverlap(SwitchRowMessage),
}

pub struct EdgeLayerRows {
    pub position: Position,
    pub resting_forms: [SettingRadioRow<EdgeRestingForm>; 3],
    pub window_overlap: SettingSwitchRow<WindowOverlap>,
}

const fn resting_form_glyph(resting_form: EdgeRestingForm) -> Phosphor {
    match resting_form {
        EdgeRestingForm::Shown => Phosphor::Eye(Weight::Regular),
        EdgeRestingForm::Compact => Phosphor::CornersIn(Weight::Regular),
        EdgeRestingForm::Hidden => Phosphor::EyeSlash(Weight::Regular),
    }
}

const fn resting_form_picking(resting_form: EdgeRestingForm) -> &'static str {
    match resting_form {
        EdgeRestingForm::Shown => "keep this layer shown at all times",
        EdgeRestingForm::Compact => "shrink this layer until the pointer or a finger reaches it",
        EdgeRestingForm::Hidden => {
            "hide this layer until the pointer or a finger reaches its screen edge"
        }
    }
}

const fn resting_form_name(position: Position, resting_form: EdgeRestingForm) -> &'static str {
    match (position, resting_form) {
        (Position::Top, EdgeRestingForm::Shown) => "Top bar shown",
        (Position::Top, EdgeRestingForm::Compact) => "Top bar compact",
        (Position::Top, EdgeRestingForm::Hidden) => "Top bar hidden",
        (Position::Bottom, EdgeRestingForm::Shown) => "Bottom bar shown",
        (Position::Bottom, EdgeRestingForm::Compact) => "Bottom bar compact",
        (Position::Bottom, EdgeRestingForm::Hidden) => "Bottom bar hidden",
        (Position::Left, EdgeRestingForm::Shown) => "Sidebar shown",
        (Position::Left, EdgeRestingForm::Compact) => "Sidebar compact",
        (Position::Left, EdgeRestingForm::Hidden) => "Sidebar hidden",
    }
}

const fn window_overlap_name(position: Position) -> &'static str {
    match position {
        Position::Top => "Top bar reserves space",
        Position::Bottom => "Bottom bar reserves space",
        Position::Left => "Sidebar reserves space",
    }
}

impl EdgeLayerRows {
    pub fn new(position: Position, group_state: &GroupState) -> Self {
        let row_state = |name| IndicatorState::from(group_state.row_key(&NodeName::fixed(name)));
        let overlap_name = window_overlap_name(position);
        Self {
            position,
            resting_forms: [
                EdgeRestingForm::Shown,
                EdgeRestingForm::Compact,
                EdgeRestingForm::Hidden,
            ]
            .map(|resting_form| {
                let name = resting_form_name(position, resting_form);
                SettingRadioRow {
                    choice: resting_form,
                    name,
                    glyph: resting_form_glyph(resting_form),
                    picking: resting_form_picking(resting_form),
                    state: row_state(name),
                }
            }),
            window_overlap: SettingSwitchRow {
                name: overlap_name,
                glyph: match position {
                    Position::Top | Position::Bottom => {
                        |_| Phosphor::ArrowsInLineVertical(Weight::Regular)
                    }
                    Position::Left => |_| Phosphor::ArrowsInLineHorizontal(Weight::Regular),
                },
                presses: SwitchPresses {
                    turning_on: "keep windows out of the space this layer takes at rest",
                    turning_off: "let windows extend underneath this layer",
                },
                state: row_state(overlap_name),
            },
        }
    }

    fn form_input(behaviour: EdgeLayerBehaviour) -> RadioRowFromParent<EdgeRestingForm> {
        RadioRowFromParent {
            selected: behaviour.resting_form,
        }
    }

    fn overlap_input(behaviour: EdgeLayerBehaviour) -> SwitchRowFromParent<WindowOverlap> {
        SwitchRowFromParent {
            setting: behaviour.window_overlap,
            origin: SettingOrigin::Unthemed,
        }
    }

    fn form_view<'node>(
        row: &'node SettingRadioRow<EdgeRestingForm>,
        behaviour: EdgeLayerBehaviour,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        group_state: &'node GroupState,
    ) -> Element<'node, EdgeLayerMessage> {
        let resting_form = row.choice;
        row.view(
            config,
            clock,
            placement,
            Self::form_input(behaviour),
            group_state,
        )
        .map(move |message| EdgeLayerMessage::RestingForm {
            resting_form,
            message,
        })
    }

    fn overlap_view<'node>(
        &'node self,
        behaviour: EdgeLayerBehaviour,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        group_state: &'node GroupState,
    ) -> Element<'node, EdgeLayerMessage> {
        self.window_overlap
            .view(
                config,
                clock,
                placement,
                Self::overlap_input(behaviour),
                group_state,
            )
            .map(EdgeLayerMessage::WindowOverlap)
    }

    pub fn rows_view<'node>(
        &'node self,
        behaviour: EdgeLayerBehaviour,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        group_state: &'node GroupState,
    ) -> Vec<MenuItem<'node, ScreenEdgeMessage>> {
        let place = DrawPlacement::MenuRow(layout);
        let position = self.position;
        let lift = move |message| ScreenEdgeMessage::EdgeLayer { position, message };
        self.resting_forms
            .iter()
            .map(|row| {
                row.state.menu_item(
                    Self::form_view(row, behaviour, config, clock, place, group_state).map(lift),
                    group_state,
                )
            })
            .chain([self.window_overlap.state.menu_item(
                self.overlap_view(behaviour, config, clock, place, group_state)
                    .map(lift),
                group_state,
            )])
            .collect()
    }

    pub fn pinned_rows_view<'node>(
        &'node self,
        behaviour: EdgeLayerBehaviour,
        config: &'node Config,
        clock: Clock,
        group_state: &'node GroupState,
    ) -> Vec<Element<'node, EdgeLayerMessage>> {
        let place = DrawPlacement::PanelItem;
        self.resting_forms
            .iter()
            .flat_map(|row| {
                pinned_view(row.state.effective_pin(group_state), || {
                    Self::form_view(row, behaviour, config, clock, place, group_state)
                })
            })
            .chain(pinned_view(
                self.window_overlap.state.effective_pin(group_state),
                || self.overlap_view(behaviour, config, clock, place, group_state),
            ))
            .collect()
    }

    pub fn forward_state(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
        group_state: &GroupState,
    ) -> NodeAction<EdgeLayerMessage> {
        NodeAction::Batch(
            self.resting_forms
                .iter_mut()
                .map(|row| {
                    let resting_form = row.choice;
                    row.update(
                        RadioRowMessage::State(message.clone()),
                        config,
                        clock,
                        group_state,
                    )
                    .map(move |message| EdgeLayerMessage::RestingForm {
                        resting_form,
                        message,
                    })
                })
                .chain([self
                    .window_overlap
                    .update(
                        SwitchRowMessage::State(message.clone()),
                        config,
                        clock,
                        group_state,
                    )
                    .map(EdgeLayerMessage::WindowOverlap)])
                .collect(),
        )
    }

    pub fn card(
        &self,
        behaviour: EdgeLayerBehaviour,
        config: &Config,
        clock: Clock,
        row: &NodeName,
        group_state: &GroupState,
    ) -> Option<HoverCard> {
        if *row == self.window_overlap.name() {
            return Some(self.window_overlap.hover_card(
                config,
                clock,
                Self::overlap_input(behaviour),
                group_state,
            ));
        }
        self.resting_forms
            .iter()
            .find(|form_row| *row == form_row.name())
            .map(|form_row| {
                form_row.hover_card(config, clock, Self::form_input(behaviour), group_state)
            })
    }

    pub fn update(
        &mut self,
        message: EdgeLayerMessage,
        behaviours: &mut EdgeLayerBehaviours,
        config: &Config,
        clock: Clock,
        group_state: &GroupState,
    ) -> NodeAction<EdgeLayerMessage> {
        let behaviour = behaviours.edge_mut(self.position);
        match message {
            EdgeLayerMessage::RestingForm {
                resting_form,
                message: RadioRowMessage::Pressed,
            } => {
                behaviour.resting_form = resting_form;
                persisted(self.position, *behaviour)
            }
            EdgeLayerMessage::WindowOverlap(SwitchRowMessage::Pressed) => {
                behaviour.window_overlap = behaviour.window_overlap.toggled();
                persisted(self.position, *behaviour)
            }
            EdgeLayerMessage::WindowOverlap(SwitchRowMessage::ResetToTheme) => NodeAction::None,
            EdgeLayerMessage::RestingForm {
                resting_form,
                message,
            } => self
                .resting_forms
                .iter_mut()
                .find(|row| row.choice == resting_form)
                .map_or(NodeAction::None, |row| {
                    row.update(message, config, clock, group_state)
                        .map(move |message| EdgeLayerMessage::RestingForm {
                            resting_form,
                            message,
                        })
                }),
            EdgeLayerMessage::WindowOverlap(message) => self
                .window_overlap
                .update(message, config, clock, group_state)
                .map(EdgeLayerMessage::WindowOverlap),
        }
    }
}

impl ScreenEdgeGroup {
    pub(super) fn update_edge_layer(
        &mut self,
        position: Position,
        message: EdgeLayerMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ScreenEdgeMessage> {
        self.edge_layer_rows
            .edge_mut(position)
            .update(message, &mut self.edge_layers, config, clock, &self.state)
            .map(move |message| ScreenEdgeMessage::EdgeLayer { position, message })
    }
}

fn persisted(position: Position, behaviour: EdgeLayerBehaviour) -> NodeAction<EdgeLayerMessage> {
    NodeAction::Run(logged_failure_task(
        "edge layer behaviour: save".to_owned(),
        sqlite_edge_layers::save(position, behaviour),
    ))
}
