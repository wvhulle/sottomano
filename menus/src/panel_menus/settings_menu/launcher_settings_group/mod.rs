use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::status_look::StatusLook,
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        glyph_headline::GlyphHeadline,
        indicator_drawing::NodeIcon,
        panel_node::{ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode},
        toggle_control::{IconToggle, SwitchPresses, ToggleIndicator},
    },
    panel_menus::{
        app_launcher_menu::{
            AppLauncherMenu, AppLauncherMessage,
            launcher_options::{CategoryAppOrder, OpenAppListing},
        },
        menu_routing::PanelMenusMessage,
    },
};

fn hide_open_apps_toggle(open_app_listing: OpenAppListing) -> IconToggle {
    IconToggle::new(
        "Hide apps already open",
        Phosphor::EyeSlash(Weight::Regular),
        open_app_listing,
        SwitchPresses {
            turning_on: "leave out frequent apps with a window on this workspace",
            turning_off: "list frequent apps even with a window on this workspace",
        },
    )
}

fn sort_by_usage_toggle(category_app_order: CategoryAppOrder) -> IconToggle {
    IconToggle::new(
        "Sort categories by usage",
        Phosphor::SortAscending(Weight::Regular),
        category_app_order,
        SwitchPresses {
            turning_on: "list the most launched apps first in each category",
            turning_off: "list the apps in each category alphabetically",
        },
    )
}

#[derive(Clone, Copy)]
pub struct LauncherSettingsPanel<'model> {
    pub app_launcher_menu: &'model AppLauncherMenu,
}

impl<'model> PanelNode<'model> for LauncherSettingsPanel<'model> {
    type Message = PanelMenusMessage;
    type Interaction = AppLauncherMessage;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::LauncherSettings.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::SquaresFour(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        vec![
            ErasedIndicator(ToggleIndicator {
                toggle: hide_open_apps_toggle(self.app_launcher_menu.open_app_listing),
                interaction: AppLauncherMessage::ToggleHideOpenApps,
                card: Vec::new(),
            })
            .into(),
            ErasedIndicator(ToggleIndicator {
                toggle: sort_by_usage_toggle(self.app_launcher_menu.category_app_order),
                interaction: AppLauncherMessage::ToggleSortByUsage,
                card: Vec::new(),
            })
            .into(),
        ]
    }
}

impl<'model> IndicatorGroup<'model> for LauncherSettingsPanel<'model> {
    type Headline = ErasedIndicator<GlyphHeadline>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::LauncherSettings)
    }

    fn headline(&self) -> ErasedIndicator<GlyphHeadline> {
        ErasedIndicator(GlyphHeadline {
            name: NodeName::fixed(IndicatorGroupFamily::LauncherSettings.title()),
            status: StatusLook::default(),
        })
    }
}
