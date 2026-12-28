use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    press_actions::{MouseGesture, PressAction},
    theming::text_color,
};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, GestureResponse, IndicatorNode, NodeGestures, PressStates, SectionNode,
    panel_node::PanelNode,
    press_states::{PressNode, PressOffer},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_keys::steam_library_indicators::SteamCollectionKey,
};
use sottomano_system_readings::steam_client_files::steam_collections::SteamCollectionId;
use sottomano_toml_config::Config;

use super::filtered_collections::FilteredCollections;

pub(super) fn funnel_view<'node, Message: 'node>(config: &Config) -> Element<'node, Message> {
    IconGlyph::from(Phosphor::Funnel(Weight::Regular))
        .view(config.theme.font.icon_size_px, text_color)
}

#[derive(Debug, Clone)]
pub struct OpenCollection {
    pub collection_id: SteamCollectionId,
}

pub struct FilteredCollection {
    pub state: ChildState,
    pub collection: SteamCollectionKey,
    pub sections: BTreeMap<FilteredCollectionSection, SectionNode<FilteredCollection>>,
    pub press_states: PressStates<FilteredCollection, ()>,
}

impl FilteredCollection {
    pub(crate) fn listed_sections()
    -> BTreeMap<FilteredCollectionSection, SectionNode<FilteredCollection>> {
        BTreeMap::new()
    }

    pub(crate) fn listed_presses() -> PressStates<FilteredCollection, ()> {
        PressStates {
            current: |_node, ()| PressOffer::Offered(()),
            presses: BTreeMap::from([(
                (),
                vec![PressNode {
                    gesture: MouseGesture::LeftClick,
                    does: "open this collection in Steam",
                    respond: |node: &FilteredCollection, (), (), _config| {
                        GestureResponse::Sends(OpenCollection {
                            collection_id: node.collection.collection_id.clone(),
                        })
                    },
                }],
            )]),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FilteredCollectionSection {}

impl From<SteamCollectionKey> for FilteredCollection {
    fn from(collection: SteamCollectionKey) -> Self {
        Self {
            state: ChildState::default(),
            collection,
            sections: Self::listed_sections(),
            press_states: Self::listed_presses(),
        }
    }
}

impl Display for FilteredCollection {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        self.collection.fmt(formatter)
    }
}

impl Index<FilteredCollectionSection> for FilteredCollection {
    type Output = SectionNode<FilteredCollection>;

    fn index(&self, section: FilteredCollectionSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for FilteredCollection {
    type ChildKey = FilteredCollectionSection;
    type Child = SectionNode<FilteredCollection>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ();
    type Message = OpenCollection;

    fn child_keys(&self) -> impl Iterator<Item = FilteredCollectionSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<FilteredCollections> for FilteredCollection {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn icon<'node>(
        &'node self,
        _input: (),
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, OpenCollection> {
        funnel_view(config)
    }

    fn gestures<'node>(
        &'node self,
        input: (),
        config: &'node Config,
    ) -> NodeGestures<'node, OpenCollection> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
