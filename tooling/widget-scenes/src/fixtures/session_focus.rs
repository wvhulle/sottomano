use std::time::Duration;

use sottomano_compositor_model::compositor_ids::WindowId;
use sottomano_panel_menus::{
    panel_bars::top_bar::TopBarMessage, panel_menus::menu_routing::PanelMenusMessage,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_key::IndicatorGroupFamily,
    menu_handles::{menu_paths::MenuPath, zone_menu_keys::TopCenterMenuKey},
};
use sottomano_system_readings::login_session_presence::{
    focus_time_ledger::{FocusProject, FocusSignal, Focused, ScreenEdge},
    logind_manager::SleepEdge,
    wayland_idle_notify::IdleEdge,
};
use sottomano_toml_config::{Config, screen_edges::Position};
use sottomano_top_center_zone::{
    TopCenterMessage,
    agenda_menu::{
        menu_routing::AgendaMenuMessage,
        session_focus_group::{SessionFocusMessage, TrackerMessage},
    },
};

use crate::showcased_group::{MenuSeed, ShowcasedGroup, ShowcasedMenus};

fn focused(window: u64, app_id: &str) -> FocusSignal {
    FocusSignal::WindowFocused(Focused {
        window: WindowId::from(window),
        app_id: app_id.to_owned(),
        project: FocusProject::OutsideRepository,
    })
}

fn visiting(window: u64, host: &str) -> FocusSignal {
    FocusSignal::WindowFocused(Focused {
        window: WindowId::from(window),
        app_id: "firefox".to_owned(),
        project: FocusProject::Site(host.to_owned()),
    })
}

fn minutes_before(clock: Clock, minutes: u64) -> Clock {
    let earlier = Duration::from_mins(minutes);
    Clock {
        instant: clock
            .instant
            .checked_sub(earlier)
            .expect("the showcase clock runs long after boot"),
        wall: clock
            .wall
            .checked_sub(earlier)
            .expect("the showcase clock runs long after the epoch"),
    }
}

pub fn group(config: &Config, clock: Clock) -> ShowcasedGroup {
    let mut menus = ShowcasedMenus::seeded(
        MenuSeed {
            topic: MenuPath::from(TopCenterMenuKey::Agenda),
            position: Position::Top,
            families: vec![IndicatorGroupFamily::SessionFocus],
            messages: Vec::new(),
        },
        config,
        minutes_before(clock, 230),
    );
    [
        (focused(1, "kitty"), 230),
        (FocusSignal::ScreenPower(ScreenEdge::Off), 200),
        (FocusSignal::ScreenPower(ScreenEdge::On), 186),
        (focused(1, "kitty"), 186),
        (FocusSignal::Sleep(SleepEdge::Suspending), 150),
        (FocusSignal::Sleep(SleepEdge::Resumed), 105),
        (visiting(2, "docs.example.org"), 105),
        (FocusSignal::Idle(IdleEdge::Idled), 50),
        (FocusSignal::Idle(IdleEdge::Resumed), 38),
        (focused(1, "kitty"), 38),
    ]
    .into_iter()
    .for_each(|(signal, minutes_ago)| {
        let _fixture_task = menus.update(
            PanelMenusMessage::Top(TopBarMessage::Center(TopCenterMessage::Agenda(
                AgendaMenuMessage::SessionFocus(SessionFocusMessage::Tracker(
                    TrackerMessage::Signal(signal),
                )),
            ))),
            config,
            minutes_before(clock, minutes_ago),
        );
    });
    ShowcasedGroup::Menus(Box::new(menus))
}
