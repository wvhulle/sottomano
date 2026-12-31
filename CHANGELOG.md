# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.4.0](https://codeberg.org/wvhulle/sottomano/compare/v0.3.0...v0.4.0) - 2026-12-31

### Added

- move new Firefox tabs into their own windows on request
- open, reopen and time Firefox windows through the extension
- notification toasts for downloads and retries in firefox

### Changed

- [**breaking**] rename the panel-proxy crate to bus-contract

### Documentation

- clean up version numbers

### Fixed

- tint the screen edge shadow with the darker palette colour in every theme

### Other

- use old filled background style for toasts

## [0.3.0](https://codeberg.org/wvhulle/sottomano/compare/v0.2.2...v0.3.0) - 2026-12-28

### Added

- center center zones
- partial hide of panels
- unfold the sidebar horizontally when scroll
- support mod+enter on foot and ghostty in same cwd
- missing command notification
- [**breaking**] intuitive config names, unit-carrying values and configurable limits
- green marks indicators that just recovered
- notification toast when copying
- pin app launchers like other indicators
- momentum for touchpad swipes
- show collections steam

### Changed

- drive surface transitions from widgets with the iced transition backport
- keep colours and bells at their own node level
- build menu rows of open groups only
- hold the network menu's indicators in indexed node maps
- hold the session power and home menus' indicators in indexed node maps
- hold the applications menu's indicators in indexed node maps
- hold the settings menu's indicators in indexed node maps
- hold the session menu's indicators in indexed node maps
- hold the hardware menu's groups in an indexed map
- indicators hold their own keyless pin and bell state
- hold the session power menu's action families as groups in its map
- hold the media menu's players and groups in one map
- index the applications menu's categories and share the shell's readings with updates
- hold the display menu's groups in one map and its dark mode control on the menu
- hold the gaming menu's controllers, games and collections as groups in its map
- hold the session menu's groups in one map and its idle chain and tray host on the menu
- hold the agenda menu's groups in one map and its quiet schedule and focus tracker on the menu
- hold the settings menu's groups in one map and its values in one settings struct on the menu
- index zones and panel menus by menu key and share the menus' drawing and card lookup
- look up headline cards by typed node target instead of comparing titles
- address indicators by their group's typed key instead of searching for their name
- address every menu, group and indicator by a typed path
- keep the shell settings at the root of the panel menus
- keep dark mode and the location at the root of the panel menus
- keep quiet hours, the focus session, the idle chain and the tray at the root of the panel menus
- keep the gaming readings, the audio session and app launches at the root of the panel menus
- hold each zone's menus in a map
- make the menu appearance group an ordinary group of the Settings menu
- make the menu behaviour and menu bar groups ordinary groups of the Settings menu
- make the top and bottom bars nodes that hold their zones
- [**breaking**] start every node path at the bar

### Fixed

- separate theme from overrides
- remove ugly white shadow in light mode
- reset of cwd in kitty new window
- dont kill apps on kill bar, use consistent command spawning
- switching a bell takes effect at once
- dont move windows on reveal sidebar

## [0.2.2](https://codeberg.org/wvhulle/sottomano/compare/v0.2.1...v0.2.2) - 2026-12-22

### Build

- make libvirt-domains an opt-in feature
- align the flake package with nixpkgs packaging

### Changed

- move controller domain logic and the diagram crate to gamepad-steer
- drop hand-kept variant lists
- render gamepad-steer's typed controller properties and drop the link decisions

### Fixed

- hover menus no longer close while the pointer is on them
- make overlays over panel menus slightly larger
- queue for the control bus name instead of failing the notification server when another sottomano holds it
- formatting alert table

## [0.2.1](https://codeberg.org/wvhulle/sottomano/compare/v0.2.0...v0.2.1) - 2026-12-20

### Changed

- remove unnecessary engagement handling

### Fixed

- icons and tooltip anchor on same height

## [0.2.0](https://codeberg.org/wvhulle/sottomano/releases/tag/v0.2.0) - 2026-12-20

### Added

