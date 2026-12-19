use std::{
    collections::HashMap,
    fmt, io,
    os::fd::{AsRawFd, RawFd},
};

use futures::{Stream, TryFutureExt, future::ready, stream};
use serde::{Deserialize, Serialize};
use tokio::io::unix::AsyncFd;
use x11rb::{
    connection::Connection as _,
    errors::{ConnectError, ConnectionError, ReplyError, ReplyOrIdError},
    protocol::{
        Event,
        xproto::{AtomEnum, ChangeWindowAttributesAux, ConnectionExt, EventMask},
    },
    rust_connection::RustConnection,
};
use zbus::{OwnedObjectPath, names::OwnedBusName, zvariant::Type};

use crate::{
    blocking_background_work::{Panicked, blocking_poll},
    desktop_windows_apps::{
        dbusmenu_menu_bar_layout::DbusMenuLocation,
        gtk_menus_menu_bar::{
            ApplicationActionPath, GtkActionGroups, GtkMenuBarSource, WindowActionPath,
        },
    },
    source_loops::ChangeTriggerStreams,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(transparent)]
pub struct X11WindowId(u32);

impl From<u32> for X11WindowId {
    fn from(x11_window: u32) -> Self {
        X11WindowId(x11_window)
    }
}

impl From<X11WindowId> for u32 {
    fn from(window: X11WindowId) -> Self {
        window.0
    }
}

impl fmt::Display for X11WindowId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:#x}", self.0)
    }
}

const ACTIVE_WINDOW_PROPERTY: &str = "_NET_ACTIVE_WINDOW";
const KDE_SERVICE_PROPERTY: &str = "_KDE_NET_WM_APPMENU_SERVICE_NAME";
const KDE_OBJECT_PATH_PROPERTY: &str = "_KDE_NET_WM_APPMENU_OBJECT_PATH";
const GTK_BUS_NAME_PROPERTY: &str = "_GTK_UNIQUE_BUS_NAME";
const GTK_MENUBAR_PATH_PROPERTY: &str = "_GTK_MENUBAR_OBJECT_PATH";
const GTK_APPLICATION_PATH_PROPERTY: &str = "_GTK_APPLICATION_OBJECT_PATH";
const GTK_WINDOW_PATH_PROPERTY: &str = "_GTK_WINDOW_OBJECT_PATH";
const MENU_PROPERTIES: [&str; 6] = [
    KDE_SERVICE_PROPERTY,
    KDE_OBJECT_PATH_PROPERTY,
    GTK_BUS_NAME_PROPERTY,
    GTK_MENUBAR_PATH_PROPERTY,
    GTK_APPLICATION_PATH_PROPERTY,
    GTK_WINDOW_PATH_PROPERTY,
];
const PROPERTY_LENGTH_WORDS: u32 = 1024;

