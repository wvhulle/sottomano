# Media

Top panel, right.

## Media

One group per MPRIS player. Scrolling on the group seeks, and pressing its position bar jumps to that point. Lyrics are set up under `panel_menus.media.player.lyrics`.

<!-- indicators:Media:start -->

| Indicator | Press | Popup |
|---|---|---|
| Track | bring the player's window forward | Media player, Search |
| Lyrics |  | Lyrics |
| Position |  |  |
| Shuffle | shuffle the queue / play in order |  |
| Previous track | go to the previous track |  |
| Play or pause | play / pause |  |
| Next track | skip to the next track |  |
| Loop | loop the playlist / loop this track / stop looping |  |
| Stop | stop playback |  |
| Quit | quit the player / confirm quitting the player |  |

<!-- indicators:Media:end -->

## Audio

Scrolling on the group changes the output volume. Every output and input device has its own indicator; one whose port is unplugged cannot be made the default.

<!-- indicators:Audio:start -->

| Indicator | Press | Popup |
|---|---|---|
| Audio connection |  | Audio connection |
| Speaker volume | scroll: change the output volume | Audio connection |
| Microphone volume | scroll: change the input volume | Audio connection |
| Each output device | make it the default output | Audio connection |
| Each input device | make it the default input | Audio connection |

<!-- indicators:Audio:end -->

## Capture

One indicator per app that records the microphone, the screen or a camera, whether it opens the camera through PipeWire or directly. A recording also marks the window of the app that owns it; a recorder started from a terminal is listed here but marks no window. A toast appears when an app starts sharing the screen or using the camera.

<!-- indicators:Capture:start -->

| Indicator | Press | Popup |
|---|---|---|
| Each recording app | focus its window; right-click: mute or unmute its recording | Audio connection |

<!-- indicators:Capture:end -->

## Voice dictation

<!-- indicators:Voice dictation:start -->

| Indicator | Press | Popup |
|---|---|---|
| Dictation | start dictating at the cursor / cancel before the microphone opens / stop listening and finish the transcript / wait for the speech model to load | Dictation |
| Interface mismatch |  | Interface mismatch |
| Pipeline |  | Pipeline |
| Speech runtime | stop dictation, unload the speech model and free the GPU / load the speech model and the input method so dictation can start | Systemd unit activity, Speech model |
| Speech model |  | Speech model, On Hugging Face |
| Runtime configuration |  | Speech model |
| Inference hardware |  | Speech model |
| Typing output |  | Typing output |

<!-- indicators:Voice dictation:end -->