- flat line segments instead of dots for workspace windows
- Steam Controller (2026) in the gamepad groups, through the kernel or Steam Input
- winnow parsers for Steam client files and logs
- pair Steam Controllers through Steam's slot table and controller log, show radio signal and firmware updates
- gaming menu with the controllers and Steam's running game, downloads and library
- relative idle chain with editable hibernate delay, and a shared duration timeline
- idle stage rows show their own glyph, filled while armed and outlined when off
- Steam library lists one row per installed game with its size share, details card and Steam page, folders move to the headline card
- steam game icons
- proper single timeline
- direction of timeline
- memory menu collapses identical modules into one row per kit with total size, slots listed in its card
- ast-grep rule forbids middle-dot separators; timeline measures, rain sources, chiplet temperatures, crash PID and focus totals render as their own columns and rows
- Hyprland and sway get the panel edge shadows that niri draws
- toasts find their window through the sender's process ancestry on every compositor
- optional horizontal overscroll
- *(lyrics)* show five upcoming lines
- *(ast-grep)* single-letter-lifetime rule asks for lifetimes named after the borrowed owner
- make cwd in window list different style
- [**breaking**] read secret paths from sottomano.toml and replace NixOS user lists with groups
- *(weather)* show which source placed the location and situo's real update cadence
- *(location)* a Location group with place, estimate, radio and update indicators
- *(group-menus)* show groups without indicators dimmed with an empty-set caret
- *(snapshots)* tell an absent source apart from one still loading
- *(clock)* force the local time onto the panel from the config
- *(gaming)* give each installed Steam game its own group with ProtonDB and PCGamingWiki links
- render chevron and icon on different sides
- *(menu-bar)* turn the window menu bar and inline top menus on by default
- *(recordings)* show real use in the tour recordings
- split window list into panel pills in disconnected mode
- configurable edge shadow at runtime
- show definition list capability
- [**breaking**] storage menu with model-titled drives and MTP devices
- *(window-list)* audio-reactive waveform under audible window buttons
- separate menu and tooltip popups with their own appearance settings
- event notifications with per-group theme sounds
- *(notifications)* anchor toasts to the terminal window hosting a hinted shell
- *(notifications)* anchor unhinted toasts to the terminal window hosting the sender's shell
- start the home-manager unit with wayland.systemd.target
- add a Good severity so a charging battery bubbles up in the success colour
- mark engaged panel handles by filling them instead of drawing lines
- mark playing media and active Steam downloads as good
- *(corredo)* [**breaking**] engaged looks for hovered menu rows, shared with panel buttons
- outline of gauges
- *(menus)* [**breaking**] floating glass preset; presets set the whole look and panel layout
- *(menus)* pins show their state and pinned groups stay in their menu
- *(menus)* alerts describe their limits from the rule that decides them
- *(surfaces)* a sourced section shows its refresh dial beside its title
- *(menus)* slow jobs and failed units state their limits; handle cards list their alerts
- *(menus)* watched alerts with bell toggles replace handle alerts
- *(menus)* bell is the only alert switch, mute from toasts, compact rows and cards
- *(surfaces)* [**breaking**] pin and alert glyphs on indicator toasts
- *(window-list)* [**breaking**] hover the window slot for its package card, drop the focus card
- *(shell-integration)* [**breaking**] shells report to the panel over D-Bus through sottomanoctl; per-app titles, groups, icons and terminal pairing move to the app-integration crate
- *(notifications)* typed work.sottomano.Notify1 with sottomanoctl notify, anchored by caller ancestry or window title, skippable while the window is focused
- *(switch-heat)* heated windows get a sottomano-heat-N tag over niri and Hyprland IPC and the rules file holds one border rule per heat level, so focus switches and title changes no longer rewrite the compositor rules; niri-ipc comes from the wvhulle/niri fork and Hyprland Lua is built as full_moon syntax trees
- *(notifications)* sottomanoctl notify takes --tag, --progress and --reply, and sottomanoctl close --tag withdraws tagged toasts; a toast awaiting --choice print closes when its sender leaves the bus, and a reply prints as `reply` plus its text
- *(quiet-hours)* sottomanoctl quiet on/off/hold/schedule/status drives quiet mode over a new work.sottomano.Quiet1 object; on and off last until the next schedule edge or for --for/--until, hold keeps quiet while its command runs, status --follow watches the published state, a remote login cannot change quiet mode, and while quiet a toast that --choice print waits on closes at once so the waiting agent falls back to its own prompt
- *(toasts)* clicking a toast or its Move here focuses the kitty window or wezterm pane whose shell sent it, not only the compositor window, so a toast from a background tab lands on that tab
- *(toast-sounds)* toasts sound by category. sottomanoctl notify takes --category, --sound, --sound-file and --silent; built-in x-agent.*, x-ci.* and x-auth.failed categories get distinct sounds, overridable per category in [notification_toasts.category_sounds]; categories parse into enum variants when config or hints are read; the sound theme, its inherited themes and every configured sound are resolved when the config loads and a missing one rejects the config instead of falling back; sottomano sounds lists themes, names and category sounds; the sottomano subcommands return typed errors
- *(appearance)* sottomanoctl appearance dark/light/toggle/auto/status drives the color scheme over a new work.sottomano.Appearance1 object; a manual switch holds until the next sun event like the menu switch, auto on applies the current solar scheme at once, status --follow and --json share quiet's status printer, and a remote login can only read the status
- *(home)* a Home menu lists the Home Assistant entities tagged with panel_menus.home.home_assistant.label, one group per area, with switches, scene and script presses and sliders for brightness, fan speed, cover position, target temperature, volume and numbers; a missing server_url or home_assistant_token shows in the Home Assistant hover card without a toast
- *(notifications)* [**breaking**] sottomanoctl notify takes one --body read according to -f/--format literal|html|markdown, replacing --text, --code and --quote; sottomanoctl renders the body to markup with pulldown-cmark before the D-Bus call, so WindowNotification carries a body string instead of sections, and toasts style the strong, em, code and heading tags Markdown produces
- *(workspaces)* the workspace hover card shows a captured thumbnail of each window below a one-line title, taken over ext-image-copy-capture on compositors whose foreign toplevel identifier is the window id (niri); leaving a workspace captures its windows and hovering one refreshes them, both into a per-window image cache pruned when windows close
- different icons for home-assistant entities
- *(hover-cards)* the title strip of a pinned hover card is slimmer and shares the recessed fill and edge of the gestures and alerts, and cards opening from the top panel flip their blocks so gestures sit next to the panel and the title furthest from it
- token quantity using newtype
- [**breaking**] icons at full opacity, pulsing while pending, question mark when missing
- show a missing key as unread instead of loading
- show idle inhibtor
- open and walk panel menus from the keyboard
- round menu hint badges and a tap-or-hold hint trigger
- [**breaking**] watch the session and system bus separately and show a lost connection instead of exiting
- [**breaking**] name the work.sottomano objects after their features
- ship D-Bus activation files that start the shell's user unit
- show the session and system bus connections in the Services menu
- list the bus daemons' journal warnings in the Message buses group
- add a Firefox extension that reports each window's page to the shell
- package the Firefox extension and label only reported Firefox windows by site
- show each Firefox window's page, captures and download progress
- support newest dbus api for notulist
- *(audio)* move PipeWire into sottomano-pipewire-session
- *(media)* show which apps capture the microphone, screen or camera
- *(media)* show apps that open a camera directly
- *(firefox)* match windows to their tabs by a title marker
- *(firefox)* show tab attention, unloading, share kind, zoom and reader view
- *(firefox)* reload a tab with a right press on its window button
- show lazaret's malware protection status in the services menu

