use corredo::popovers::{
    NestedMenuLayout, NestedMenuOpenTrigger, NestedMenuPresentation, OpenGroupLimit,
    SubmenuConnector,
};
use sottomano_surfaces::{
    menu_handles::{
        menu_group_keys::HardwareGroupKey,
        menu_paths::{BottomMenuPath, MenuPath, TopMenuPath},
        zone_menu_keys::{BottomStartMenuKey, TopStartMenuKey},
    },
    node_paths::group_paths::{GroupPath, TopGroupPath, TopStartGroupPath},
};

use crate::{
    fixtures::{compute, group_menu_members, shell_settings, unchanging},
    scenes::{GroupShown, Scene},
};

pub static GROUP_MENU_ACCORDION_SEVERAL: Scene = Scene {
    name: "group_menu_accordion_several",
    group: group_menu_members::hardware_group_menu,
    live: group_menu_members::hardware_menu_live,
    shown: GroupShown::InMenuPresented {
        menu: MenuPath::Top(TopMenuPath::Start(TopStartMenuKey::Hardware)),
        presentation: NestedMenuPresentation {
            layout: NestedMenuLayout::Accordion,
            open_trigger: NestedMenuOpenTrigger::Press,
            accordion_open_limit: OpenGroupLimit::Several,
            submenu_connector: SubmenuConnector::Hidden,
        },
    },
};

pub static GROUP_MENU_SETTINGS: Scene = Scene {
    name: "group_menu_settings",
    group: shell_settings::surface_settings,
    live: |_| unchanging(),
    shown: GroupShown::InMenu(MenuPath::Bottom(BottomMenuPath::Start(
        BottomStartMenuKey::Settings,
    ))),
};

pub static COMPUTE_CPU_PINNED: Scene = Scene {
    name: "compute_cpu_pinned",
    group: compute::group,
    live: compute::live,
    shown: GroupShown::PinnedFrom {
        menu: MenuPath::Top(TopMenuPath::Start(TopStartMenuKey::Hardware)),
        group: GroupPath::Top(TopGroupPath::Start(TopStartGroupPath::Hardware(
            HardwareGroupKey::Compute,
        ))),
    },
};
