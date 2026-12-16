# niri

Use [niri](https://github.com/YaLTeR/niri) 26.04 or newer. Everything the bar
offers works on niri.

## Start with the session

niri's `niri-session` starts `graphical-session.target`, which starts the
sottomano user service from [the session page](../session.md).
Give niri at least the bar's
[CPU weight](../installation/companion-programs.md#niri-cpu-weight).

## Window styling rules

The window styling group writes `~/.config/sottomano/niri.kdl`. Include it in
`~/.config/niri/config.kdl`:

```bash
sottomano include-snippet niri >> ~/.config/niri/config.kdl
```

The home-manager module does this when `services.niri.enable` is set.

The same file binds the menu letters. On a niri that accepts modifier-only
press and release binds (the main branch after 26.04), holding Super+Ctrl shows
them, or with `group_menus.hint_trigger = "tap"` tapping it does. On niri 26.04
Super+Ctrl+Space shows them.

Switch-heat borders match windows by label. Window labels come from
[niri PR #3414](https://github.com/niri-wm/niri/pull/3414), which the
[wvhulle/niri fork](https://github.com/wvhulle/niri) carries. On upstream niri
the Switch heat row is absent.
