# Session

Bottom panel, right.

## Clipboard

Each copy raises a toast previewing the copied content, with buttons for where it can go; see [clipboard sharing](../configuration.md#clipboard). **Type** enters single-line text into the focused field through a virtual keyboard. Content a password manager marks secret is shown masked and can only be typed.

<!-- indicators:Clipboard:start -->

| Indicator | Press | Popup |
|---|---|---|
| Current | Show the copy toast | Clipboard |

<!-- indicators:Clipboard:end -->

## Idle

Each step counts from the previous enabled one: lock, screen off, standby, hibernate, power-down.

<!-- indicators:Idle:start -->

| Indicator | Press | Popup |
|---|---|---|
| Timeline |  | From last input |
| Lock | scroll: change the value | Schedule, Idle timers |
| Screen off | scroll: change the value | Schedule, Idle timers |
| Standby on mains | skip idle standby while on external power / let idle standby run on external power |  |
| Standby | scroll: change the value | Schedule, Sleep obstacles, Sleep state, Sleep, logind idle action, Idle timers |
| Hibernate | scroll: change the value | Schedule, Kernel, Sleep state, Sleep, Idle timers |
| System hibernate delay |  | Schedule, Kernel, Sleep state, Sleep, Idle timers |
| Hibernate delay not changed |  | Schedule, Kernel, Sleep state, Sleep, Idle timers |
| Power-down | scroll: change the value | Schedule, Power-down, Idle timers |
| Shutdown scheduled |  | Schedule, Power-down, Idle timers |

<!-- indicators:Idle:end -->

## Login session

<!-- indicators:Login session:start -->

| Indicator | Press | Popup |
|---|---|---|
| Kernel |  | Operating system |
| Seat |  | Hardware seat, Virtual console |
| Login |  | Session identity, Login screen, Login session, Session processes |
| Account |  | Session identity |
| Service manager |  | Session identity, Your systemd instance right now |
| Compositor |  | Session identity, Where apps connect to it |
| Desktop services |  | Session identity, Desktop startup progress |

<!-- indicators:Login session:end -->

## Tray

What a click does is set per item; see [tray clicks](../configuration.md#tray-clicks).

<!-- indicators:Tray:start -->

| Indicator | Press | Popup |
|---|---|---|
| Each tray item |  | Tray |

<!-- indicators:Tray:end -->
