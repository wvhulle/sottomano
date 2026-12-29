# Architecture

One diagram per flow. Building and testing is in [Development](development.md).

## Workspace

| Crate | Holds |
|---|---|
| `toml-config/` | the config types and their loading |
| `compositors/model/` | compositor-neutral windows, workspaces, outputs, requests and styling |
| `compositors/niri/`, `sway/`, `hyprland/` | one backend each; all compositor-specific code |
| `compositors/connection/` | detection of the running compositor |
| `system-readings/` | the data sources, as streams |
| `system-commands/` | what the shell writes to desktop services |
| `app-integration/` | how each application's windows are titled, grouped and iconed |
| `icons/` | the embedded icon sets |
| `corredo/` | generic iced widgets that know nothing about the shell |
| `surfaces/` | panels, window list, workspace switcher, hover cards, toasts and theme |
| `panel-nodes/` | what groups and indicators are built from |
| `zones/` | the menus with their groups, one crate per panel zone |
| `panel-menus/` | the zone crates combined into one set of menus |
| `sottomano/` | the running shell |
| `system-ids/` | typed process, user and session ids |
| `bus-contract/` | the session bus interfaces the shell serves, their proxies and wire types |
| `ctl/` | `sottomanoctl` and the browser's native messaging host |
| `tooling/` | scenes and fixtures, tour recordings, xtask |

Only the shell crate depends on a compositor backend.

## Starting programs

| The program | How to start it |
|---|---|
| finishes and gives a result | a plain `Command`, checked with `successful_stdout` |
| stays open for the user | `CompositorRequest::Spawn(ProgramLaunch)` |

Everything the shell starts itself runs in the control group of
`sottomano.service` and is stopped with it. A program that stays open has to be
started by the compositor or by the user's service manager instead.

## Startup

A data source becomes a subscription that yields messages while a reading it
backs is on screen or can alert.

```mermaid
flowchart TB
  config_file[("$XDG_CONFIG_HOME/sottomano.toml")]
  config_loading["config loading"]
  config_file --> config_loading

  subgraph compositors_crate [compositors]
    compositor_events["compositor IPC<br>niri, sway or Hyprland backend"]
  end

  subgraph sources_crate [system-readings]
    file_watches["inotify<br>config file, desktop entries"]
  end

  subgraph shell_crate [sottomano]
    shell_startup["shell startup"]
    message_subscriptions["message subscriptions"]
    shell_update["shell update"]
  end

  config_loading --> shell_startup
  shell_startup -->|startup load tasks| shell_update
  compositor_events & file_watches --> message_subscriptions
  message_subscriptions --> shell_update
```

## Readings to messages

Every live reading arrives as a message from a subscription. The tour
recordings and the windowed tester feed fixtures instead.

```mermaid
flowchart TB
  subgraph sources_crate [system-readings]
    desktop_bus["D-Bus (zbus)<br>power, login session, media, …"]
    notification_server["freedesktop<br>notification server"]
    wayland_outputs["Wayland outputs"]
    file_watches["inotify<br>config file, desktop entries"]
    readings_sources["sources<br>polled, pushed, push and poll, read once"]
  end

  subgraph compositors_crate [compositors]
    compositor_events["compositor IPC<br>niri, sway or Hyprland backend"]
  end

  message_subscriptions["message subscriptions"]
  source_subscriptions["source subscriptions"]
  shell_message["shell messages"]

  desktop_bus & notification_server & compositor_events & wayland_outputs & file_watches --> message_subscriptions
  readings_sources -->|source values| source_subscriptions
  source_subscriptions --> shell_message
  shell_message --> message_subscriptions
```

## Messages to screen and back

Each group updates and views its own indicators, and restores and persists its
own state in SQLite.

```mermaid
flowchart TB
  shell_update["shell update"]
  shell_view["shell view"]

  subgraph surfaces_crate [surfaces]
    surface_stores["surface preferences<br>toasts, window list, workspaces"]
  end

  subgraph widgets_crate [zones]
    indicator_groups["indicator groups<br>update, view"]
    group_stores["per-group SQLite state<br>dark mode schedule, idle timeouts,<br>focus spans, app launches, shell settings, …"]
    indicator_groups <-->|restore / persist| group_stores
  end

  layer_surfaces["layer-shell surfaces<br>bars, panel, sidebar, toasts, hover cards"]
  state_database[("$XDG_STATE_HOME/sottomano/state.db")]

  shell_update <-->|group messages and tasks| indicator_groups
  shell_update -->|state| shell_view
  shell_view --> layer_surfaces
  group_stores & surface_stores <--> state_database
  shell_update <-->|surface messages and tasks| surface_stores
```

## Writes to the desktop

Groups write through the commands crate and through the running compositor's
backend, which also renders the window styling rule file.

```mermaid
flowchart TB
  indicator_groups["indicator groups"]

  subgraph sinks_crate [system-commands]
    service_commands["service commands<br>volume, power, network, tray, …"]
    notification_signals["notification<br>signals"]
    rules_file_writes["window styling<br>rule file writes"]
  end

  subgraph compositors_crate [compositors]
    compositor_requests["compositor requests<br>and rule rendering"]
  end

  compositor_rules_file[("$XDG_CONFIG_HOME/sottomano/<br>niri.kdl, sway.conf or hyprland.lua")]

  indicator_groups -->|write tasks| service_commands & notification_signals & rules_file_writes & compositor_requests
  rules_file_writes -->|rendered by| compositor_requests
  rules_file_writes -->|rewrite| compositor_rules_file
```
