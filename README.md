<img src="https://codeberg.org/wvhulle/sottomano/raw/branch/main/logo.svg" width="96" alt="sottomano logo">

# Sottomano

*Sottomano* is Italian for "at hand". It is a desktop shell for people who care
how their Linux desktop works underneath and want to stay in control of it.

- **Menus, not a search box.** The shell is built stubbornly around old-school
  menus. Each menu groups related indicators, so what you need is easy to find.
- **Pin what you always want to see.** Any group or single indicator moves from
  its menu onto the panel and back.
- **Lazy and fast.** A reading is only fetched while it is on screen or can
  raise an alert. The shell stays responsive with more than 200 indicators, in
  about 70 groups across 14 menus.
- **Every reading explains itself.** Its hover card shows where the value comes
  from, how fresh it is and what each mouse button does.
- **Made for niri.** niri's simple geometric workflow fits the shell best;
  Hyprland and sway are supported too.
- **Integrates with your apps.** Shell hooks and terminal emulators report the
  command and directory of each terminal, and a Firefox extension reports each
  window's page, so the window list groups and labels them.
- **Does not replace everything.** It is its own notification daemon. Bring
  your own overlay app launcher, login screen and lock screen.
- **Secrets as file paths.** Secrets are read from paths on disk, which fits
  agenix and keeps them shareable in a git repository; other ways are
  supported.
- **Follows established conventions.** D-Bus for talking to the rest of the
  desktop, and the Elm model for the interface, through iced.
- **Used daily.** It has been the author's daily driver for almost a year, with
  bugs fixed daily.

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

Those cover more of the desktop. Sottomano leaves the launcher and the lock
screen to others and goes deeper on menus of readings.

## Tour

Every menu is in the [guide](https://sottomano.work/guide/), with recordings
that use fixtures, so the numbers are made up.

## History

Sottomano started as a waybar configuration, was rewritten in QML, which turned
out messy and inefficient, and then in Rust with iced, which is quite
efficient.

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
