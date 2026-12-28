use iced::Rectangle;
use iced_test::selector::{Candidate, Selector};
use sottomano_panel_nodes::group_menus::group_menu_state::{GroupMenuPin, PanelPin};
use sottomano_surfaces::{
    hover_cards::HoverTarget, menu_handles::node_key::NodeKey, node_paths::IndicatorPath,
};

pub struct HoveredWidget {
    pub hover_target: HoverTarget,
}

impl Selector for HoveredWidget {
    type Output = Rectangle;

    fn select(&mut self, candidate: Candidate<'_>) -> Option<Rectangle> {
        let Candidate::Custom { bounds, state, .. } = candidate else {
            return None;
        };
        let marks_hovered_row = match &self.hover_target {
            HoverTarget::Node(NodeKey::Row(indicator_key)) => {
                state.downcast_ref::<IndicatorPath>() == Some(indicator_key)
            }
            _ => false,
        };
        (marks_hovered_row || state.downcast_ref::<HoverTarget>() == Some(&self.hover_target))
            .then_some(bounds)
    }

    fn description(&self) -> String {
        format!("the hover area of {:?}", self.hover_target)
    }
}

pub struct MenuPinWidget {
    pub menu_pin: GroupMenuPin,
}

impl Selector for MenuPinWidget {
    type Output = Rectangle;

    fn select(&mut self, candidate: Candidate<'_>) -> Option<Rectangle> {
        let Candidate::Custom { bounds, state, .. } = candidate else {
            return None;
        };
        (state.downcast_ref::<GroupMenuPin>() == Some(&self.menu_pin)).then_some(bounds)
    }

    fn description(&self) -> String {
        format!("the menu pin of {:?}", self.menu_pin)
    }
}

pub struct PanelReleaseWidget {
    pub panel_pin: PanelPin,
}

impl Selector for PanelReleaseWidget {
    type Output = Rectangle;

    fn select(&mut self, candidate: Candidate<'_>) -> Option<Rectangle> {
        let Candidate::Custom { bounds, state, .. } = candidate else {
            return None;
        };
        (state.downcast_ref::<PanelPin>() == Some(&self.panel_pin)).then_some(bounds)
    }

    fn description(&self) -> String {
        format!("the release row of {:?}", self.panel_pin)
    }
}

pub struct AnyHoveredWidget;

impl Selector for AnyHoveredWidget {
    type Output = HoverTarget;

    fn select(&mut self, candidate: Candidate<'_>) -> Option<HoverTarget> {
        let Candidate::Custom { state, .. } = candidate else {
            return None;
        };
        state.downcast_ref::<HoverTarget>().cloned()
    }

    fn description(&self) -> String {
        "every hover area".to_owned()
    }
}
