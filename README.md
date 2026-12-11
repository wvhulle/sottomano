<img src="https://codeberg.org/wvhulle/sottomano/raw/branch/main/logo.svg" width="96" alt="sottomano logo">

# Sottomano

*Sottomano* is Italian for "at hand". It is a desktop shell for niri, sway and
Hyprland: two panels, a workspace sidebar and notification toasts.

- **Indicators for people who live in Linux, NixOS and the terminal.** CPU
  clock and cache per chiplet, btrfs compression and snapshots, the systemd boot
  timeline and failed units, coredumps and OOM kills from the journal, local CI
  runs, Tailscale exit nodes and policy, a dozen kinds of virtual machines and
  containers, AI usage budgets, and the Nix package and process tree behind
  each window.
- **Every reading explains itself.** Its hover card shows where the value comes
  from, how fresh it is and what each mouse button does.
- **Pin anything.** Any group or single indicator moves from its menu onto the
  panel and back.
- **Read in-process.** One Rust binary receives readings as streams from
  compositor IPC, D-Bus, PipeWire and native libraries.
- **Built around the terminal.** Terminals are grouped by working directory,
  toasts sit on the window that sent them, and `sottomanoctl` drives the shell
  from scripts and coding agents.

## Compared with similar shells

As their own documentation describes them in December 2026.

| | Kind | Compositor | Built with | Third-party widgets | Lock screen |
|---|---|---|---|---|---|
| Sottomano | panels, sidebar and toasts | niri, sway, Hyprland | Rust, iced | no | no, asks logind |
| [Noctalia](https://github.com/noctalia-dev/noctalia) | shell with launcher, dock and wallpapers | niri, Hyprland, sway, labwc and others | its own renderer on Wayland and OpenGL ES | plugins | yes |
| [DankMaterialShell](https://github.com/AvengeMedia/DankMaterialShell) | shell with launcher and settings | niri, Hyprland, sway, labwc and others | Quickshell (QML) and Go | plugins | yes |
| [Omarchy](https://omarchy.org) | Arch Linux setup | Hyprland | a preconfigured, themed set of programs | those programs' own | yes |
| [COSMIC](https://system76.com/cosmic) | desktop environment | its own | Rust, libcosmic on iced | applets | yes |
| [KDE Plasma](https://kde.org/plasma-desktop/) | desktop environment | its own | Qt, QML | widgets | yes |

Those cover more of the desktop. Sottomano covers less and goes deeper on what
a panel can read and explain: the list above.

## Tour

### Weather: Conditions

<img src="https://sottomano.work/recordings/weather_conditions.webp" srcset="https://sottomano.work/recordings/weather_conditions.webp 2x" alt="Hovering the temperature in the weather group">

### Tailscale: Exit node

<img src="https://sottomano.work/recordings/tailnet_exit_node.webp" srcset="https://sottomano.work/recordings/tailnet_exit_node.webp 2x" alt="Opening the Tailscale group from the Network menu and hovering an exit node">

### Dictation: Speech model

<img src="https://sottomano.work/recordings/voice_dictation_model.webp" srcset="https://sottomano.work/recordings/voice_dictation_model.webp 2x" alt="Opening the dictation group from the Media menu and hovering the speech model">

### Toast: Next to its window

<img src="https://sottomano.work/recordings/toast_window_anchored.webp" srcset="https://sottomano.work/recordings/toast_window_anchored.webp 2x" alt="A build toast placed in the corner of the terminal that sent it">

Every menu is in the [guide](https://sottomano.work/guide/). The recordings use
fixtures, so the numbers are made up.

## Built on

- [iced](https://iced.rs), through a [fork](https://github.com/wvhulle/iced)
  that carries a small rendering patch.
- Wayland layer surfaces from `iced_exwlshell` in waycrate's
  [exwlshelleventloop](https://github.com/waycrate/exwlshelleventloop), through
  a [fork](https://github.com/wvhulle/exwlshelleventloop) with the patches the
  shell needs until they land upstream.
- [niri-ipc](https://github.com/YaLTeR/niri) and
  [swayipc-types](https://github.com/jaycefayne/swayipc-rs) for compositor IPC,
  [zbus](https://z-galaxy.github.io/zbus/) for D-Bus services, PipeWire for audio,
  and a CLI only where nothing else is available.

## Get started

- Try it from a checkout: `cargo r` inside `nix develop`.
- Install it with the home-manager and NixOS modules:
  [installation](https://sottomano.work/installation/).
- Configure it with one TOML file whose complete default the shell prints:
  [configuration](https://sottomano.work/configuration.html).
- Work on it: [development](https://sottomano.work/development.html) and
  [style](https://sottomano.work/style.html).
