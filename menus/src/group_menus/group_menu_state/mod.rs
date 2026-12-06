use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
    time::{Duration, Instant},
};

use corredo::popovers::{NestedMenuAction, NestedMenuPresentation};
use iced::Task;
pub use sottomano_surfaces::menu_handles::{
    group_menu_topic::GroupMenuTopic,
    menu_pins::{GroupMenuPin, PanelPin, PanelPinDuration},
};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, sqlite_singleton_flag},
    hover_cards::{
        IndicatorKey, PanelPinOrigin, hover_card_body::hover_card_source_delivery::AlertWatch,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity},
    shell_theme::shell_layer_appearance::ShellLayer,
};
use sottomano_system_readings::sqlite_state_store::StoreError;
use sottomano_toml_config::Config;

use self::sqlite_alert_watches::WatchChange;
use crate::{
    group_indicators::{
        group_events::{GroupExpansions, IndicatorGroupExpansionMessage},
        indicator_controls::IndicatorPinning,
        panel_node::{DynIndicator, NodeKey},
    },
    group_menus::{
        group_menu_inspection::GroupMenuInspection, group_menu_presentation::EmptyGroupListing,
    },
    panel_menus::settings_menu::layer_appearance_controls::{
        AppearanceMessage, LayerAppearanceControls,
    },
};

mod family_topics;
mod node_opening;
pub(crate) mod sqlite_alert_watches;
pub(crate) mod sqlite_group_menu_presentation;
pub(crate) mod sqlite_panel_pins;

pub use family_topics::{family_topic, stored_family_topic};

