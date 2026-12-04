use std::{
    collections::BTreeSet,
    sync::Arc,
    time::{Duration, Instant},
};

use corredo::popovers::{NestedMenuAction, NestedMenuPresentation};
use iced::Task;
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, sqlite_singleton_flag},
    hover_cards::{IndicatorKey, PanelPinOrigin},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity},
    shell_theme::shell_layer_appearance::ShellLayer,
};
use sottomano_system_readings::sqlite_state_store::StoreError;
use sottomano_toml_config::severity::Severity;

use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorPinning},
        indicator_group_content::{
            ExpansionChange, IndicatorGroupExpansion, IndicatorGroupExpansionMessage,
        },
    },
    group_menus::{
        group_menu_inspection::GroupMenuInspection,
        group_menu_presentation::EmptyGroupListing,
        group_source_demand::{GroupSourceDemand, GroupSurface},
        sqlite_group_menu_presentation, sqlite_panel_pins,
        sqlite_panel_pins::{PinChange, StoredGroupInstance, StoredGroupMenuPin},
    },
    panel_menus::settings_menu::layer_appearance_controls::{
        AppearanceMessage, LayerAppearanceControls,
    },
};

#[cfg(test)]
mod group_menu_state_tests;

pub use sottomano_surfaces::menu_handles::{
    group_menu_topic::GroupMenuTopic,
    menu_pins::{GroupMenuPin, PanelPin, PanelPinDuration},
};

const MENU_SOURCE_LINGER: Duration = Duration::from_secs(30);

