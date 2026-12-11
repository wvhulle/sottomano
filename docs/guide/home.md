# Home

Top panel, right. It needs `server_url` under `[panel_menus.home.home_assistant]` and `secrets.home_assistant_token` pointing at a Home Assistant long-lived access token; until both are set, the Home Assistant group says which is missing. It lists the entities that carry the label named by `label` (default `sottomano`); tag or untag an entity in Home Assistant and the menu follows.

## Area

One group per Home Assistant area, plus a No area group for labelled entities that have no area themselves or through their device. An entity shows the icon set on it in Home Assistant when the shell has a matching one, and otherwise the icon of its kind.

| Indicator | Press | Popup |
|---|---|---|
| Light | switch: turn on or off; with brightness, a slider, right press turns on or off | entity |
| Fan | switch: turn on or off; with speed, a slider, right press turns on or off | entity |
| Cover | switch: open or close; with position, a slider, right press opens or closes | entity |
| Climate | target temperature slider | entity |
| Media player | volume slider, right press turns on or off | entity |
| Number | value slider | entity |
| Switch, automation | switch: turn on or off | entity |
| Scene, script, button | activate, run or press | entity |
| Sensor and other entities | | entity |

## Home Assistant

Shown in place of the areas while no labelled entity is listed, with the missing setup or the connection failure in its popup.

| Indicator | Press | Popup |
|---|---|---|
| Home Assistant | | setup, server, label and connection |
