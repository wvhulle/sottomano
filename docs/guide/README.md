# Guide

The recordings use fixtures, so the numbers are made up.

## Levels

| Level | What it is |
|---|---|
| Panel | The bar along the top or bottom edge, split into a left, middle and right zone. |
| Menu | An icon on a panel that opens a list of groups. |
| Group | One row in a menu, for one source such as the CPU or Tailscale. |
| Instance group | A group repeated per device or item: per GPU, adapter, player, controller or game. |
| Indicator | One reading or control inside a group. |
| Popup | The card that opens when hovering an indicator or its info icon. |
| Section | A titled block in a popup. |

## Using menus

| Gesture | Where | Effect |
|---|---|---|
| Press | menu icon | Opens the menu; pressing it again closes it. |
| Hover or press | other menu icon while a menu is open | Switches to that menu. |
| Hover | group row | Opens the group's indicators beside the menu. |
| Press | group row | Opens the indicators at once, or below the row in an accordion. |
| Hover | indicator or info icon | Opens its popup. |
| Press outside, Escape | anywhere | Closes the menu. |
| Press | pin on a group row or indicator | Puts it on the panel next to its menu icon. |
| Press | unpin in a pinned popup | Returns it to the menu. |

## Colours

| Colour of an indicator | Meaning |
|---|---|
| Red | It has a problem. |
| Yellow | It has a warning, or is busy changing state. |
| Green | Its problem just cleared; it returns to normal after `menus.recovery_highlight`. |

Each colour belongs to the indicator itself. Menu and group icons do not take over the colours of the indicators inside them.

## Bells

An indicator has a bell if it can send [toasts](toasts.md); a group has one if any of its indicators does.

| Bell | Meaning |
|---|---|
| Filled | Toasts are on, whether or not the indicator is pinned. |
| Outlined | Toasts are off. |

A group's bell sets all its indicators at once.

## Menus from the keyboard

| Keys | Effect |
|---|---|
| Hold Super+Ctrl | Shows a letter on each menu icon of the focused output. |
| Super+Ctrl+letter | Opens that menu; pressing it again closes it. |
| Tap Super+Ctrl, then a letter | The same, with `menus.hint_trigger = "tap"`; a second tap or Escape hides the letters. |
| Up, Down | Moves to the previous or next group or indicator. |
| Arrow toward the submenus | Enters the open group. |
| Arrow away from them | Returns to the group. |
| Enter, Space | Presses the selected indicator. |
| Escape | Closes the menu. |

Each menu icon's popup names its letter. How the hold starts depends on the
[compositor](../compositors/).

Pins are remembered across restarts. The Menus group in the [Settings](settings.md) menu switches to accordion menus and to opening menus on hover.

## Menus

<!-- menus:start -->

| Menu | Panel | Zone | Groups |
|---|---|---|---|
| [Hardware](hardware.md) | top | left | Power, Compute, Memory, GPU |
| [Storage](storage.md) | top | left | Filesystem, Drive, Portable device |
| [Network](network.md) | top | left | Reachability, Tailscale, VPN, Wi-Fi, Mobile modem, Ethernet, Bluetooth |
| [Agenda](agenda.md) | top | middle | Clock, Calendar, Weather, Location, Quiet schedule, Notifications, Focus session |
| [Power](power.md) | top | right | Lock, Sleep, Shut down, Leave session |
| [Display](display.md) | top | right | Monitor, Dark mode, Color temperature, Unsplash wallpaper |
| [Media](media.md) | top | right | Audio, Capture, Voice dictation, Media |
| [Gaming](gaming.md) | top | right | Controller discovery, Steam downloads, Steam tools, Steam filtered collections, Gamepads, Steam game, Steam collection |
| [Home](home.md) | top | right | Home area |
| [Applications](applications.md) | bottom | left | App launchers |
| [Settings](settings.md) | bottom | left | Theme, Panels, Sidebar, Tooltips, Notification popups, Screen edge, Windows, Window list, App launcher, Urgency sounds, Category sounds, Menus, Menu behaviour, App menu bar |
| [Virtualization](virtualization.md) | bottom | right | QEMU machines, VirtualBox machines, VMware machines, microvm.nix guests, Incus instances, nspawn containers, LXC containers, Podman containers, Docker containers, Apptainer containers, Waydroid, Flatpak apps, Memory limits |
| [Services](services.md) | bottom | right | Llama server, CI runs, Claude usage, Copilot usage, OpenRouter credit, Systemd, System journal, User journal, Malware protection, Pending upgrades, Message buses |
| [Session](session.md) | bottom | right | Clipboard, Idle, Login session, Tray |

<!-- menus:end -->

The panels also hold the focused window's [menu bar](menu-bar.md), at the top left, and the [workspaces and window list](windows-and-workspaces.md), at the bottom left and middle.

[Notification toasts](toasts.md) appear outside the panels.