### Build

- make build much faster without debug symbols
- release mode faster
- rely on nixpkgs for some dynamic libraries and fix bindgen crates always rebuilding
- the shell package no longer compiles showcase dependencies and skips unused check and test passes in its dependency build
- *(cargo)* drop the dependencies the crate split left unused
- link with wild
- allow non nix users to fetch icon sets for build
- use bundled sqlite

### CI

- supply aws-lc
- run the VM tests in Woodpecker after the checks
- open or update the release PR even when publishing fails

### Changed

- each compositor lives in its own crate behind a CompositorBackend trait
- general ast-grep rules scan every crate instead of a crate list
- self-drawn edge shadow uses iced's quad shadow instead of a hand-built erf gradient
- process stderr shows through OsStr::display instead of a hand-written escaper
- option-field, bool-field and single-letter-binding apply to every crate, and preposition-constructor also catches *_of
- format
- *(ast-grep)* option-field and bool-field exempt external-format mirrors, D-Bus proxies and trait-fixed signatures; rules match structurally instead of by regex
- *(ast-grep)* split rules per shape, name the offending item in each message, label it, and fix std::fs calls in async code with tokio::fs
- *(ast-grep)* owner rules exempt their owning methods instead of file lists; unbounded-fan-out drops its whitelist
- corredo, compositor model, compositor backends, toml-config, controller diagram and xtask model optional facts and flags as named enums, name lookups after what they return, and give bindings and lifetimes descriptive names
- desktop-sources model optional facts and flags as named enums produced where they are read, bound D-Bus fan-out with named in-flight limits, name lookups after what they return, and give bindings and lifetimes descriptive names
- widgets, shell, showcase and desktop-sinks model optional state and flags as named enums, name lookups after what they return, and give bindings and lifetimes descriptive names
- split Rust files over 400 lines into submodules along widget, protocol and test boundaries
- *(deps)* replace libc, socket2, form_urlencoded, sys-locale and fastrand with rustix, url, reqwest::Url, the shared env locale lookup and std RandomState
- *(deps)* move power regression persistence into desktop-sources and escape markup through corredo, dropping nalgebra and quick-xml from widgets
- *(deps)* parse and print configured durations with jiff and read the viewer zone from jiff, dropping humantime, humantime-serde and iana-time-zone
- *(deps)* drive idle-notify and virtual-pointer through wayland-client and wayland-protocols, dropping wayrs-client and wayrs-protocols
- *(deps)* parse CalDAV events and tasks with calcard like webcal feeds, dropping icalendar
- fix ast-grep warnings
- *(containers)* build VM and container listings from their snapshots
- *(network, weather)* build reachability, tailnet and weather listings from their snapshots
- *(systemd)* build systemd, journal and cgroup listings from their snapshots
- *(storage)* build storage and drive listings from their snapshots
- *(group-indicators)* keep panel-hidden indicators out with GroupIndicator::when_shown
- *(status-groups)* build clock, power, audio, display, location, upgrade, GPU and memory listings from their snapshots
- *(panels)* pin clock, notifications and tray in their menus and make session power a menu topic
- *(widgets)* group indicator group modules by panel menu
- *(config)* [**breaking**] nest group settings under panel_menus.<menu>.<group>
- *(menus)* let each panel menu own its groups
- *(hardware)* give each power, storage and drive indicator its own module
- *(hardware)* one module per compute, GPU and memory indicator
- *(agenda)* one module per agenda indicator
- *(network)* one module per network indicator
- *(display, media, gaming)* one module per indicator
- *(services, session)* one module per indicator
- put modules with submodules in mod.rs
- *(gaming)* split Steam client groups into downloads and games source groups
- *(settings)* merge Appearance and Behaviour into one Settings menu by surface
- *(settings)* build the launcher settings group in the settings menu
- remove empty string
- format
- maud toast bodies and declarative indicator notices
- name menu panels submenus and side cards
- place widget modules under the surface that shows them
- route indicator group messages inside each panel menu
- route the tray and appearance presets through panel menus
- group shell modules by the surface they drive
- rename crates and group the workspace folders by role
- split the widgets crate into sottomano-surfaces and sottomano-menus
- disable outlines in menus
- *(notifications)* let the toast layer own its preferences and dispatch
- make corner radius smaller of menus
- *(workspaces)* let the workspace switcher own its display state
- *(window-list)* let the window list own its row preferences
- *(windows)* hold terminal window pairings beside the compositor state
- *(app-launcher)* let the launcher own launch tracking and ranking
- *(display)* let the color temperature group adopt its service
- *(ai-usage)* pace spending by calendar time, without the working days
- *(quiet-schedule)* [**breaking**] remove the working days row and calendar.working_hours
- *(state-store)* [**breaking**] move from turso to diesel with a strict, consolidated schema
- [**breaking**] remove migrations crate
- *(toml-config)* [**breaking**] rename Severity::Low to Quiet
- *(surfaces)* [**breaking**] reduce IndicatorState to on/off/pending plus severity
- *(surfaces)* [**breaking**] rename IndicatorState to StatusLook and keep it on the face
- *(menus)* build status looks from a default and drop needless layers
- *(corredo)* [**breaking**] popovers publish regions from a data function
- *(surfaces)* [**breaking**] clip scrolled blur in the runtime, not a custom operation
- *(menus)* [**breaking**] presets as plain literals over a flat frame style; floating glass hides the screen edge shadow
- *(menus)* [**breaking**] call the toast layer the notification layer; floating glass at 0.3 for panels and notifications
- *(menus)* [**breaking**] panel nodes exist while visible and own their sources, alerts and views
- *(menus)* group and row nodes own their sources
- *(menus)* [**breaking**] draw each node from its own alerts, never from its children
- *(menus)* [**breaking**] menu handles compute their alerts from their own readings
- *(menus)* [**breaking**] keep every group's panel expansion in GroupMenuState
- *(menus)* [**breaking**] one cascade state, keyed by NodeKey, for every popup menu
- *(menus)* [**breaking**] hover targets name nodes by NodeKey
- *(menus)* window menu bar, launcher and session power are menu nodes
- *(menus)* node-level source declarations next to the demand levels
- *(menus)* [**breaking**] group and row nodes declare their own sources
- *(menus)* [**breaking**] hover cards declare their fetches as card-node sources
- *(menus)* [**breaking**] panel items come only from user pins and config
- *(menus)* menu handles keep only machine-protecting alerts
- *(menus)* [**breaking**] groups return their rows as a plain list
- *(menus)* one toast declaration shared by rows and handle alerts
- *(surfaces)* [**breaking**] hover cards keep gestures apart from their data
- *(menus)* [**breaking**] card sections are nodes that run the source they show
- [**breaking**] every gesture is defined once and its card line derived from it
- *(menus)* temperature and drive alerts state their limits from their rules
- *(menus)* focus, context switch and pollen alerts state their limits
- *(menus)* connectivity and metadata room are level rules on ordered states
- RAM filling fast is a Below rule on the time until full
- *(menus)* single-use modules live next to their only user
- rain, firmware and quota pace alerts state their limits
- *(menus)* PanelNode is one object-safe trait; the walk lives in the shell
- *(menus)* hardware groups and rows are topic nodes, one file per row
- *(menus)* storage groups and rows are topic nodes
- *(menus)* network groups and rows are topic nodes
- *(menus)* agenda groups and rows are topic nodes
- *(menus)* media groups and rows are topic nodes
- *(menus)* gaming groups and rows are topic nodes
- *(menus)* display groups and rows are topic nodes
- *(menus)* virtualization groups and rows are topic nodes
- *(menus)* typed level traits over PanelNode with erased adapters
- implement PanelNode trait for all levels
- *(menus)* typed buses arrive by message into node state
- *(readings)* [**breaking**] sources are TryStreams of the snapshot they show
- *(menus)* HoverCarded trait for cards, fewer layers between sources and nodes
- clippy cleanup after the card and source refactors
- *(cards)* [**breaking**] infallible HoverCard, producers decide which sections exist
- *(cards)* [**breaking**] CardedNode subtrait on rows, lookups return Option<HoverCard>
- *(cards)* rows with own-state cards implement CardedNode
- *(cards)* rows whose input carries their card data implement CardedNode
- *(cards)* settings switch and slider rows implement CardedNode
- *(cards)* transport controls and the llama server switch implement CardedNode
- *(cards)* gamma, channel volume and backlight rows build their own cards
- *(cards)* model ranking rows build their own cards
- *(cards)* the playing track builds its own card
- *(cards)* pause blockers and stage timers build their own cards
- *(cards)* the controller discovery failure row builds its own card
- *(cards)* Steam tool rows build their own cards
- *(cards)* tray item rows build their own cards
- *(cards)* the llama served model row builds its own card
- *(cards)* styling rows and Steam download entries own their cards
- *(menus)* split files the card work pushed past 400 lines
- *(menus)* [**breaking**] placement is a view argument; node input becomes FromParent
- *(menus)* [**breaking**] rows read their group's state instead of caching it
- *(menus)* [**breaking**] one section per source, titled by the source name
- *(menus)* pause blockers only in idle slider cards; helpers return one section by name
- *(surfaces)* [**breaking**] sections as plain data with a source or shell badge
- [**breaking**] split menus into zone crates for faster rebuilds
- *(hover-cards)* drop Gestures and Alerts headings from the attached panel
- *(zones)* zones no longer depend on each other
- *(top-center)* source lookup offsets use situo's geodesic distance
- resolve field-accessor, for-prefix and passthrough rule findings
- fix ast-grep errors
- *(app-integration)* Firefox favicon lookup, program brand icons and group icon placement move into app-integration
- *(ctl)* subcommands live under commands/, and the default toast target is ToastWindowTarget::SenderWindow instead of WindowLocator::CallerAncestry
- *(errors)* every Result carries a typed error. sottomanoctl, the tooling binaries, niri's event subscription and the state store migrations return error enums, slider write failures are logged where they happen, and the dyn-error ast-grep rule bans dyn Error
- *(runtime-tools)* one list, sottomano/runtime-tools.toml, names each command the widgets run with its Nix, apt and dnf package; the Nix wrapper PATH and the Ubuntu and Fedora setup install lines are built from it (fontconfig, tailscale and umbra were missing from setup; openssl, which nothing runs, leaves the wrapper PATH), and sottomano runtime-tools [--missing] reports which commands are on PATH
- *(nix)* the modules stop configuring programs sottomano does not own; windowAgents.kitty, virtualMachines.qmpSocket, autoBrightness, the niri CPU weight drop-in and the fwupd/UPower/power-profiles-daemon defaults are gone, each removed option points at the new companion programs page, which gives the kitty, QEMU_OPTS, niri, service and clight settings as plain files and as Nix
- *(nix)* Rust owns the contracts the home module restated. sottomano include-snippet <compositor> and sottomano user-unit generate the compositor include and the user service (with RestartPreventExitStatus from the migration exit code), the package ships both and the module links them; the compositor list comes from a compositors cargo feature group; the base16 to palette mapping moves into theme.base16 = { dark, light }, read at config load and switched with the color scheme, replacing the module's per-mode palette TOML and umbra.enable; the secretFiles removal shims are gone
- *(system-files)* sottomano system-files <feature> emits the udev rules, polkit rules, systemd units, tmpfiles, modules-load.d and sysctl.d files from the Rust constants they depend on, and both the NixOS module and sottomano setup install those instead of their own copies; setup's RAPL and X3D rules matched with = and never applied, and it now removes the files earlier versions wrote; sottomano hibernate-delay write replaces the nushell writer and enforces fixed bounds, so hibernateDelayRange is removed; the secret memory helper runs from PATH instead of a NixOS wrapper path
- LuaValue names its boolean states as True and False instead of carrying a bare bool, and the Home menu card is read from its pub home_assistant_group field instead of a forwarding HomeMenu::card method; cargo fmt formats the notify flags, workspace slot and window notifier sources
- *(compositors)* [**breaking**] the shell is generic over one statically dispatched CompositorBackend, picked once from the session variable through a CompositorBackendConsumer, instead of CompositorKind matching a private enum in every method and free functions re-detecting the compositor on each call; menus, toasts, the app launcher and session actions send CompositorRequest up to the shell, the shell renders the compositor rules the styling group asks for, the compositor event stream runs as a boot task, window pairing runs as a state machine the shell drives from compositor updates, and the shell feeds the compositor version, window pids and notification window hints to the readers that used to query the compositor; without a compositor session the shell exits instead of starting with a toast
- virtualization rows read group readings by reference
- network adapter rows read group discovery by reference
- hardware, storage and container rows read group readings by reference
- storage menu owns block discovery for its groups
- hardware menu owns host hardware for its groups
- network menu owns gateway readings for its adapters
- panel menus own the location fix for agenda groups and dark mode
- gamepad links read network discovery and kernel errors from the network menu
- [**breaking**] read gamepads from gamepad-steer over D-Bus
- [**breaking**] share one connection per message bus
- call the subscribe futures directly instead of through subscribed
- read logind, power profiles, hostname1 and gamma relay through cached proxies
- follow systemd units and the KDE MTP daemon through proxy signals and property streams
- idiomatic parsing of groups
- keep per-stage idle values in an IdleStages table instead of looping over IdleAction::ALL
- follow situo and notulist clients that own their wire knowledge
- keep Firefox release and Developer Edition apart by app id
- format the IdleStages and stored-name conversion code
- format the Firefox extension code
- remove rule
- decode journal records with serde_with
- *(firefox)* one tab type from the extension to the window button
- *(firefox)* require the current extension's full tab report
- [**breaking**] leave dictation sounds to notulist and drop the dictation toasts
- one ProcessId and UserId wrapping rustix's Pid and Uid
- typed compositor WindowId and WorkspaceId
- typed notification ids; shell toasts keyed by what they show
- menu items keyed by protocol ids, carrying their activation
- typed PipeWire, terminal and service ids; no icon catalog counter
- [**breaking**] split sottomano-ctl into sottomano-panel-proxy and sottomano-system-ids
- use crate for udev and procfs
- read device sysfs through udev
- format desktop-runtime.nix with nixfmt

