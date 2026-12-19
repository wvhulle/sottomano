use std::{collections::HashMap, time::Instant};

use futures::{Stream, StreamExt, future, stream};
use serde::{Deserialize, Serialize};
use sottomano_ctl::system_ids::ProcessId;
use system_tray::menu::MenuItem;
use zbus::{
    OwnedObjectPath, OwnedVariant, Type, Variant,
    fdo::{DBusProxy, IntrospectableProxy},
    names::{BusName, OwnedBusName, OwnedUniqueName},
    proxy,
    proxy::CacheProperties,
};

use crate::{
    desktop_windows_apps::application_menu_nodes::{DbusMenuItemId, MenuNode, visible_menu_node},
    source_loops::ChangeTriggerStreams,
    system_protocol_clients::dbus_desktop_buses::OwnerProcess,
};

const DBUSMENU_INTERFACE: &str = "com.canonical.dbusmenu";
const QT_MENU_BAR_ROOT: &str = "/MenuBar";
const WHOLE_TREE_DEPTH: i32 = -1;
const BUS_OWNER_QUERIES_IN_FLIGHT: usize = 16;

struct NumberedMenuBar {
    bar_number: u32,
    object_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DbusMenuLocation {
    pub bus_name: OwnedBusName,
    pub menu_path: OwnedObjectPath,
}

#[derive(Debug, Deserialize, Serialize, Type)]
pub struct MenuLayoutReply {
    revision: u32,
    root: MenuLayoutRoot,
}

#[derive(Debug, Deserialize, Serialize, Type)]
struct MenuLayoutRoot {
    id: i32,
    properties: HashMap<String, OwnedVariant>,
    children: Vec<OwnedVariant>,
}

#[proxy(interface = "com.canonical.dbusmenu", assume_defaults = false)]
pub trait DbusMenu {
    fn get_layout(
        &self,
        parent_id: DbusMenuItemId,
        recursion_depth: i32,
        property_names: &[&str],
    ) -> zbus::Result<MenuLayoutReply>;

    fn event(
        &self,
        id: DbusMenuItemId,
        event_id: &str,
        data: &Variant<'_>,
        timestamp: u32,
    ) -> zbus::Result<()>;

    fn about_to_show(&self, id: DbusMenuItemId) -> zbus::Result<bool>;

    #[zbus(signal)]
    fn layout_updated(&self, revision: u32, parent: i32) -> zbus::Result<()>;

    #[zbus(signal)]
    fn items_properties_updated(
        &self,
        updated_props: Vec<OwnedVariant>,
        removed_props: Vec<OwnedVariant>,
    ) -> zbus::Result<()>;
}

pub async fn dbusmenu_proxy<'proxy>(
    connection: &zbus::Connection,
    location: &DbusMenuLocation,
) -> zbus::Result<DbusMenuProxy<'proxy>> {
    DbusMenuProxy::builder(connection)
        .destination(location.bus_name.clone())
        .path(location.menu_path.clone())
        .cache_properties(CacheProperties::No)
        .build()
        .await
}

async fn menu_bar_top_menus(menu_proxy: &DbusMenuProxy<'_>) -> zbus::Result<Vec<MenuNode>> {
    let reread_started = Instant::now();
    let layout = menu_proxy
        .get_layout(DbusMenuItemId::ROOT, WHOLE_TREE_DEPTH, &[])
        .await?;
    tracing::debug!(
        layout_ms = Instant::now()
            .checked_duration_since(reread_started)
            .expect("the monotonic clock never runs backwards")
            .as_millis(),
        top_menu_count = layout.root.children.len(),
        "window menu bar: layout reread"
    );
    Ok(layout
        .root
        .children
        .iter()
        .filter_map(|child_value| {
            MenuItem::try_from(child_value)
                .inspect_err(|item_failure| {
                    tracing::warn!("global menu: dbusmenu invalid top menu item: {item_failure}");
                })
                .ok()
        })
        .filter_map(|menu_item| visible_menu_node(&menu_item))
        .collect())
}

pub async fn menu_bar_layout_updates(
    connection: zbus::Connection,
    location: DbusMenuLocation,
) -> zbus::Result<impl Stream<Item = zbus::Result<Vec<MenuNode>>> + Send> {
    let menu_proxy = dbusmenu_proxy(&connection, &location).await?;
    let layout_changes = menu_proxy
        .receive_layout_updated()
        .await?
        .map(|_| Ok::<(), zbus::Error>(()));
    let property_changes = menu_proxy
        .receive_items_properties_updated()
        .await?
        .map(|_| Ok::<(), zbus::Error>(()));
    Ok(
        stream::select(layout_changes, property_changes).triggered_rereads(move || {
            let menu_proxy = menu_proxy.clone();
            async move { menu_bar_top_menus(&menu_proxy).await }
        }),
    )
}

