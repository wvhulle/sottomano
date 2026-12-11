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

Switch-heat borders match windows by tag, which only the
[wvhulle/niri fork](https://github.com/wvhulle/niri) supports. On upstream niri
the Switch heat row is absent.