use self::sqlite_panel_pins::{PinChange, StoredGroupInstance, StoredGroupMenuPin};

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
    PinSaved(Result<(), Arc<StoreError>>),
    WatchesLoaded(BTreeMap<StoredGroupMenuPin, AlertWatch>),
    SetWatch {
        entry: GroupMenuPin,
        watch: AlertWatch,
    },
    WatchSaved(Result<(), Arc<StoreError>>),
    Menu {
        menu: GroupMenuTopic,
        action: NestedMenuAction<NodeKey>,
    },
    InspectRow {
        menu: GroupMenuTopic,
        indicator: IndicatorKey,
    },
    Expansion {
        group: IndicatorGroupIdentity,
        expansion: IndicatorGroupExpansionMessage,
    },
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelItems {
    Present,
    Absent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HoveredNode {
    Nothing,
    Node(NodeKey),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ShownMenu {
    Closed,
    Open(GroupMenuTopic),
}

#[derive(Debug, Clone)]
struct RecentlyOpenMenu {
    menu: OpenGroupMenu,
    last_open_at: Instant,
}

pub struct NodeStates {
    pub layer: LayerAppearanceControls,
    pub expansions: GroupExpansions,
    pub presentation: NestedMenuPresentation,
    pub empty_group_listing: EmptyGroupListing,
    pinned: BTreeSet<StoredGroupMenuPin>,
    watches: BTreeMap<StoredGroupMenuPin, AlertWatch>,
    pub inspection: GroupMenuInspection,
    recently_open_menus: Vec<RecentlyOpenMenu>,
    shown_menu: ShownMenu,
    hovered: HoveredNode,
}

impl Default for NodeStates {
    fn default() -> Self {
        Self {
            layer: LayerAppearanceControls::new(ShellLayer::Menus),
            expansions: GroupExpansions::default(),
            presentation: NestedMenuPresentation::default(),
            empty_group_listing: EmptyGroupListing::default(),
            pinned: BTreeSet::new(),
            watches: BTreeMap::new(),
            inspection: GroupMenuInspection::default(),
            recently_open_menus: Vec::new(),
            shown_menu: ShownMenu::Closed,
            hovered: HoveredNode::Nothing,
        }
    }
}

impl NodeStates {
    pub fn load() -> Task<GroupMenuMessage> {
        Task::batch([
            LayerAppearanceControls::load(ShellLayer::Menus).map(GroupMenuMessage::Appearance),
            Task::perform(sqlite_panel_pins::load(), GroupMenuMessage::PinsLoaded),
            Task::perform(
                sqlite_alert_watches::load(),
                GroupMenuMessage::WatchesLoaded,
            ),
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
    pub fn panel_pin(&self, menu: GroupMenuTopic, entry: GroupMenuPin) -> PanelPinOrigin {
        if !self.pinned.contains(&stored_menu_pin(entry.clone())) {
            return PanelPinOrigin::Unpinned;
        }
        PanelPinOrigin::Pinned(Box::new(PanelPin {
            menu,
            entry,
            duration: PanelPinDuration::Permanent,
        }))
    }

    pub(crate) fn row_pin(
        &self,
        menu: GroupMenuTopic,
        indicator: IndicatorKey,
        pinning: IndicatorPinning,
    ) -> IndicatorPin {
        let entry = GroupMenuPin::Item(indicator);
        match pinning {
            IndicatorPinning::Unpinnable => IndicatorPin::Unpinnable,
            IndicatorPinning::ForcedByConfig { setting_path } => IndicatorPin::Pinned(PanelPin {
                menu,
                entry,
                duration: PanelPinDuration::ForcedByConfig { setting_path },
            }),
            IndicatorPinning::Pinnable => match self.panel_pin(menu, entry.clone()) {
                PanelPinOrigin::Pinned(pin) => IndicatorPin::Pinned(*pin),
                PanelPinOrigin::Unpinned => IndicatorPin::Unpinned(entry),
            },
        }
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
        self.shown_menu = match &open_menu {
            Some(menu) => ShownMenu::Open(menu.topic),
            None => ShownMenu::Closed,
        };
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

    pub fn track_hovered(&mut self, hovered: HoveredNode) {
        self.hovered = hovered;
    }

    pub fn close_cascade_of(&mut self, menu: GroupMenuTopic) {
        self.inspection.close_topic(menu);
    }

    pub fn collapse_groups(&mut self) {
        self.expansions.collapse_all();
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
            GroupMenuMessage::WatchesLoaded(watches) => {
                self.watches = watches;
                Task::none()
            }
            GroupMenuMessage::SetWatch { entry, watch } => self.set_watch(entry, watch),
            GroupMenuMessage::WatchSaved(store_outcome) => {
                if let Err(store_error) = store_outcome {
                    tracing::warn!(error = %store_error, "alert watch change was not saved");
                }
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
            GroupMenuMessage::Expansion { group, expansion } => {
                self.expansions.update(group, expansion);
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

impl NodeStates {
    #[must_use]
    pub fn watch_of<'model>(
        &self,
        indicator_key: &IndicatorKey,
        indicator: &(dyn DynIndicator<'model> + 'model),
        config: &Config,
    ) -> AlertWatch {
        let row = stored_menu_pin(GroupMenuPin::Item(indicator_key.clone()));
        let group = stored_menu_pin(GroupMenuPin::Group(indicator_key.group.clone()));
        if let Some(overridden) = self.watches.get(&row).or_else(|| self.watches.get(&group)) {
            return *overridden;
        }
        match indicator.pinning(config) {
            IndicatorPinning::ForcedByConfig { .. } => AlertWatch::Watched,
            IndicatorPinning::Pinnable | IndicatorPinning::Unpinnable
                if self.pinned.contains(&row) || self.pinned.contains(&group) =>
            {
                AlertWatch::Watched
            }
            IndicatorPinning::Pinnable | IndicatorPinning::Unpinnable => indicator.default_watch(),
        }
    }

    fn set_watch(&mut self, entry: GroupMenuPin, watch: AlertWatch) -> Task<GroupMenuMessage> {
        let cleared_rows: Vec<StoredGroupMenuPin> = match &entry {
            GroupMenuPin::Group(group) => {
                let group_target = stored_menu_pin(GroupMenuPin::Group(group.clone()));
                self.watches
                    .keys()
                    .filter(|target| target.belongs_to(&group_target))
                    .cloned()
                    .collect()
            }
            GroupMenuPin::Item(_) => Vec::new(),
        };
        cleared_rows.iter().for_each(|target| {
            self.watches.remove(target);
        });
        let target = stored_menu_pin(entry);
        self.watches.insert(target.clone(), watch);
        Task::batch(
            cleared_rows
                .into_iter()
                .map(|cleared| saved_watch(cleared, WatchChange::Cleared))
                .chain([saved_watch(target, WatchChange::Set(watch))]),
        )
    }
}

fn saved_watch(target: StoredGroupMenuPin, change: WatchChange) -> Task<GroupMenuMessage> {
    Task::perform(
        sqlite_alert_watches::save(target, change),
        |store_outcome| GroupMenuMessage::WatchSaved(store_outcome.map_err(Arc::new)),
    )
}
