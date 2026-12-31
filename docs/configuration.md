# Configuration

The file is `~/.config/sottomano.toml`. Every key is optional, and
`sottomano default-config` prints the [full default](#full-default) as a
starting point. The running shell applies every saved change. Unknown keys are
rejected: an invalid file raises a toast and the previous configuration stays
in use.

Warning limits are pairs, and a pair needs both values:

```toml
[panel_menus.storage.filesystem]
free_space = { warning = "100GB", critical = "2GB" }
```

Durations, percentages, sizes and power are text with a unit: `"20m"`, `"20%"`,
`"100GB"`, `"10W"`.

With home-manager, `services.sottomano.settings` takes the same keys as Nix
attributes, and the module writes them to that file verbatim.

## Compositors

The same file works on [niri](compositors/niri.md),
[sway](compositors/sway.md) and [Hyprland](compositors/hyprland.md). Gamepad bindings live in
[gamepad-steer's own config](https://codeberg.org/wvhulle/gamepad-steer#bindings).

## Full default

Every key with its default, as `sottomano default-config` prints it.

<!-- default-config:start -->
```toml
[theme]
transition_duration = "160ms"

[theme.palette]
background = "#1d1d1d"
text = "#c4cbcf"
primary = "#b0d5df"
success = "#b2cf87"
warning = "#f4ce69"
danger = "#f07c82"
background_weak = "#282828"
background_strong = "#373737"
secondary = "#bdaead"
outline = "#918072"
link = "#8fb2c9"
highlight = "#be9db9"

[theme.font]
text_size = "14px"

[theme.spacing]
item_gap = "4px"
surface_inset = "10px"
group_gap = "14px"

[theme.line_widths]
outlines_and_dividers = "1px"
fill_gauges = "3px"
sliders_progress_and_markers = "2px"

[desktop_panels]
height = "24px"

[desktop_panels.slot_drag]
ghost_scale = 1.08
spring_load_delay = "600ms"

[desktop_panels.edge_reveal]
sliver = "8px"
hide_delay = "300ms"

[menus]
scroll_fade_rows = 1.5
hint_trigger = "hold"
recovery_highlight = "30s"

[app_launcher]
maximum_frequent_apps = 8

[sliders]
scroll_step = "5%"

[scrolling]
wheel_line_px = 60.0
wheel_easing = "140ms"
touchpad_glide = "250ms"

[hover_cards]
pointer_delay = "200ms"
maximum_table_rows = 10
copy_flash_duration = "700ms"

[panel_menus.hardware.compute]
cpu_load = { warning = "70%", critical = "90%" }

[panel_menus.hardware.compute.temperature_sensors]

[panel_menus.hardware.memory]
ram_used = { warning = "75%", critical = "90%" }

[panel_menus.hardware.memory.ram_growth]
trend_window = "2m"
full_within = { warning = "5m", critical = "1m" }

[panel_menus.hardware.power]
charge = { warning = "30%", critical = "15%" }
battery_draw = { warning = "10W", critical = "20W" }
time_left = { warning = "20m", critical = "10m" }

[panel_menus.hardware.power.sounds.plugged]
theme = "power-plug"

[panel_menus.hardware.power.sounds.unplugged]
theme = "power-unplug"

[panel_menus.hardware.power.sounds.low]
theme = "battery-low"

[panel_menus.hardware.power.sounds.critical]
theme = "battery-caution"

[panel_menus.storage.filesystem]
free_space = { warning = "100GB", critical = "2GB" }

[panel_menus.storage.drive.temperature_sensors]

[panel_menus.storage.drive.sounds.appeared]
theme = "device-added"

[panel_menus.storage.drive.sounds.disappeared]
theme = "device-removed"

[panel_menus.storage.portable_device.sounds.appeared]
theme = "device-added"

[panel_menus.storage.portable_device.sounds.disappeared]
theme = "device-removed"

[panel_menus.network.reachability]
latency_target = "1.1.1.1"
metered_cycle_start_day = 1
latency = { warning = "100ms", critical = "300ms" }

[panel_menus.network.bluetooth]
device_battery = { warning = "20%", critical = "10%" }

[panel_menus.network.bluetooth.sounds.appeared]
theme = "device-added"

[panel_menus.network.bluetooth.sounds.disappeared]
theme = "device-removed"

[panel_menus.agenda.clock.local_time]
pin = "forced"

[panel_menus.agenda.caldav]
server_url = ""
user = ""
upcoming_days = 7
change_poll_interval = "1m"
recheck_interval = "15m"

[panel_menus.agenda.weather.rain_alerts]
lead_time = "15m"
minimum_millimeters_per_hour = 0.5
heavy_millimeters_per_hour = 4.0

[panel_menus.agenda.focus_session]
idle_detection_delay = "30s"
shortest_counted_focus = "1s"
idle_after = "3m"
warning_snooze = "15m"
history_retention = "400d"
session_length = { warning = "45m", critical = "1h 30m" }
switches_per_hour = { warning = 100, critical = 300 }
switch_heat = { span = "30m", warning = 20, critical = 32 }

[panel_menus.agenda.focus_session.app_daily_budget_minutes]

[panel_menus.agenda.focus_session.project_daily_budget_minutes]

[panel_menus.media.player.lyrics]
lrclib_lookup = "enabled"

[panel_menus.media.audio]
speaker_level = { warning = "80%", critical = "95%" }
microphone_level = { warning = "50%", critical = "15%" }

[panel_menus.home.home_assistant]
server_url = ""
label = "sottomano"

[panel_menus.services]
budget_used = { warning = "75%", critical = "90%" }

[panel_menus.services.systemd]
slow_unit_after = "5s"
slower_boot = { warning = "25%", critical = "60%" }

[panel_menus.services.claude_usage]
monthly_budget_usd = 200

[panel_menus.services.copilot_usage]
monthly_budget_usd = 40

[panel_menus.services.openrouter_credit]
monthly_budget_usd = 20
daily_warning_usd = 5
max_input_usd_per_million_tokens = 4.0
max_output_usd_per_million_tokens = 4.0

[panel_menus.session.tray.items.Signal_status_icon_1]
icon = "shown"
left_click = "focus_app_window"
middle_click = "secondary_activate_item"
right_click = "ignore"
window_app_id = "signal"

[panel_menus.session.tray.items.spotify-client]
icon = "shown"
left_click = "focus_app_window"
middle_click = "secondary_activate_item"
right_click = "ignore"
window_app_id = "spotify"

[panel_menus.session.tray.items.steam]
icon = "shown"
left_click = "focus_app_window"
middle_click = "secondary_activate_item"
right_click = "ignore"
window_app_id = "steam"

[window_list]
activity_indicators = "shown"
nixpkgs_branch = "nixpkgs-unstable"
nixos_flake = "/etc/nixos"
maximum_window_title_width = "200px"
workspace_slide_duration = "250ms"

[window_list.agents]
kitty = "enabled"
wezterm = "enabled"
pty_shells = "enabled"

[workspace_switcher]
preview_scale = 0.19
stay_open_after_switch = "1s 500ms"

[notification_toasts]
sound_theme = "ocean"

[notification_toasts.placement]
fallback_corner = "bottom-right"

[notification_toasts.lifetime]
quiet_severity_timeout = "12s"
normal_severity_timeout = "20s"
critical_severity_timeout = "0s"
level_change_timeout = "1s 500ms"

[notification_toasts.card]
appear = "90ms"
dismiss_fade = "140ms"
expire_fade = "220ms"

[notification_toasts.while_typing]
idle_delay = "750ms"
background_opacity = "50%"

[notification_toasts.category_sounds]

[calendar]
other_time_zones = ["Asia/Shanghai"]

[launched_programs]
terminal_command_prefix = ["kitty", "-e"]
browser_new_window_command = ["firefox", "--new-window"]
color_temperature_service = "screen-temperature.service"

[clipboard]
toast_preview_lines = 6
share_commands = []

[shell_integration]
command_toast_threshold = "10s"
quiet_commands = ["top", "htop", "btop", "watch", "vim", "nvim", "nano", "less", "man", "ssh", "zellij", "hx", "lazygit"]

[browser_windows]
new_tab_placement = "same-window"

[secrets]
```
<!-- default-config:end -->

## Palette from base16 schemes

`[theme.palette]` fixes the colors. To follow the dark and light color scheme
instead, name a [base16](https://github.com/tinted-theming/home) scheme file for
each; the bar reads both when the config loads and switches between them as the
color scheme changes:

```toml
[theme.base16]
dark = "/path/to/gruvbox-dark-hard.yaml"
light = "/path/to/atelier-dune-light.yaml"
```

The roles map from the scheme's slots: `base00` background, `base01` weak
background, `base02` strong background, `base03` outline, `base04` secondary
text, `base05` text, `base0C` primary, `base0B` success, `base0A` warning,
`base08` danger, `base0D` link and `base0E` highlight. A scheme file that cannot be read, lacks one of those slots or holds something
that is not a color rejects the config.

## Sounds

Every toast plays one sound from the freedesktop sound theme named by
`notification_toasts.sound_theme`. The package ships the KDE Ocean and
freedesktop themes; any other theme installed under `sounds/` in an XDG data
directory works.

`sottomano sounds themes` lists the installed themes, `sottomano sounds names
[THEME]` the sound names a theme provides, and `sottomano sounds categories`
which sound file each notification category plays with your configuration.

A sound is one of:

```toml
appeared = "silent"
appeared = { theme = "device-added" }
appeared = { file = "/path/to/sound.oga" }
```

A missing theme, sound name or file rejects the configuration.

### Toast sounds by category

A toast's sound follows what it reports. A program names that with the
freedesktop `category` hint (`notify-send --category`, or
`sottomanoctl notify --category`). The built-in categories and their sounds:

| category | sound (first one the theme has) |
|---|---|
| `x-agent.approval` | `dialog-warning-auth`, `dialog-question` |
| `x-agent.waiting` | `message-attention`, `message-new-instant` |
| `x-agent.finished` | `completion-success`, `complete` |
| `x-agent.failed` | `completion-fail`, `dialog-error` |
| `x-agent.plan` | `message-highlight`, `message` |
| `x-ci.passed` | `outcome-success`, `complete` |
| `x-ci.failed` | `outcome-failure`, `dialog-error` |
| `x-auth.failed` | `dialog-warning-auth`, `dialog-error` |

The freedesktop categories (`device.added`, `email.arrived`, `im.received`,
`network.disconnected`, `transfer.complete` and the others) have sounds of their
own as well. A toast without a known category sounds by urgency: critical,
warning, with actions, plain or quiet.

Replace a category's sound in `[notification_toasts.category_sounds]`. Keys are
category names; an unknown name that does not start with `x-` is rejected.

```toml
[notification_toasts.category_sounds]
"x-agent.finished" = { theme = "bell" }
"x-ci.passed" = "silent"
"x-gnome.music" = { file = "/path/to/chime.oga" }
```

A toast's own `sound-name`, `sound-file` or `suppress-sound` hint
(`sottomanoctl notify --sound`, `--sound-file` or `--silent`) takes precedence
over its category.

### Notification groups

The notifications the shell raises itself, such as a drive connecting or the
battery running low, set their sounds in their group's `sounds` table. The
notification sound switch in the Agenda menu mutes every sound.

## Tray clicks

Each tray item has a rule under `[panel_menus.session.tray.items.<id>]`, keyed by
its StatusNotifierItem id.

| Key | Values | Effect |
|---|---|---|
| `left_click`, `middle_click`, `right_click` | `focus_app_window`, `activate_item`, `secondary_activate_item`, `ignore` | what a press on the icon does |
| `window_app_id` | app id | the window to focus when it belongs to another process, such as X11 apps behind xwayland-satellite |
| `icon` | `shown`, `hidden` | whether the icon shows |

`focus_app_window` falls back to activating the item when no single window
matches. The popup shows which one a press will do.

## Clipboard

`[clipboard]` sets where copied content can be sent from the copy toast. A link
or a path to an existing file gets **Open**, other text gets **Search**, which hands the text to the default browser's own
search engine, and each entry of `share_commands` adds a
button that runs its command with the copied text on standard input:

```toml
[[clipboard.share_commands]]
label = "Notes"
glyph = "note"
command = ["tee", "--append", "/home/me/notes/inbox.md"]
```

`glyph` is one of `note`, `terminal`, `robot`, `chat`, `envelope`, `bookmark`,
`translate`, `code`, `phone`, `cloud`.

The toast shows copied text as a monospace block of at most
`toast_preview_lines` lines.

## Menu bar

The menu bar has no config keys; its switches are in the App menu bar group of the Settings menu, as [Menu bar](guide/menu-bar.md) shows.

## Shell integration

Each interactive shell reports its command and working directory to the bar.
The window list labels and groups terminals from these reports, and a long
command that finishes in a window you are not looking at shows a toast;
`[shell_integration]` sets how long counts as long. The home-manager module adds
the hook to nushell, bash, zsh and fish. Elsewhere, source the hook for your
shell from `share/sottomanoctl/hooks` in the `sottomanoctl` package.

`sottomanoctl` also drives the bar from scripts and keybindings:

```sh
sottomanoctl terminal open
sottomanoctl browser open
sottomanoctl notify --summary "Backup done" --program restic --body "42 GiB copied"
sottomanoctl notify --summary "Claude is waiting" --program claude --body "**Done**, see `README.md`" --format markdown
sottomanoctl notify --summary "Approve?" --program claude --action allow Allow --action deny Deny --choice print
sottomanoctl notify --summary "Build" --program cargo --tag build --progress 40
sottomanoctl close --program cargo --tag build
sottomanoctl quiet on --for 25m
sottomanoctl quiet hold -- obs
sottomanoctl quiet status --follow
sottomanoctl appearance toggle
sottomanoctl appearance status --json
```

| Command | Does |
|---|---|
| `terminal open` | opens another window of the last focused terminal, in its directory; from wezterm, or without a terminal, it runs the first word of `[launched_programs] terminal_command_prefix`; exits 1 when the bar is not running, so a binding can fall back with `sottomanoctl terminal open \|\| kitty` |
| `browser open [URL]` | opens another window of the last focused Firefox through the extension, in that window's container and private mode, on the address when one is given; without a connected Firefox it runs `[launched_programs] browser_new_window_command` with the address appended; exits 1 when the bar is not running, so a binding can fall back with `sottomanoctl browser open \|\| firefox --new-window` |
| `browser reopen` | reopens the window the last focused Firefox closed last |
| `notify` | shows a toast on the window that runs it; `--tag` replaces the earlier toast with that tag, `--expire-after 5s` closes it after that long instead of after `[notification_toasts.lifetime]`'s timeout for its severity, `--choice print` waits for the pressed action |
| `close` | withdraws a tagged toast |
| `quiet` | sets do not disturb: `on`, `off`, `hold -- <command>`, `schedule`, `status` |
| `appearance` | sets the colour scheme: `dark`, `light`, `toggle`, `auto on`, `auto off`, `status` |

`--help` on each command lists its flags. A remote login such as an SSH session
shows no toasts and can read status but not change it.

## Firefox extension

The Sottomano Browser Pages extension reports each Firefox window's page,
favicon, sound, camera, microphone and screen use, container, private state and
downloads to the bar through the native host `sottomano-browser-host` from the
`sottomanoctl` package. With it the window list groups Firefox windows by site
and shows their favicons, a middle click mutes only that window's tab, a window
that captures shows the device, the hover card links the page and names the
container, and focus time counts each site among the projects (private windows
excepted). A toast on the window that downloads shows the progress of each file
and can cancel it. The same toast then tells that the download finished or
failed, and can open the finished file, show it in its folder or retry the
download. "Show downloads in the
window list" in the settings menu also draws the progress under the window in
the window list; it is off at first. Links pressed in the bar open in the last focused Firefox. Firefox windows without a report stay in the plain Firefox group.

The home-manager option `services.sottomano.firefoxIntegration.enable`
installs the native host and the extension. Elsewhere, copy
`lib/mozilla/native-messaging-hosts/work.sottomano.browser_pages.json` from the
`sottomanoctl` package to `~/.mozilla/native-messaging-hosts/` and install the
extension from addons.mozilla.org.

With `[browser_windows] new_tab_placement = "own-window"` the extension moves
every tab that opens beside another one into a window of its own; the bar
applies a change to the setting without a Firefox restart. The home-manager
option `services.sottomano.firefoxIntegration.windowPerTab.enable` sets it,
makes links open in new windows and hides the tab bar in the Firefox profile
named by `services.sottomano.firefoxIntegration.windowPerTab.profile`. The tab
bar still appears in a window that holds several tabs, for example when the
extension is not running.

The preferences of the extension in `about:addons` show the versions of the
extension, the native host and sottomano, whether they are connected and where
new tabs open. Look there first when a feature of the extension is missing.

## Secrets

The `[secrets]` table names the file that holds each API key or password; a
relative path resolves against `~/.config`:

```toml
[secrets]
caldav_password = "/run/agenix/caldav-password"
gh_auth_token = "sottomano/gh-auth-token"
```

`sottomano secrets` lists every key, what it enables and whether its file is
present. Widgets whose secret is missing stay hidden. Restart the bar after
changing a path.
