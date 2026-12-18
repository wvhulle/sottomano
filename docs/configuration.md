# Configuration

The file is `~/.config/sottomano.toml`. Every key is optional, and
`sottomano default-config` prints the [full default](#full-default) as a
starting point. The running shell applies every saved change. Unknown keys are
rejected: an invalid file raises a toast and the previous configuration stays
in use.

With home-manager, `services.sottomano.settings` takes the same keys as Nix
attributes, and the module writes them to that file verbatim.

## Compositors

The same file works on [niri](compositors/niri.md),
[sway](compositors/sway.md) and [Hyprland](compositors/hyprland.md). A gamepad
`compositor_actions` entry the running compositor has no equivalent for shows a
toast saying so.

## Full default

Every key with its default, as `sottomano default-config` prints it.

<!-- default-config:start -->
```toml
[theme.palette]
background = "#0b0e14"
text = "#e6e1cf"
primary = "#95e6cb"
success = "#aad94c"
warning = "#ffb454"
danger = "#f07178"
background_weak = "#202229"
background_strong = "#3e4b59"
secondary = "#bfbdb6"
outline = "#565b66"
link = "#59c2ff"
highlight = "#d2a6ff"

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
focus_indicator_duration = "160ms"

[group_menus]
scroll_fade_rows = 1.5
hint_trigger = "hold"

[indicator_group_layout]
expansion_duration = "180ms"

[group_items]
slider_expansion_duration = "180ms"

[scrolling]
wheel_line_px = 60.0
wheel_easing = "140ms"

[hover_cards]
copy_flash_duration = "700ms"

[hover_cards.loading]
debug_delay = "0s"

[hover_cards.loading.placeholder]
effect = "pulse"
period = "1s 400ms"

[hover_cards.loading.intro]
effect = "fade"
duration = "500ms"

[hover_cards.loading.replace]
effect = "decode"
duration = "350ms"
glyph_change = "55ms"

[overlay_surfaces]
surface_morph_duration = "160ms"
typing_idle_delay = "750ms"
typing_background_opacity = 0.5

[panel_menus.hardware.compute.temperature_sensors]

[panel_menus.hardware.memory_board.growth_trend]
trend_window = "2m"
warning_when_full_within = "5m"
critical_when_full_within = "1m"

[panel_menus.hardware.power.sounds.plugged]
theme = "power-plug"

[panel_menus.hardware.power.sounds.unplugged]
theme = "power-unplug"

[panel_menus.hardware.power.sounds.low]
theme = "battery-low"

[panel_menus.hardware.power.sounds.critical]
theme = "battery-caution"

[panel_menus.storage.physical_drive.temperature_sensors]

[panel_menus.storage.physical_drive.sounds.appeared]
theme = "device-added"

[panel_menus.storage.physical_drive.sounds.disappeared]
theme = "device-removed"

[panel_menus.storage.mtp_device.sounds.appeared]
theme = "device-added"

[panel_menus.storage.mtp_device.sounds.disappeared]
theme = "device-removed"

[panel_menus.network.reachability]
latency_target = "1.1.1.1"
metered_cycle_start_day = 1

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
push_safety_recheck_interval = "15m"
subscription_download_interval = "15m"

[panel_menus.agenda.weather.rain_alerts]
lead_time = "15m"
minimum_millimeters_per_hour = 0.5
heavy_millimeters_per_hour = 4.0

[panel_menus.agenda.session_focus]
idle_detection_delay = "30s"
shortest_counted_focus = "1s"
idle_after = "3m"
session_warning = "45m"
session_critical = "1h 30m"
warning_snooze = "15m"
switches_per_hour_warning = 100
switches_per_hour_critical = 300
switch_heat_span = "30m"
switch_heat_warning = 20
switch_heat_critical = 32

[panel_menus.agenda.session_focus.app_daily_budget_minutes]

[panel_menus.agenda.session_focus.project_daily_budget_minutes]

[panel_menus.media.media.lyrics]
lrclib_lookup = "enabled"

[panel_menus.media.voice_dictation.sounds.listening]
theme = "service-login"

[panel_menus.media.voice_dictation.sounds.finished]
theme = "service-logout"

[panel_menus.media.voice_dictation.sounds.failed]
theme = "dialog-error"

[panel_menus.home.home_assistant]
server_url = ""
label = "sottomano"

[panel_menus.services.systemd_manager]
slow_job = "10s"
slow_boot_unit = "5s"
slow_shutdown_stop = "5s"
slower_boot_warning_percent = 25
slower_boot_critical_percent = 60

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

[output_windows]
audio_indicator = "shown"
audio_waveform = "shown"
progress = "shown"
count_badge = "shown"
nixpkgs_branch = "nixpkgs-unstable"
nixos_flake = "/etc/nixos"
maximum_window_title_width = "200px"
workspace_slide_duration = "250ms"

[output_windows.agents]
kitty = "enabled"
wezterm = "enabled"
pty_shells = "enabled"

[workspace_switcher]
preview_scale = 0.19

[notification_toasts]
sound_theme = "ocean"

[notification_toasts.placement]
fallback_corner = "bottom-right"

[notification_toasts.lifetime]
quiet_severity_timeout = "12s"
normal_severity_timeout = "20s"
critical_severity_timeout = "0s"

[notification_toasts.card]
appear = "90ms"
dismiss_fade = "140ms"
expire_fade = "220ms"
motion = "160ms"

[notification_toasts.category_sounds]

[calendar]
other_time_zones = ["Asia/Shanghai"]

[launched_programs]
terminal_command_prefix = ["kitty", "-e"]
browser_new_window_command = ["firefox", "--new-window"]
color_temperature_service = "screen-temperature.service"

[shell_integration]
command_toast_threshold = "10s"
quiet_commands = ["top", "htop", "btop", "watch", "vim", "nvim", "nano", "less", "man", "ssh", "zellij", "hx", "lazygit"]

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
| `terminal open` | opens a terminal in the directory of the last focused terminal; exits 1 when the bar is not running, so a binding can fall back with `sottomanoctl terminal open \|\| kitty` |
| `browser open` | runs `[launched_programs] browser_new_window_command`; exits 1 when the bar is not running, so a binding can fall back with `sottomanoctl browser open \|\| firefox --new-window` |
| `notify` | shows a toast on the window that runs it; `--tag` replaces the earlier toast with that tag, `--choice print` waits for the pressed action |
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
that captures shows the device, a window that downloads shows the progress, the
hover card links the page and names the container, and downloads show as
toasts. Firefox windows without a report stay in the plain Firefox group.

The home-manager option `services.sottomano.firefoxIntegration.enable`
installs the native host and the extension. Elsewhere, copy
`lib/mozilla/native-messaging-hosts/work.sottomano.browser_pages.json` from the
`sottomanoctl` package to `~/.mozilla/native-messaging-hosts/` and install the
extension from addons.mozilla.org.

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