#[derive(Debug, thiserror::Error)]
pub enum X11MenuLookupError {
    #[error("x11 connect: {0}")]
    Connect(#[from] ConnectError),
    #[error("x11 request: {0}")]
    Request(#[from] ConnectionError),
    #[error("x11 reply: {0}")]
    Reply(#[from] ReplyError),
    #[error("x11 lookup: {0}")]
    Panicked(#[from] Panicked),
    #[error("x11 event wait: {0}")]
    EventWait(#[from] io::Error),
    #[error("x11 request: {0}")]
    RequestOrId(#[from] ReplyOrIdError),
}

impl PartialEq for X11MenuLookupError {
    fn eq(&self, other: &Self) -> bool {
        self.to_string() == other.to_string()
    }
}

struct X11EventSocket {
    connection: RustConnection,
}

impl AsRawFd for X11EventSocket {
    fn as_raw_fd(&self) -> RawFd {
        self.connection.stream().as_raw_fd()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveX11Window {
    Window(X11WindowId),
    NoneActive,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum X11WindowMenu {
    KdeDbusMenu(DbusMenuLocation),
    GtkMenus(GtkMenuBarSource),
    Unpublished,
}

fn atom_named(connection: &RustConnection, atom_name: &str) -> Result<u32, X11MenuLookupError> {
    Ok(connection
        .intern_atom(false, atom_name.as_bytes())?
        .reply()?
        .atom)
}

fn read_active_window() -> Result<ActiveX11Window, X11MenuLookupError> {
    let (connection, screen_number) = x11rb::connect(None)?;
    let root_window = connection.setup().roots[screen_number].root;
    let active_atom = atom_named(&connection, ACTIVE_WINDOW_PROPERTY)?;
    let active_reply = connection
        .get_property(false, root_window, active_atom, AtomEnum::WINDOW, 0, 1)?
        .reply()?;
    let active_window = active_reply
        .value32()
        .and_then(|mut window_ids| window_ids.next())
        .unwrap_or(0);
    Ok(match active_window {
        0 => ActiveX11Window::NoneActive,
        window_id => ActiveX11Window::Window(X11WindowId::from(window_id)),
    })
}

fn read_menu_properties(
    window_id: X11WindowId,
) -> Result<HashMap<&'static str, String>, X11MenuLookupError> {
    let (connection, _) = x11rb::connect(None)?;
    let mut property_values = HashMap::new();
    for property_name in MENU_PROPERTIES {
        let property_atom = atom_named(&connection, property_name)?;
        let property_reply = connection
            .get_property(
                false,
                u32::from(window_id),
                property_atom,
                AtomEnum::ANY,
                0,
                PROPERTY_LENGTH_WORDS,
            )?
            .reply()?;
        let property_text = match String::from_utf8(property_reply.value) {
            Ok(property_text) => property_text.trim_end_matches('\0').to_owned(),
            Err(encoding_failure) => {
                tracing::warn!(%property_name, error = %encoding_failure, "global menu: x11 is not utf-8");
                continue;
            }
        };
        if !property_text.is_empty() {
            property_values.insert(property_name, property_text);
        }
    }
    Ok(property_values)
}

fn property_bus_name(
    property_values: &HashMap<&'static str, String>,
    property_name: &str,
) -> Option<OwnedBusName> {
    let property_text = property_values.get(property_name)?;
    OwnedBusName::try_from(property_text.as_str())
        .inspect_err(|name_failure| {
            tracing::warn!(%property_name, ?property_text, error = %name_failure, "global menu: x11");
        })
        .ok()
}

fn property_object_path(
    property_values: &HashMap<&'static str, String>,
    property_name: &str,
) -> Option<OwnedObjectPath> {
    let property_text = property_values.get(property_name)?;
    OwnedObjectPath::try_from(property_text.as_str())
        .inspect_err(|path_failure| {
            tracing::warn!(%property_name, ?property_text, error = %path_failure, "global menu: x11");
        })
        .ok()
}

fn kde_dbus_menu(property_values: &HashMap<&'static str, String>) -> Option<DbusMenuLocation> {
    let bus_name = property_bus_name(property_values, KDE_SERVICE_PROPERTY)?;
    let menu_path = property_object_path(property_values, KDE_OBJECT_PATH_PROPERTY)?;
    Some(DbusMenuLocation {
        bus_name,
        menu_path,
    })
}

fn gtk_menu_bar_source(
    property_values: &HashMap<&'static str, String>,
) -> Option<GtkMenuBarSource> {
    let bus_name = property_bus_name(property_values, GTK_BUS_NAME_PROPERTY)?;
    let menubar_path = property_object_path(property_values, GTK_MENUBAR_PATH_PROPERTY)?;
    let application_actions = property_object_path(property_values, GTK_APPLICATION_PATH_PROPERTY)
        .map_or(
            ApplicationActionPath::Unexported,
            ApplicationActionPath::Exported,
        );
    let window_actions = property_object_path(property_values, GTK_WINDOW_PATH_PROPERTY)
        .map_or(WindowActionPath::Unresolved, WindowActionPath::Resolved);
    Some(GtkMenuBarSource {
        menubar_path,
        action_groups: GtkActionGroups {
            bus_name,
            application_actions,
            window_actions,
        },
    })
}

fn window_menu_of_properties(property_values: &HashMap<&'static str, String>) -> X11WindowMenu {
    if let Some(location) = kde_dbus_menu(property_values) {
        return X11WindowMenu::KdeDbusMenu(location);
    }
    gtk_menu_bar_source(property_values).map_or(X11WindowMenu::Unpublished, X11WindowMenu::GtkMenus)
}

pub async fn active_x11_window() -> Result<ActiveX11Window, X11MenuLookupError> {
    blocking_poll(read_active_window).await
}

pub fn active_x11_window_changes()
-> impl Stream<Item = Result<ActiveX11Window, X11MenuLookupError>> + Send {
    (ready(active_window_property_notifications()))
        .try_flatten_stream()
        .triggered_rereads(active_x11_window)
}

fn active_window_property_notifications()
-> Result<impl Stream<Item = Result<(), X11MenuLookupError>> + Send, X11MenuLookupError> {
    let (connection, screen_number) = x11rb::connect(None)?;
    let root_window = connection.setup().roots[screen_number].root;
    let active_atom = atom_named(&connection, ACTIVE_WINDOW_PROPERTY)?;
    connection
        .change_window_attributes(
            root_window,
            &ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE),
        )?
        .check()?;
    let readable_socket =
        unsafe { AsyncFd::register(X11EventSocket { connection }) }.map_err(io::Error::from)?;
    Ok(stream::unfold(
        readable_socket,
        move |readable_socket| async move {
            loop {
                match readable_socket.get_ref().connection.poll_for_event() {
                    Ok(Some(Event::PropertyNotify(notification)))
                        if notification.atom == active_atom =>
                    {
                        return Some((Ok(()), readable_socket));
                    }
                    Ok(Some(_)) => continue,
                    Ok(None) => {}
                    Err(connection_failure) => {
                        tracing::debug!(error = %connection_failure, "global menu: x11 event connection");
                        return None;
                    }
                }
                let Ok(mut readiness) = readable_socket.readable().await else {
                    return None;
                };
                readiness.clear_ready();
            }
        },
    ))
}

pub async fn x11_window_menu(window_id: X11WindowId) -> Result<X11WindowMenu, X11MenuLookupError> {
    blocking_poll(move || read_menu_properties(window_id))
        .await
        .map(|property_values| window_menu_of_properties(&property_values))
}

impl crate::ShellSource for X11MenuLookupError {}
