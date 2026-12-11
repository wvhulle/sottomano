# Configuration

There is one TOML file. The complete default below is generated from the code,
so it cannot drift from what the shell actually reads.

## The config file

The file is `$XDG_CONFIG_HOME/sottomano.toml`, usually
`~/.config/sottomano.toml`. Every key is optional, so the file only needs what
differs from the defaults. `sottomano default-config` prints the
[full default](#full-default), and its output is a working starting point for
the file.

The running shell watches the file and applies every saved change in place.
Unknown keys are rejected. An invalid file raises a toast naming the problem,
and the previous configuration stays in use.

With home-manager, `services.sottomano.settings` takes the same keys as Nix
attributes, and the module writes them to that file verbatim.

## Compositors

The same file works on niri, sway and Hyprland. The gamepad's
`compositor_actions` name compositor-neutral actions; on a compositor without an
equivalent, such as `toggle_overview` on sway, pressing the button shows a toast
saying so. The Windows group in the Settings menu keeps its settings in the state database
and writes them as rules for the running compositor, which its page explains how
to include: [niri](compositors/niri.md), [sway](compositors/sway.md),
[Hyprland](compositors/hyprland.md).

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

[panel_menus.gaming.gamepad.navigation]
stick = "left"
up = "focus_workspace_up"
down = "focus_workspace_down"
left = "focus_left"
right = "focus_right"

[panel_menus.gaming.gamepad.pointer]
stick = "right"
pixels_per_second = 1600
left_button = "right_trigger"
right_button = "right_stick"

[panel_menus.gaming.gamepad.typed_keys]
south = "Return"
east = "BackSpace"
north = "shift+Tab"
west = "Escape"
dpad_up = "Up"
dpad_down = "Down"
dpad_left = "Left"
dpad_right = "Right"
back = "Tab"

[panel_menus.gaming.gamepad.compositor_actions]
left_shoulder = "move_left"
right_shoulder = "move_right"
start = "maximize"
guide = "toggle_overview"
left_stick = "focus_previous_window"

[panel_menus.gaming.gamepad.commands]

[panel_menus.gaming.gamepad.push_to_talk]
button = "left_trigger"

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
max_blended_usd_per_million = 4.0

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

The roles map from the scheme's slots: `base00` background, `base02` weak
background, `base03` strong background, `base04` secondary text, `base05` text,
`base0C` primary, `base0B` success, `base0A` warning and `base08` danger. A
scheme file that cannot be read, lacks one of those slots or holds something
that is not a color rejects the config.

## Sounds

Every toast and every notification the shell raises itself plays one sound
from the freedesktop sound theme named by `notification_toasts.sound_theme`
(default `ocean`). The package ships the KDE Ocean and freedesktop themes. Any
other theme works once it is installed where the shell looks: `sounds/<theme>/`
under `$XDG_DATA_HOME` (usually `~/.local/share`) or under any directory in
`$XDG_DATA_DIRS`. Installing it is up to you, through any package manager or by
unpacking it into `~/.local/share/sounds`. A theme's `Inherits` themes are
searched after it, and the freedesktop theme last, as the sound theme
specification describes.

`sottomano sounds themes` lists the installed themes, `sottomano sounds names
[THEME]` the sound names a theme provides, and `sottomano sounds categories`
which sound file each notification category plays with your configuration.

A sound is one of:

```toml
appeared = "silent"
appeared = { theme = "device-added" }
appeared = { file = "/path/to/sound.oga" }
```

The configuration is rejected, and the previous one stays active, when the
sound theme is not installed, when a theme it inherits is missing, or when a
configured sound name or file does not exist. A toast that asks for a missing
sound itself plays nothing and logs an error.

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

The shell raises its own notifications when a drive, phone or Bluetooth device
connects or disconnects, when the charger is plugged in or out, when dictation
starts, stops or fails, and when the battery runs low. Each group sets its
sounds in its `sounds` table.

The notification sound toggle in the agenda menu mutes every sound. During
quiet hours these notifications are not shown, and a group whose menu is open
shows none.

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

Each interactive shell reports its prompt, the command it runs and its working directory to the bar through `sottomanoctl shell report`. The window list labels and groups terminal windows from these reports, and a long command that finishes in a window you are not looking at shows a toast; `[shell_integration]` sets how long counts as long and which commands never toast. The home-manager module adds the hook to every shell enabled through home-manager (nushell, bash, zsh and fish); turn that off with `services.sottomano.shellIntegration.enable = false`. Elsewhere, source the hook for your shell from the `share/sottomanoctl/hooks` directory of the `sottomanoctl` package. A terminal whose shell has no hook shows the window title instead.

`sottomanoctl` also drives the bar from scripts and keybindings:

```sh
sottomanoctl terminal open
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

`terminal open` opens a terminal in the directory of the focused or last focused terminal. `notify` anchors its toast to the window that runs it; `sottomanoctl notify --help` lists the flags, and `--json` takes the whole toast as JSON. A toast sent with `--tag` replaces the earlier toast of the same program with that tag, so `--progress` can count up in one toast, and `close --tag` withdraws it. A toast that `--choice print` waits on closes when the waiting `sottomanoctl` exits, and `--reply` adds a reply field whose text prints after a `reply` line. `--category` names what happened, such as `x-agent.finished`, so the toast plays that category's sound (see [Toast sounds by category](#toast-sounds-by-category)); `--sound`, `--sound-file` and `--silent` override it for one toast.

`quiet` sets the quiet mode the Do not disturb switch sets: `on` and `off` last until the next edge of the quiet hours schedule, or for `--for` or `--until`; `hold` stays quiet while its command runs, until the last hold ends; `schedule` drops manual changes; and `status` prints the state, with `--follow` printing each change. While quiet, toasts wait and show when quiet ends, except one that `--choice print` waits on: it closes at once, so an agent asking for approval falls back to its own prompt. All of these talk to the bar on the session bus as `work.sottomano`, so `busctl --user monitor work.sottomano` shows every call. Notifications and shell reports sent from a remote login, such as an SSH session (logind marks it `Remote=yes`), show no toast: an agent left running over SSH does not leave toasts waiting on the desktop. A remote login cannot change quiet mode either; `quiet status` still works.

`appearance` sets the color scheme the dark mode switch sets: `dark`, `light` and `toggle` switch it, and with auto-switch on the choice holds until the next sunrise or sunset; `auto on` and `auto off` turn switching at sunrise and sunset on or off, and `auto on` applies the scheme for the current time of day at once; `status` prints the scheme, whether it auto-switches and when it switches next, with `--follow` and `--json` as for `quiet status`. A remote login can read the status but not change the scheme.

## Secrets

A few widgets need an API key or password. Each one is optional, and the
widgets that need a missing one stay hidden. The `[secrets]` table names the
file that holds each one; a relative path resolves against `~/.config`:

```toml
[secrets]
caldav_password = "/run/agenix/caldav-password"
gh_auth_token = "sottomano/gh-auth-token"
```

`sottomano secrets` lists every key, what it enables and whether its file is
present. The bar reads the table at startup, so restart it after changing a
path. With home-manager, set `services.sottomano.settings.secrets` to the paths
of your agenix or sops-nix secrets.
