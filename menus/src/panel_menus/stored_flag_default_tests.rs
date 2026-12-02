use sottomano_surfaces::background_runtime::sqlite_singleton_flag::read_flag;
use sottomano_system_readings::sqlite_state_store::migrated_in_memory_store;

use crate::panel_menus::{
    app_launcher_menu::launcher_options::{CategoryAppOrder, OpenAppListing},
    settings_menu::compositor_styling_group::switch_heat_borders::SwitchHeatVisibility,
    window_menu_bar::menu_bar_switch::{WindowMenuBarLayout, WindowMenuBarUse},
};

#[test]
fn a_fresh_store_holds_the_default_of_every_menu_flag() {
    let mut connection = migrated_in_memory_store();
    assert_eq!(OpenAppListing::Listed, read_flag(&mut connection).unwrap());
    assert_eq!(
        CategoryAppOrder::Alphabetical,
        read_flag(&mut connection).unwrap()
    );
    assert_eq!(
        SwitchHeatVisibility::default(),
        read_flag(&mut connection).unwrap()
    );
    assert_eq!(
        WindowMenuBarLayout::default(),
        read_flag(&mut connection).unwrap()
    );
    assert_eq!(
        WindowMenuBarUse::default(),
        read_flag(&mut connection).unwrap()
    );
}
