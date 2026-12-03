use sottomano_surfaces::{
    background_runtime::sqlite_singleton_flag::{SingletonFlag, SingletonFlagState},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::{Section, SectionWidget},
    indicator_group_identity::IndicatorGroupFamily,
    shell_theme::indicator_state::{Activity, IndicatorState},
};
use sottomano_system_readings::desktop_windows_apps::x11_window_menu_properties::X11MenuLookupError;
use sottomano_toml_config::severity::Severity;

use super::{WindowMenuBar, WindowMenuBarInteraction};
use crate::group_indicators::{
    group_indicator::GroupIndicator,
    indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
    indicator_group_content::{IndicatorGroupContent, IndicatorListing},
    toggle_control::{IconToggle, SwitchPosition, SwitchPresses},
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

impl<'failure> MenuLookupFailureIndicator<'failure> {
    fn indicator(self) -> GroupIndicator<'failure> {
        GroupIndicator::glyph_only(
            "Menu lookup",
            Phosphor::Warning(Weight::Regular).into(),
            IndicatorState {
                activity: Activity::Off,
                severity: Severity::Critical,
            },
        )
        .with_readout(IndicatorReadout {
            label: ReadoutLabel::Labeled("failed".to_owned()),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        })
        .with_hover_card(Box::new(move |_| self.hover_card()))
    }

    fn hover_card(&self) -> Vec<Section> {
        vec![Section::new(
            "Error",
            SectionWidget::paragraph(self.lookup_failure.to_string()),
        )]
    }
}

impl WindowMenuBar {
    pub fn switch_content(&self) -> IndicatorGroupContent<'_> {
        let mut rows = vec![
            GroupIndicator::toggle(
                window_menu_bar_use_toggle(self.window_menu_bar_use),
                WindowMenuBarInteraction::ToggleUse,
            ),
            GroupIndicator::toggle(
                window_menu_bar_layout_toggle(self.window_menu_bar_layout),
                WindowMenuBarInteraction::ToggleLayout,
            ),
        ];
        if let Some(lookup_failure) = self.lookup_failure() {
            rows.push(MenuLookupFailureIndicator { lookup_failure }.indicator());
        }
        IndicatorGroupContent::expandable(
            IndicatorGroupFamily::WindowMenuBarSwitch,
            GroupIndicator::glyph_only(
                IndicatorGroupFamily::WindowMenuBarSwitch.title(),
                Phosphor::CursorClick(Weight::Regular).into(),
                match self.lookup_failure() {
                    Some(_) => IndicatorState {
                        activity: Activity::Off,
                        severity: Severity::Critical,
                    },
                    None => IndicatorState {
                        activity: Activity::On,
                        severity: Severity::Normal,
                    },
                },
            ),
            &self.switch_expansion,
            WindowMenuBarInteraction::SwitchExpansion,
            IndicatorListing::Listed(rows),
        )
    }
}
