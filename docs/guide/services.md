# Services

Bottom panel, right.

## Llama server

<!-- indicators:Llama server:start -->

| Indicator | Press | Popup |
|---|---|---|
| Each server | stop llama-server and free the memory its models hold / start llama-server; models load on their first request | Systemd unit activity |
| Loaded model |  | Llama server, Available models, Model, Model card, On Hugging Face |
| Generation rate |  | Throughput |
| Busy slots |  | Occupancy |
| Context fill |  | Slots |

<!-- indicators:Llama server:end -->

## CI runs

Runs of the Woodpecker and Forgejo runners on this computer.

<!-- indicators:CI runs:start -->

| Indicator | Press | Popup |
|---|---|---|
| Each run | right-click: Cancel run | Task |
| Each unreadable runner |  | Error |

<!-- indicators:CI runs:end -->

## Claude usage

Budget under `[panel_menus.services.claude_usage]`.

<!-- indicators:Claude usage:start -->

| Indicator | Press | Popup |
|---|---|---|
| Subscription windows |  | Subscription windows, Session window, Weekly window, Weekly model windows, Extra usage |
| Enterprise credit spend |  | Enterprise credit spend, Claude organization |
| API-priced spend |  | Spend today, Spend this week, Spend this month |
| 5-hour block spend |  | 5-hour block spend |
| Most used model |  | Claude Code models, Tokens |
| Most used model spend |  | Claude Code models |

<!-- indicators:Claude usage:end -->

## Copilot usage

Budget under `[panel_menus.services.copilot_usage]`.

<!-- indicators:Copilot usage:start -->

| Indicator | Press | Popup |
|---|---|---|
| Copilot quota |  | Copilot quota |
| Copilot free quota |  | Copilot free quota |
| Copilot CLI spend |  | Copilot CLI spend |
| Most used model |  | Copilot CLI spend, Tokens |
| Most used model spend |  | Copilot CLI spend |

<!-- indicators:Copilot usage:end -->

## OpenRouter credit

Budgets under `[panel_menus.services.openrouter_credit]`.

<!-- indicators:OpenRouter credit:start -->

| Indicator | Press | Popup |
|---|---|---|
| OpenRouter soft budget |  | Spend today, Spend this week, Spend this month |
| OpenRouter strict budget |  | OpenRouter strict budget, API key limits |
| Best models within price cap |  | Best models within price cap, Price Cap, Sources |
| Most used model |  | OpenRouter soft budget, Tokens |
| Most used model spend |  | OpenRouter soft budget |

<!-- indicators:OpenRouter credit:end -->

## Systemd

Thresholds under `[panel_menus.services.systemd]`. The toast of a failed unit has buttons to restart it and to open its journal.

<!-- indicators:Systemd:start -->

| Indicator | Press | Popup |
|---|---|---|
| Boot timeline |  | Boot timeline, After boot |
| Startup units |  | Slowest system units at boot, Slowest user units at login |
| Slow system jobs | open the journal in a terminal | Slow systemd jobs |
| Slow user jobs | open the journal in a terminal | Slow systemd jobs |
| Failed system units | open the journal in a terminal | Failed systemd units |
| Failed user units | open the journal in a terminal | Failed systemd units |
| Last shutdown | open the journal in a terminal | Last shutdown |

<!-- indicators:Systemd:end -->

## System journal

Errors of the whole system. Pressing the group opens the journal in a terminal.

<!-- indicators:System journal:start -->

| Indicator | Press | Popup |
|---|---|---|
| Kernel log | open the journal in a terminal | Kernel errors |
| Service errors | open the journal in a terminal | Service errors |
| Coredumps | open the journal in a terminal | Coredumps |
| OOM kills | open the journal in a terminal | OOM kills |

<!-- indicators:System journal:end -->

## User journal

Errors of your own services. Pressing the group opens the journal in a terminal.

<!-- indicators:User journal:start -->

| Indicator | Press | Popup |
|---|---|---|
| Service errors | open the journal in a terminal | Service errors |
| Coredumps | open the journal in a terminal | Coredumps |
| OOM kills | open the journal in a terminal | OOM kills |

<!-- indicators:User journal:end -->

## Malware protection

Shown while `lazaret --background` runs.

<!-- indicators:Malware protection:start -->

| Indicator | Press | Popup |
|---|---|---|
| Unresolved detections |  | Unresolved detections, Latest detection |
| Protection |  | Scanner daemon, On-access scanning, Reduced settings |
| Signature freshness |  | Signature database, Signature updater |
| Scan |  | Manual scan, Scheduled scan |

<!-- indicators:Malware protection:end -->

## Pending upgrades

<!-- indicators:Pending upgrades:start -->

| Indicator | Press | Popup |
|---|---|---|
| Available upgrades |  | Firmware upgrades |
| Firmware upgrades | run fwupdmgr update in a terminal | Firmware upgrades |

<!-- indicators:Pending upgrades:end -->

## Message buses

<!-- indicators:Message buses:start -->

| Indicator | Press | Popup |
|---|---|---|
| Session bus | connect to the bus again | Connection |
| System bus | connect to the bus again | Connection |
| Bus daemon warnings |  | Session bus daemon, System bus daemon |

<!-- indicators:Message buses:end -->