### Documentation

- update description of menus and groups
- fix clipped shadow and add opaque panel
- fix lychee error
- the README opens with what sets the shell apart and a comparison table with Noctalia, DankMaterialShell, Omarchy, COSMIC and KDE Plasma; pages lose their self-describing intros, captions that repeat a recording, and facts stated twice; architecture and style name the crates that exist now, and the test instructions name the widget scenes package

### Fixed

- crash loop in hyprland
- show Hyprland named workspaces keyed by address, round vector icon rasters independently of position
- steam virtual slot fixture keeps its line breaks
- panel hover targets span their slot's label and edge line so popup notches start past the edge line
- shrink the sidebar to fit
- self-drawn edge shadow sits on the bottom layer so the wallpaper no longer covers it
- the upcoming events row shows only the start time and its hover card drops the calendar column so the menu fits narrow screens
- windows on Hyprland and Sway are ordered and previewed by their screen position
- self-drawn edge shadow follows niri's gaussian falloff instead of a flat band behind the panel
- *(hyprland)* keep focus colour on heated window borders
- *(lyrics)* restore three upcoming lines after a benchmark value was committed by accident
- *(menus)* draw the session menu as a cascading menu and stop menus fading while typing
- *(panels)* lay out framed content inside the outline so grouped window lists stop covering it
- aws-lc build
- invisible ungrouped firefox window list item
- *(ast-grep)* single-letter rules ignore lifetimes
- *(ast-grep)* rules that exempt mod tests also skip *_tests.rs files
- make the power menu more intuitive
- use systems openssl
- build the devshell from the crane dependency derivation and keep the link-local probe test independent of /sys
- *(weather)* keep the location card live across situo daemon restarts and upgrades
- *(power)* re-read the active profile uncached so the slider ghost follows confirmations
- *(dbus)* build every property proxy uncached and forbid cached ones with an ast-grep rule
- showcase generation
- too many file descriptors open
- make showcase rendered videos slower
- remove spacing sidebar rows
- making the recordings slower
- *(popovers)* align leftward submenu labels with item labels
- *(db-migrations)* refuse a state store whose schema is newer than this build
- *(gaming)* show the Steam download rate in bytes and only while downloading
- dont clip the force pin label
- switch to nu from bash
- forced cache invalidation for docs site when videos change
- align left events and tasks
- make the formatting of connected mode similar to disconnected mode
- merge wireguard into vpn group
- drop shadow by niri should be harder
- make timeout longer for notifications
- uniform drag target
- reorder slots on midpoint crossing
- draw outline of disabled slider
- *(reorderable-list)* aim the focus highlight at resting slots and start slides on the next frame
- *(panel-slot)* overlay the tick band and indicator line on the label instead of reserving rows
- ring toast sounds only once the card is shown and settled
- wallpaper daemon drawing over shadow
- *(nixos)* make the tailnet policy token readable by its group
- dont go to standby when connected to main circuit
- *(session-power)* reset the session menu when the open menu changes
- *(state-store)* refuse to start when a migration fails
- *(home-manager)* stop restarting on a failed migration or a crash loop
- highlight top-menu items as well
- make the gauges a bit thicker
- use proper filled targets
- hide empty groups by default
- make toasts more readable
- *(session-focus)* forget focus spans older than the loaded history
- *(menus)* count a row's alert once when its group is both coarse and shown
- *(menus)* pinned glyphs keep the row's pin colour
- *(menus)* a pinned group's header is highlighted only while its submenu is open
- *(menus)* pin glyphs take the row's label colour
- *(menus)* tray rows show their app icon in the icon column
- *(menus)* group headers take the emphasis their menu draws them with
- *(surfaces)* hover cards shrink to fit; each alert stands on its own
- no click on pinned
- *(menus)* an open menu starts its feeds; loading shows an hourglass
- *(menus)* rows get the menu focus through their group setting; remove leftovers
- umbra gets triggered by test
- improve layout of alerts and gestures
- split up large setting submenu
- *(menus)* hovering a pinned panel item starts its card feeds
- remove buggy tracing tally
- *(surfaces)* [**breaking**] pinned cards show their breadcrumb as a block of its own
- *(panel-nodes)* pinned panel items hold their widest width
- *(surfaces)* pinned group cards say the whole group is pinned
- *(corredo)* steady width text keeps its child's own width and resets when the child changes kind
- *(panel-nodes)* [**breaking**] panel figures get a stateless equal-digit width instead of a held widest width
- *(window-list)* [**breaking**] pair terminals by window counts and titles instead of title probes, hold unreported terminals back
- *(window-list)* a nushell window before its first prompt title reads as the idle shell
- *(shell-integration)* bash ignores its own prompt hook in the DEBUG trap, zsh computes durations without mathfunc, fish skips empty command lines, nu passes the exit code as text
- mute and pin buttons
- *(workspace-switcher)* window markers take their length from the window's width instead of shrinking to fit the label, and snap to whole pixels
- *(hover-cards)* section badges sit at the card's right inset with a gap after the title, bottom-aligned to the title, and vertical scrollers pass their minimum width on to their content
- *(workspace-switcher)* window markers keep one antialiased thickness under fractional scaling instead of snapping to 2 or 3 pixels, and sidebar labels and markers align to the right edge
- *(hover-cards)* section headings measure title and badge before stretching so the badge never overlaps the title, and gesture and alert panels wrap to the sections' width instead of widening the card
- *(switch-heat)* heated windows keep a border rule for every title they have shown, so switching back to an earlier title no longer flashes the neutral border until the rules reload
- *(notifications)* toasts and shell reports from a remote logind session (such as SSH) are dropped, so an agent left running over SSH no longer leaves toasts on the desktop; a dropped toast reports Closed so sottomanoctl notify --choice print returns at once
- *(quiet-hours)* a held quiet period reports no end time, and quiet status --follow prints a status only when it changed rather than once per property signal
- *(notifications)* sottomanoctl notify --choice print reads action, reply and close signals from one ordered stream, so a reply or button press is no longer lost to the close signal that follows it
- *(switch-heat)* sottomano probes niri for window tags with a no-op set-window-tags action and, on upstream niri, hides the Switch heat row, writes niri.kdl without match tag= rules and sends no tag requests, so upstream niri keeps parsing its config; the tag matcher exists only in the wvhulle/niri fork
- rounded corners in previous dont get clipped
- *(firmware-upgrades)* the firmware source asks fwupd directly instead of waiting for its bus name, so a D-Bus activated fwupd that exited while idle is started again rather than shown as not running
- normalise cpu usage by logical cores
- remove the 'steady' label and give proper per process growth stats
- inconsistent labeling of model proces
- use proper push / pull badge derived from source trait
- [**breaking**] stop the shell when the desktop D-Bus is lost
- clear ast-grep findings and most clippy pedantic findings
- toasts request their icons when they become visible, so known app icons no longer show the loading placeholder
- menu hint binds run the sottomanoctl beside the running shell
- horizontal arrows in menus follow the direction submenus open
- use the same style as panel menus for the session menu
- gate ha on network
- terminal open exits 1 when no shell takes the request
- recover sources from push events instead of retry delays
- connect to a bus whose daemon systemd does not manage
- install the Firefox extension by its id instead of a guessed AMO slug
- build the documentation site with fewer recordings
- [**breaking**] match switch-heat borders by niri window label
- contrast of colors in menus
- scroll on long press
- follow notulist's ChosenLanguage in the dictation fixture
- *(audio)* read node serials from the registry global, not info events
- clear ast-grep findings and type the ids in tests and fixtures
- missing icon in toasts
- lag in ram growth widget