fn stored_menu_pin(pin: GroupMenuPin) -> StoredGroupMenuPin {
    match pin {
        GroupMenuPin::Group(group) => StoredGroupMenuPin::Group {
            group_family: <&'static str>::from(group.family).to_owned(),
            group_instance: StoredGroupInstance::from(&group.instance),
        },
        GroupMenuPin::Item(IndicatorKey { group, name }) => StoredGroupMenuPin::Item {
            group_family: <&'static str>::from(group.family).to_owned(),
            group_instance: StoredGroupInstance::from(&group.instance),
            indicator_name: name.into_owned(),
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertPromotion {
    Promoted,
    Unpromoted,
}

pub(crate) enum IndicatorPin {
    Unpinnable,
    Unpinned(GroupMenuPin),
    Pinned(PanelPin),
}

#[derive(Debug, Clone)]
pub enum GroupMenuMessage {
    PinsLoaded(BTreeSet<StoredGroupMenuPin>),
    TogglePin {
        entry: GroupMenuPin,
    },
    DismissAlertPin {
        entry: GroupMenuPin,
    },
    PinSaved(Result<(), Arc<StoreError>>),
    Menu {
        menu: GroupMenuTopic,
        action: NestedMenuAction<IndicatorGroupIdentity>,
    },
    InspectRow {
        menu: GroupMenuTopic,
        indicator: IndicatorKey,
    },
    SettingsExpansion(IndicatorGroupExpansionMessage),
    Appearance(AppearanceMessage),
    PresentationLoaded(NestedMenuPresentation),
    SwitchPresentation(NestedMenuPresentation),
    EmptyGroupListingLoaded(EmptyGroupListing),
    ToggleEmptyGroupListing,
    Closed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuTopicPresence {
    RecentlyOpen,
    Closed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenGroupMenu {
    pub topic: GroupMenuTopic,
    pub families: Vec<IndicatorGroupFamily>,
}

#[derive(Debug, Clone)]
struct RecentlyOpenMenu {
    menu: OpenGroupMenu,
    last_open_at: Instant,
}

pub struct GroupMenuState {
    pub layer: LayerAppearanceControls,
    pub(crate) settings_expansion: IndicatorGroupExpansion,
    pub presentation: NestedMenuPresentation,
    pub empty_group_listing: EmptyGroupListing,
    pinned: BTreeSet<StoredGroupMenuPin>,
    pub inspection: GroupMenuInspection,
    recently_open_menus: Vec<RecentlyOpenMenu>,
    panel_raises: BTreeSet<StoredGroupMenuPin>,
    dismissed_alert_pins: BTreeSet<StoredGroupMenuPin>,
}

impl Default for GroupMenuState {
    fn default() -> Self {
        Self {
            layer: LayerAppearanceControls::new(ShellLayer::Menus),
            settings_expansion: IndicatorGroupExpansion::default(),
            presentation: NestedMenuPresentation::default(),
            empty_group_listing: EmptyGroupListing::default(),
            pinned: BTreeSet::new(),
            inspection: GroupMenuInspection::default(),
            recently_open_menus: Vec::new(),
            panel_raises: BTreeSet::new(),
            dismissed_alert_pins: BTreeSet::new(),
        }
    }
}

impl GroupMenuState {
    pub fn load() -> Task<GroupMenuMessage> {
        Task::batch([
            LayerAppearanceControls::load(ShellLayer::Menus).map(GroupMenuMessage::Appearance),
            Task::perform(sqlite_panel_pins::load(), GroupMenuMessage::PinsLoaded),
            Task::perform(
                sqlite_group_menu_presentation::load(),
                GroupMenuMessage::PresentationLoaded,
            ),
            Task::perform(
                sqlite_singleton_flag::load(EmptyGroupListing::default()),
                GroupMenuMessage::EmptyGroupListingLoaded,
            ),
        ])
    }

    #[must_use]
    pub fn panel_pin(
        &self,
        menu: GroupMenuTopic,
        entry: GroupMenuPin,
        alert_promotion: AlertPromotion,
    ) -> PanelPinOrigin {
        let stored_pin = stored_menu_pin(entry.clone());
        let duration = if self.pinned.contains(&stored_pin) {
            PanelPinDuration::Permanent
        } else if alert_promotion == AlertPromotion::Promoted
            && !self.dismissed_alert_pins.contains(&stored_pin)
        {
            PanelPinDuration::UntilAlertEnds
        } else {
            return PanelPinOrigin::Unpinned;
        };
        PanelPinOrigin::Pinned(Box::new(PanelPin {
            menu,
            entry,
            duration,
        }))
    }

    pub(crate) fn indicator_pin(
        &self,
        menu: GroupMenuTopic,
        group: &IndicatorGroupIdentity,
        indicator: &GroupIndicator<'_>,
        promotion_severity: Severity,
    ) -> IndicatorPin {
        let Some(entry) = indicator.menu_pin(group) else {
            return IndicatorPin::Unpinnable;
        };
        if let IndicatorPinning::ForcedByConfig { setting_path } = indicator.pinning {
            return IndicatorPin::Pinned(PanelPin {
                menu,
                entry,
                duration: PanelPinDuration::ForcedByConfig { setting_path },
            });
        }
        match self.panel_pin(
            menu,
            entry.clone(),
            indicator.alert_promotion(promotion_severity),
        ) {
            PanelPinOrigin::Pinned(pin) => IndicatorPin::Pinned(*pin),
            PanelPinOrigin::Unpinned => IndicatorPin::Unpinned(entry),
        }
    }

    pub fn track_source_demand(
        &mut self,
        open_menu: Option<OpenGroupMenu>,
        panel_raises: Vec<GroupMenuPin>,
        now: Instant,
    ) {
        self.panel_raises = panel_raises.into_iter().map(stored_menu_pin).collect();
        self.dismissed_alert_pins
            .retain(|dismissed_pin| self.panel_raises.contains(dismissed_pin));
        self.track_open_menu(open_menu, now);
    }

    pub fn track_open_menu(&mut self, open_menu: Option<OpenGroupMenu>, now: Instant) {
        let open_topic = open_menu.as_ref().map(|menu| menu.topic);
        self.recently_open_menus.retain(|recent| {
            Some(recent.menu.topic) != open_topic
                && now
                    .checked_duration_since(recent.last_open_at)
                    .expect("a menu was last open at an earlier shell clock reading")
                    < MENU_SOURCE_LINGER
        });
        if let Some(menu) = open_menu {
            self.recently_open_menus.push(RecentlyOpenMenu {
                menu,
                last_open_at: now,
            });
        }
    }

    #[must_use]
    pub fn topic_presence(&self, topic: GroupMenuTopic) -> MenuTopicPresence {
        if self
            .recently_open_menus
            .iter()
            .any(|recent| recent.menu.topic == topic)
        {
            MenuTopicPresence::RecentlyOpen
        } else {
            MenuTopicPresence::Closed
        }
    }

    #[must_use]
    pub fn source_demand(&self, family: IndicatorGroupFamily) -> GroupSourceDemand {
        let stored_family = <&'static str>::from(family);
        let menu_open = self
            .recently_open_menus
            .iter()
            .any(|recent| recent.menu.families.contains(&family));
        let mut panel_pins = self.pinned.iter().chain(&self.panel_raises);
        let group_on_panel = panel_pins.clone().any(|pin| match pin {
            StoredGroupMenuPin::Group { group_family, .. } => group_family == stored_family,
            StoredGroupMenuPin::Item { .. } => false,
        });
        let indicator_on_panel = panel_pins.any(|pin| match pin {
            StoredGroupMenuPin::Item { group_family, .. } => group_family == stored_family,
            StoredGroupMenuPin::Group { .. } => false,
        });
        let surface = if menu_open || indicator_on_panel {
            GroupSurface::AllRows
        } else if group_on_panel {
            GroupSurface::SummaryOnly
        } else {
            GroupSurface::Hidden
        };
        GroupSourceDemand::showing(surface)
    }

    pub fn collapse_settings(&mut self) {
        if self.settings_expansion.collapse() == ExpansionChange::JustCollapsed {
            self.layer.close();
        }
    }

    fn adopt_presentation(&mut self, presentation: NestedMenuPresentation) {
        self.presentation = presentation;
        self.inspection.adopt(presentation);
    }

    pub fn update(&mut self, message: GroupMenuMessage) -> Task<GroupMenuMessage> {
        match message {
            GroupMenuMessage::PinsLoaded(pinned) => {
                self.pinned = pinned;
                Task::none()
            }
            GroupMenuMessage::TogglePin { entry } => {
                let pin = stored_menu_pin(entry);
                let pin_change = if self.pinned.remove(&pin) {
                    PinChange::Unpin
                } else {
                    self.pinned.insert(pin.clone());
                    PinChange::Pin
                };
                Task::perform(sqlite_panel_pins::save(pin, pin_change), |store_outcome| {
                    GroupMenuMessage::PinSaved(store_outcome.map_err(Arc::new))
                })
            }
            GroupMenuMessage::DismissAlertPin { entry } => {
                self.dismissed_alert_pins.insert(stored_menu_pin(entry));
                Task::none()
            }
            GroupMenuMessage::PinSaved(store_outcome) => {
                if let Err(store_error) = store_outcome {
                    tracing::warn!("group menu pins: the pin change was not saved: {store_error}");
                }
                Task::none()
            }
            GroupMenuMessage::Menu { menu, action } => {
                self.inspection.perform(menu, action);
                Task::none()
            }
            GroupMenuMessage::SettingsExpansion(expansion) => {
                if self.settings_expansion.update(expansion) == ExpansionChange::JustCollapsed {
                    self.layer.close();
                }
                Task::none()
            }
            GroupMenuMessage::Appearance(appearance) => self
                .layer
                .update(appearance)
                .map(GroupMenuMessage::Appearance),
            GroupMenuMessage::PresentationLoaded(presentation) => {
                self.adopt_presentation(presentation);
                Task::none()
            }
            GroupMenuMessage::SwitchPresentation(presentation) => {
                self.adopt_presentation(presentation);
                logged_failure_task(
                    "group menu presentation: save".to_owned(),
                    sqlite_group_menu_presentation::save(presentation),
                )
            }
            GroupMenuMessage::EmptyGroupListingLoaded(empty_group_listing) => {
                self.empty_group_listing = empty_group_listing;
                Task::none()
            }
            GroupMenuMessage::ToggleEmptyGroupListing => {
                self.empty_group_listing = self.empty_group_listing.toggled();
                logged_failure_task(
                    "group menu empty groups: save".to_owned(),
                    sqlite_singleton_flag::save(self.empty_group_listing),
                )
            }
            GroupMenuMessage::InspectRow { menu, indicator } => {
                self.inspection.inspect_row(menu, indicator);
                Task::none()
            }
            GroupMenuMessage::Closed => {
                self.inspection.close();
                Task::none()
            }
        }
    }
}
