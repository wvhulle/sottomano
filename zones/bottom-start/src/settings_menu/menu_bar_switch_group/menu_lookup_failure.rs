use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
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
    indicator_keys::menu_bar_switch_indicators::MenuBarSwitchKey,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{MenuBarSwitchInput, MenuBarSwitchPress, MenuLookup, WindowMenuBarSwitch};

const FAILED_LOOKUP_LOOK: StatusLook = StatusLook {
    severity: Severity::Critical,
    activity: Activity::Off,
};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MenuLookupSection {
    Error,
}

pub struct MenuLookupFailure {
    pub state: ChildState,
    pub sections: BTreeMap<MenuLookupSection, SectionNode<MenuLookupFailure>>,
}

impl Default for MenuLookupFailure {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                MenuLookupSection::Error,
                SectionNode::<MenuLookupFailure>::listed("Error", |_node, input, config, clock| {
                    match input.lookup() {
                        MenuLookup::Failed(lookup_failure) => Section::shell(
                            "Error",
                            lookup_failure,
                            config,
                            clock,
                            |lookup_failure, _config, _clock| SectionBody {
                                caption: Caption::Uncaptioned,
                                content: SectionContent::Paragraph(lookup_failure.to_string()),
                            },
                        ),
                        MenuLookup::Working => Section::note("Error", "no lookup failed"),
                    }
                }),
            )]),
        }
    }
}

impl Display for MenuLookupFailure {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(MenuBarSwitchKey::LookupFailure.title())
    }
}

impl Index<MenuLookupSection> for MenuLookupFailure {
    type Output = SectionNode<MenuLookupFailure>;

    fn index(&self, section: MenuLookupSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for MenuLookupFailure {
    type ChildKey = MenuLookupSection;
    type Child = SectionNode<MenuLookupFailure>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = MenuBarSwitchInput<'parent>;
    type Message = MenuBarSwitchPress;

    fn child_keys(&self) -> impl Iterator<Item = MenuLookupSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<WindowMenuBarSwitch> for MenuLookupFailure {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: MenuBarSwitchInput<'_>, _clock: Clock) -> Presence {
        match input.lookup() {
            MenuLookup::Failed(_) => Presence::Listed,
            MenuLookup::Working => Presence::Unlisted,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Warning(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        _input: MenuBarSwitchInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, MenuBarSwitchPress> {
        status_glyph(
            self.node_glyph(),
            FAILED_LOOKUP_LOOK,
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        _input: MenuBarSwitchInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, MenuBarSwitchPress> {
        ControlledValue::Uncontrolled(
            panel_text(&config.theme.font, "failed")
                .style(FAILED_LOOKUP_LOOK.text_style())
                .into(),
        )
    }
}
