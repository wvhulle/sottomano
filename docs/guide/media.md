# Media

Top panel, right.

<img src="https://sottomano.work/recordings/dark/tour_media.webp" srcset="https://sottomano.work/recordings/dark/tour_media.webp 2x" alt="Opening the Media menu, hovering the playing track, the microphone volume and the speech model">

## Player

One group per MPRIS player. Scrolling on the group seeks.

| Indicator | Press | Popup |
|---|---|---|
| Track | bring the player's window forward | metadata, playback and search links |
| Position | jump to that point | |
| Shuffle, Previous, Play or pause, Next, Stop | the matching control | |
| Quit | quit the player, after confirming | |
| Lyrics | | synced lines (`panel_menus.media.player.lyrics`) |

## Audio

Scrolling on the group changes the output volume. Every output and input device has its own indicator.

| Indicator | Press | Popup |
|---|---|---|
| Speaker volume | slider | |
| Microphone volume | slider | live level meter |
| Device name | radio: make it the default output or input, unless its port is unplugged | direction, node name and state |

## Capture

One indicator per app that records the microphone, the screen or a camera, whether it opens the camera through PipeWire or directly. A recording also marks the window of the app that owns it; a recorder started from a terminal is listed here but marks no window. A toast appears when an app starts sharing the screen or using the camera.

| Indicator | Press | Popup |
|---|---|---|
| App name | left: bring its window forward; right: mute or unmute its recording | what it captures, from which device, since when |

## Voice dictation

| Indicator | Press | Popup |
|---|---|---|
| Speech runtime | switch: load or unload the speech model and input method | inference runtime |
| Dictation | switch: start or stop listening | status |
| Speech model | | status and model |
| Pipeline | | current activity |
| Inference hardware | | devices |
| Runtime configuration | | settings |