### Miscellaneous

- *(deps)* drop dependencies no member code uses
- *(deps)* keep single-crate dependencies in their crate and share multi-crate ones through the workspace
- drop an unused dependency and pick up situo's manifest metadata
- make icu log noise go through logging
- *(lint)* forbid hand-rolled byte unit formatting
- *(ast-grep)* drop the hover-area convention rule and fix two findings
- *(ast-grep)* forbid Operation implementations
- must_use on group card and name lookups
- remove old files
- *(deps)* upgrade to zbus 6.6
- follow situo Location4 and notulist's shared session connection
- *(deps)* follow notulist-client to the chosen-language enum and the trimmed load errors
- *(deps)* follow notulist-client to the Listening phase, pass pace and FLEURS catalogue

### Other

- Revert "refactor(deps): drive idle-notify and virtual-pointer through wayland-client and wayland-protocols, dropping wayrs-client and wayrs-protocols"

This reverts commit 7029ed4f94923ff987dab74818da1a293cda3c29.
- allow private newtypes, reject public newtype fields
- reject raw integer ids, minted ids, id sentinels and raw id comparisons
- reject From<Option<_>> impls; match rules structurally
- reject anonymous tuple return types
- reject Option parameters
- reject interpolated tracing messages
- disallow raw pid and uid conversions outside ProcessId and UserId
- remove dbus activation

### Performance

- *(journal)* merge kernel message repeats where the journal is read
- *(http)* reuse one HTTP client per polling source
- *(indicators)* box the interaction a gesture performs
- *(session-focus)* build the long session toast only when the session is long
- *(menus)* build only the coarse alert groups for a menu handle

### Testing

- separate regression tests from docs demo recordings
- fix regression tests
- *(ui-regressions)* redraw on every scripted frame and refresh the snapshots
- remove useless tests
- *(menus)* two nodes declaring one source share its subscription
- lower severity of output monitor noise
- accept snapshot hashes after the icon changes

## [0.1.0](https://codeberg.org/wvhulle/sottomano/releases/tag/v0.1.0) - 2026-11-20

### Added

- top panel, bottom panel, optional workspace sidebar and notification toasts in one binary
- compositor support for niri, sway and Hyprland
- widget groups for compute, memory and board, weather, audio and media, wallpaper, windows and workspaces, idle and session, AI usage, network, virtualization and CI runs
- one TOML configuration file whose complete default the shell prints
- home-manager and NixOS modules