pub async fn exported_menu_bars_of_process(
    connection: &zbus::Connection,
    process_id: ProcessId,
) -> zbus::Result<Vec<DbusMenuLocation>> {
    let dbus = DBusProxy::new(connection).await?;
    let unique_names: Vec<OwnedUniqueName> = dbus
        .list_names()
        .await?
        .into_iter()
        .filter_map(|bus_name| match bus_name.into_inner() {
            BusName::Unique(unique_name) => Some(OwnedUniqueName::from(unique_name)),
            BusName::WellKnown(_) => None,
        })
        .collect();
    let process_names: Vec<OwnedUniqueName> = stream::iter(unique_names)
        .map(|unique_name| {
            let dbus = &dbus;
            async move {
                let owner =
                    OwnerProcess::query_bus_owner(dbus, BusName::Unique(unique_name.as_ref()))
                        .await;
                (owner == OwnerProcess::Identified(process_id)).then_some(unique_name)
            }
        })
        .buffer_unordered(BUS_OWNER_QUERIES_IN_FLIGHT)
        .filter_map(future::ready)
        .collect()
        .await;
    let mut exported_locations = Vec::new();
    for unique_name in process_names {
        exported_locations.extend(qt_menu_bars_on(connection, unique_name).await);
    }
    Ok(exported_locations)
}

async fn qt_menu_bars_on(
    connection: &zbus::Connection,
    bus_name: OwnedUniqueName,
) -> Vec<DbusMenuLocation> {
    let menu_bar_root = match introspected_node(
        connection,
        &BusName::Unique(bus_name.as_ref()),
        QT_MENU_BAR_ROOT,
    )
    .await
    {
        Ok(menu_bar_root) => menu_bar_root,
        Err(introspect_failure) => {
            tracing::debug!("global menu: no qt menu bars on {bus_name}: {introspect_failure}");
            return Vec::new();
        }
    };
    let mut numbered_menu_bars: Vec<NumberedMenuBar> = menu_bar_root
        .nodes()
        .iter()
        .filter_map(|child_node| child_node.name())
        .filter_map(|child_name| {
            child_name
                .parse::<u32>()
                .inspect_err(|number_failure| {
                    tracing::debug!(
                        "global menu: unnumbered qt menu bar {child_name} on {bus_name}: \
                         {number_failure}"
                    );
                })
                .ok()
                .map(|bar_number| NumberedMenuBar {
                    bar_number,
                    object_path: format!("{QT_MENU_BAR_ROOT}/{child_name}"),
                })
        })
        .collect();
    numbered_menu_bars.sort_unstable_by_key(|numbered_menu_bar| numbered_menu_bar.bar_number);
    let mut exported_locations = Vec::new();
    for NumberedMenuBar { object_path, .. } in numbered_menu_bars {
        let child_node = match introspected_node(
            connection,
            &BusName::Unique(bus_name.as_ref()),
            &object_path,
        )
        .await
        {
            Ok(child_node) => child_node,
            Err(introspect_failure) => {
                tracing::debug!(
                    "global menu: qt menu bar {object_path} on {bus_name}: {introspect_failure}"
                );
                continue;
            }
        };
        let exports_dbusmenu = child_node
            .interfaces()
            .iter()
            .any(|interface| interface.name() == DBUSMENU_INTERFACE);
        let menu_path = OwnedObjectPath::try_from(object_path)
            .expect("qt menu bar path is built from a valid root and a numeric child");
        if exports_dbusmenu {
            exported_locations.push(DbusMenuLocation {
                bus_name: OwnedBusName::from(BusName::Unique(bus_name.as_ref())),
                menu_path,
            });
        }
    }
    exported_locations
}

pub(crate) async fn introspected_node(
    connection: &zbus::Connection,
    bus_name: &BusName<'_>,
    object_path: &str,
) -> zbus::Result<zbus_xml::Node<'static>> {
    let introspection = IntrospectableProxy::builder(connection)
        .destination(bus_name.to_owned())
        .path(object_path.to_owned())
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    let introspection_xml = introspection.introspect().await?;
    zbus_xml::Node::from_reader(introspection_xml.as_bytes())
        .map_err(|parse_error| zbus::Error::Failure(format!("introspection: {parse_error}")))
}
