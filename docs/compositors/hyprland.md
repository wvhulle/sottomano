# Hyprland

Needs [Hyprland](https://hypr.land) 0.56 or newer with a Lua config
(`hyprland.lua`).

## Start with the session

Hyprland does not start `graphical-session.target`, which the
[user service](../session.md) waits for. Start a target bound to it from your
Lua config:

```lua
hl.on("hyprland.start", function()
    hl.exec_cmd("dbus-update-activation-environment --systemd WAYLAND_DISPLAY HYPRLAND_INSTANCE_SIGNATURE XDG_CURRENT_DESKTOP && systemctl --user start hyprland-session.target")
end)
```

with `~/.config/systemd/user/hyprland-session.target`:

```ini
[Unit]
BindsTo=graphical-session.target
Wants=graphical-session.target
After=graphical-session-pre.target
```

## Window styling rules

The window styling group writes `~/.config/sottomano/hyprland.lua`. Load it at
the end of your `hyprland.lua`:

```bash
sottomano include-snippet hyprland >> ~/.config/hypr/hyprland.lua
```

The home-manager module does this when
`wayland.windowManager.hyprland.configType` is `"lua"`.

The same file binds Super+Ctrl+Space to the menu letters, which stay up while
Super+Ctrl is held.

## What Hyprland does not offer

- The overview comes from the [hyprexpo](https://github.com/sandwichfarm/hyprexpo)
  plugin. Pressing the active workspace or the gamepad overview button asks it
  to toggle; without the plugin loaded, Hyprland rejects the request.
- Workspaces cannot be reordered: dragging one in the bar reports that the
  compositor has no equivalent. Dragging a window onto another workspace moves
  it, but windows have no columns to reorder within a workspace.
