use std::borrow::Cow;

use sottomano_surfaces::{
    background_runtime::{
        clock::Clock,
        sqlite_singleton_flag::{SingletonFlag, SingletonFlagState},
    },
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::{Section, SectionWidget},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::desktop_windows_apps::x11_window_menu_properties::X11MenuLookupError;
use sottomano_toml_config::{Config, severity::Severity};

use super::{WindowMenuBar, WindowMenuBarInteraction};
use crate::{
    group_indicators::{
        glyph_headline::GlyphHeadline,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{ErasedIndicator, ErasedNode, Held, Indicator, IndicatorGroup, PanelNode},
        toggle_control::{IconToggle, SwitchPosition, SwitchPresses, ToggleIndicator},
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WindowMenuBarUse {
    #[default]
    Enabled,
    Disabled,
}

impl WindowMenuBarUse {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            WindowMenuBarUse::Enabled => WindowMenuBarUse::Disabled,
            WindowMenuBarUse::Disabled => WindowMenuBarUse::Enabled,
        }
    }
}

impl SingletonFlagState for WindowMenuBarUse {
    const STORED_FLAG: SingletonFlag = SingletonFlag::WindowMenuBarUse;
    const STORED_AS_SET: Self = WindowMenuBarUse::Enabled;
    const STORED_AS_CLEARED: Self = WindowMenuBarUse::Disabled;
}

impl From<WindowMenuBarUse> for SwitchPosition {
    fn from(window_menu_bar_use: WindowMenuBarUse) -> Self {
        match window_menu_bar_use {
            WindowMenuBarUse::Enabled => SwitchPosition::On,
            WindowMenuBarUse::Disabled => SwitchPosition::Off,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WindowMenuBarLayout {
    BehindHandle,
    #[default]
    InlineTopMenus,
}

impl WindowMenuBarLayout {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            WindowMenuBarLayout::BehindHandle => WindowMenuBarLayout::InlineTopMenus,
            WindowMenuBarLayout::InlineTopMenus => WindowMenuBarLayout::BehindHandle,
        }
    }
}

impl SingletonFlagState for WindowMenuBarLayout {
    const STORED_FLAG: SingletonFlag = SingletonFlag::WindowMenuBarInline;
    const STORED_AS_SET: Self = WindowMenuBarLayout::InlineTopMenus;
    const STORED_AS_CLEARED: Self = WindowMenuBarLayout::BehindHandle;
}

impl From<WindowMenuBarLayout> for SwitchPosition {
    fn from(window_menu_bar_layout: WindowMenuBarLayout) -> Self {
        match window_menu_bar_layout {
            WindowMenuBarLayout::InlineTopMenus => SwitchPosition::On,
            WindowMenuBarLayout::BehindHandle => SwitchPosition::Off,
        }
    }
}

fn window_menu_bar_layout_toggle(window_menu_bar_layout: WindowMenuBarLayout) -> IconToggle {
    IconToggle::new(
        "One panel button per menu",
        Phosphor::Tabs(Weight::Regular),
        window_menu_bar_layout,
        SwitchPresses {
            turning_on: "show each top-level menu of the focused window in the panel",
            turning_off: "gather the top-level menus behind one panel handle",
        },
    )
}

fn window_menu_bar_use_toggle(window_menu_bar_use: WindowMenuBarUse) -> IconToggle {
    IconToggle::new(
        "App menus in panel",
        Phosphor::Browser(Weight::Regular),
        window_menu_bar_use,
        SwitchPresses {
            turning_on: "show the focused window's menus in a panel menu; Qt apps started \
                         afterwards hide their own menu bar",
            turning_off: "leave menus inside their windows",
        },
    )
}

struct MenuLookupFailureIndicator<'failure> {
    lookup_failure: &'failure X11MenuLookupError,
}

impl MenuLookupFailureIndicator<'_> {
    fn hover_card(&self) -> Vec<Section> {
        vec![Section::new(
            "Error",
            SectionWidget::paragraph(self.lookup_failure.to_string()),
        )]
    }
}

impl<'model> PanelNode<'model> for MenuLookupFailureIndicator<'model> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(Cow::from("Menu lookup"))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = Phosphor::Warning(Weight::Regular).into();
        NodeIcon::Glyph(glyph)
    }

    fn status(&self) -> StatusLook {
        StatusLook {
            severity: Severity::Critical,
            activity: Activity::Off,
        }
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.hover_card()
    }
}

impl<'model> Indicator<'model> for MenuLookupFailureIndicator<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled("failed".to_owned()),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        }
    }
}

#[derive(Clone, Copy)]
pub struct WindowMenuBarSwitch<'model> {
    pub window_menu_bar: &'model WindowMenuBar,
}

impl<'model> PanelNode<'model> for WindowMenuBarSwitch<'model> {
    type Message = PanelMenusMessage;
    type Interaction = WindowMenuBarInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::WindowMenuBarSwitch.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::CursorClick(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let window_menu_bar = self.window_menu_bar;
        [
            ErasedIndicator(ToggleIndicator {
                toggle: window_menu_bar_use_toggle(window_menu_bar.window_menu_bar_use),
                interaction: WindowMenuBarInteraction::ToggleUse,
                card: Vec::new(),
            })
            .into(),
            ErasedIndicator(ToggleIndicator {
                toggle: window_menu_bar_layout_toggle(window_menu_bar.window_menu_bar_layout),
                interaction: WindowMenuBarInteraction::ToggleLayout,
                card: Vec::new(),
            })
            .into(),
        ]
        .into_iter()
        .chain(window_menu_bar.lookup_failure().map(|lookup_failure| {
            ErasedIndicator(MenuLookupFailureIndicator { lookup_failure }).into()
        }))
        .collect()
    }
}

impl<'model> IndicatorGroup<'model> for WindowMenuBarSwitch<'model> {
    type Headline = ErasedIndicator<GlyphHeadline>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::WindowMenuBarSwitch)
    }

    fn headline(&self) -> ErasedIndicator<GlyphHeadline> {
        ErasedIndicator(GlyphHeadline {
            name: NodeName::fixed(IndicatorGroupFamily::WindowMenuBarSwitch.title()),
            status: match self.window_menu_bar.lookup_failure() {
                Some(_) => StatusLook {
                    activity: Activity::Off,
                    severity: Severity::Critical,
                },
                None => StatusLook::default(),
            },
        })
    }
}
