# Home

Top panel, right. It needs `server_url` under `[panel_menus.home.home_assistant]` and `secrets.home_assistant_token` pointing at a Home Assistant long-lived access token; until both are set, the Home Assistant group says which is missing. It lists the entities that carry the label named by `label` (default `sottomano`); tag or untag an entity in Home Assistant and the menu follows.

## Home area

One group per Home Assistant area, plus a No area group for labelled entities that have no area themselves or through their device. An entity shows the icon set on it in Home Assistant when the shell has a matching one, and otherwise the icon of its kind. Lights with brightness, fans with speed, covers with a position, climate targets, media player volumes and numbers get a slider. Right-click on the slider of a light, fan or media player turns it on or off, and on that of a cover opens or closes it.

<!-- indicators:Home area:start -->

| Indicator | Press | Popup |
|---|---|---|
| Each entity | turn on / turn off / open / close / enable the automation / disable the automation / activate the scene / run the script / press the button; scroll: change the level | Entity |

<!-- indicators:Home area:end -->

## Home Assistant

Shown in place of the areas while no labelled entity is listed, with the missing setup or the connection failure in its popup.

