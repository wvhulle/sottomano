# Development

Work inside the Nix devshell (`nix develop`), or without Nix after the
[from-source](installation/from-source.md) setup. How the crates fit together
is in [Architecture](architecture.md); the rules are in [Style](style.md).

## Building and checking

- `systemctl --user stop sottomano && cargo r` for a debug run in place of the
  installed bar. Stop the service first so the debug build takes over its D-Bus
  names.
- `cargo clippy --workspace --all-targets` before committing.
- `nix fmt`, or `treefmt` in the devshell, formats Rust and Nix.
- The devshell installs a pre-commit hook that runs treefmt and the ast-grep
  rules; CI runs the same hook.
- `cargo xtask update-config-docs` regenerates the full default config in
  `docs/configuration.md`.
- `nix build .#documentation-site` builds the site. It fills the indicator
  tables, the menus table and the icons into the pages of `docs/guide/` from the
  menus the shell draws; none of that is in the repository. `cargo guide-docs`
  writes only the filled pages, to `target/guide/`. A new group needs an
  `<!-- indicators:Title -->` line on its menu's page; a test names the missing
  one.

Version control is jj, not the `git` CLI.

## State database schema

The shell runs the Diesel migrations in `system-readings/migrations/` when it
starts. A schema or data change is a new migration; never edit one that has
shipped. In the devshell:

```bash
cd system-readings
diesel migration generate what_changes
diesel --database-url /tmp/sottomano-schema.db migration run
```

The last command regenerates the table schema and applies the patch that widens
the 64-bit columns; update the patch when those lines move. Tables are `STRICT`
with no nullable columns, which a test checks.

## Debugging with comet

`cargo r --features devtools` attaches iced's devtools, and
`--features time-travel` adds rewinding. The bar never takes keyboard focus, so
start comet, iced's debugger window, yourself:

```bash
cargo install --locked --git https://github.com/iced-rs/comet.git \
  --rev 3f75f3240edc1719df584810337bc7df010327d8
iced_comet &
cargo r --features devtools
```

The revision is the one the iced fork's devtools pins.

## Measuring CPU, memory and wakeups

The shell reports its own load in the log, at debug level, when it receives
`SIGUSR1`, and once more when it stops on `SIGTERM` or `SIGINT`:

```sh
RUST_LOG=sottomano=debug cargo r
kill -USR1 $(pgrep -x sottomano)
```

The report holds the process memory, the CPU time as a percentage of one core
and the busiest threads, since the previous report.

For where the time goes, set `SOTTOMANO_TRACE_FILE` to a path; the shell
writes a Chrome trace there, which [Perfetto](https://ui.perfetto.dev) opens.
`SOTTOMANO_TRACE_FILTER` chooses the spans, in `RUST_LOG` syntax:

```sh
SOTTOMANO_TRACE_FILE=/tmp/sottomano-trace.json \
SOTTOMANO_TRACE_FILTER=error,sottomano=trace,sottomano_menus=debug \
  cargo r
```

## Following the Firefox extension

The native host logs to the user journal, together with the events the
extension sends it. The shell logs its side of the exchange:

```sh
journalctl --user -t sottomano-browser-host -o verbose -f
RUST_LOG=sottomano_browser_host=debug firefox
RUST_LOG=sottomano_system_readings::desktop_notifications=debug cargo r
```

The host inherits `RUST_LOG` from Firefox. `-o verbose` shows the fields of
each event, such as `EVENT` and `DETAILS` of an extension event. The extension
also logs to its own console, under Inspect in
`about:debugging#/runtime/this-firefox`.

## CI

Woodpecker CI (`.woodpecker/`) builds the flake `checks` on pull requests and
on `main`, and checks pull request commits against Conventional Commits. Its
steps run the Nushell scripts in `ci/` inside the `ci` devshell, so any step
runs locally the same way. After checks pass on `main`, a second pipeline
regenerates the default config in the docs and opens a pull request with it.

```mermaid
flowchart LR
  pull_request_event(["pull request"])
  main_push_event(["push or manual on main"])

  subgraph checks_pipeline ["checks pipeline"]
    pull_request_checks["tests, clippy"]
    main_checks["tests, clippy,<br>then push to the binary cache"]
    format_check["format<br>treefmt: rustfmt, nixfmt"]
    conventional_commits["conventional commits<br>convco check"]
  end

  subgraph config_docs_pipeline ["config docs pipeline"]
    update_config_docs["regenerate the default config<br>cargo xtask update-config-docs"]
    push_config_docs_branch["force-push to Codeberg"]
    open_config_docs_pull_request["open, update or close<br>the pull request"]
    update_config_docs --> push_config_docs_branch
    push_config_docs_branch --> open_config_docs_pull_request
  end

  main_branch[("main")]

  pull_request_event --> pull_request_checks & format_check & conventional_commits
  main_push_event --> main_checks & format_check
  checks_pipeline -->|"after checks"| config_docs_pipeline
  open_config_docs_pull_request -->|config docs PR| main_branch
```

The Firefox extension in
`app-integration/src/browser/firefox/firefox-extension/` takes the workspace
version from `Cargo.toml`: its `manifest.json` has no `version`, and the
`firefox-extension` and `firefox-extension-source` packages add it. The
`firefox-extension` package appends a build number from the flake's timestamp,
because Firefox does not replace an extension installed by policy with one of
an equal or lower version. The release
pipeline submits the extension to addons.mozilla.org as a listed version when
it tags a release and that directory changed since the previous release tag.
`amo-listing.json` in the same directory holds the listing metadata, and the
Woodpecker secrets `amo_jwt_issuer` and `amo_jwt_secret` hold the
addons.mozilla.org API credentials. The directory also holds the native
messaging manifest that the `sottomanoctl` package installs.

`nix run .#firefox-extension-run` starts Firefox with the extension from
this checkout in a temporary profile. A running sottomano then shows that
Firefox window's reports. Firefox takes the native host from
`~/.mozilla/native-messaging-hosts/` when it is installed there, and from this
checkout otherwise.

## VM tests

`vm-tests/` boots a NixOS VM per compositor and scenario, runs sottomano in a
real session there and checks it through the compositor's IPC and OCR of the
screen. Every directory with a `check.py` is a scenario.

```bash
nix build .#checks.x86_64-linux.vm-sway
nix build .#vm-tests.sway.workspace-follow
nix run .#vm-tests.sway.workspace-follow.driverInteractive
```

The VMs need KVM. CI runs them on pushes to `main` after the checks pass.

## Scenes, recordings and UI regression tests

`sottomano-widget-scenes` holds the fixtures, the scenes and the scripted
session that plays steps on a scene with a scripted clock. The tour recordings,
the UI regression tests and the windowed tester all run on it.

## Tour recordings

`sottomano-tour-recordings` renders the recordings of the guide and the README
into the untracked root `recordings/`.

```bash
cargo run -p sottomano-tour-recordings --bin record -- list
cargo run -p sottomano-tour-recordings --bin record -- render <demo-name>
cargo run -p sottomano-tour-recordings --bin record -- render --jobs 2
```

`nix build .#recording-<demo-name>` renders one demo and
`nix build .#showcase-recordings` all of them. A demo buffers up to 2 GB of
frames, so lower `--jobs` or pass `--max-jobs` when memory is short.

```mermaid
flowchart LR
  subgraph widget_scenes [sottomano-widget-scenes]
    group_fixtures["group fixtures"]
    scenes["scenes<br>panel, menu or pinned"]
    scripted_session["scripted session<br>iced_test emulator, scripted clock"]
    interactive_tester["interactive tester"]
    group_fixtures --> scenes --> scripted_session
    scenes --> interactive_tester
  end

  subgraph tour_recordings [sottomano-tour-recordings]
    demo_scripts["demo scripts"]
    animation_recorder["recorder<br>content crop, wgpu on lavapipe"]
    demo_scripts --> animation_recorder
  end

  subgraph widget_tests [tooling/widget-scenes/tests]
    ui_regressions["UI regression tests<br>screenshot hashes"]
    ice_scenarios[".ice scenarios"]
  end

  scripted_session --> animation_recorder
  scripted_session --> ui_regressions
  scenes --> ice_scenarios

  recorded_webp[/"recordings/&lt;scheme&gt;/&lt;name&gt;.webp"/]
  showcase_document["docs/guide/*.md<br>embeds the rest"]
  readme_document["README.md<br>embeds a few highlights"]

  animation_recorder -->|"lossless animated webp at 2x"| recorded_webp
  recorded_webp -->|"&lt;img srcset 2x&gt;"| showcase_document
  recorded_webp -->|"&lt;img srcset 2x&gt;"| readme_document
```

### Scripting a demo

A demo is a scene plus a script of steps, named `<group>_<indicator>`. To add
one, write a fixture for the group, add a scene that shows it unless one
already does, and add the demo to the list of demos. A target that is not on
screen fails the run and lists the targets that are.

### Reproducibility

Rendering twice gives identical files, which
`nix build .#recording-<demo-name> --rebuild` verifies. To keep that, fixtures
and widgets take the clock as an argument, never read the system time, and
return deadlines instead of starting timers. iced's text input blinks from the
real clock, so no demo types into one.

### UI regression tests

Each test in `tooling/widget-scenes/tests/ui_regressions/` plays a few steps on
a scene and compares the SHA-256 of the screenshot with
`snapshots/<renderer>/<part>/<name>.sha256`. A missing hash file is written and
the test passes, so after an intended change, delete the hash files the failure
names and run the tests again.

They are `#[ignore]`d because they are slow:

```bash
cargo test -p sottomano-widget-scenes --test ui_regressions -- --ignored
cargo test -p sottomano-widget-scenes --test ui_regressions toasts -- --ignored
```

### Windowed tester

`cargo run -p sottomano-widget-scenes` opens the scenes in a window with the
iced tester attached, which records interactions as `.ice` scenarios. Scenarios
saved in `tooling/widget-scenes/tests/ice/<part>/` run with `cargo test`.

### Embedding recordings

The recordings are not part of `main`. The documentation site build renders
them and sottomano.work serves them, also to the markdown read on Codeberg.
Embed one as
`<img src="https://sottomano.work/recordings/dark/<name>.webp" srcset="https://sottomano.work/recordings/dark/<name>.webp 2x" alt="…">`.
To preview them with `mdbook serve`:

```bash
nix build .#showcase-recordings
nix develop .#ci --command ci/nix-built-paths.nu copy-build-output result .
```

## Documentation site

`docs/` is an mdBook published at [sottomano.work](https://sottomano.work); its
first page includes the root `README.md`.

```bash
mdbook serve
nix build .#documentation-site
```

The build is `cargo xtask documentation-site`. It renders the recordings and
checks every link and heading anchor, so a missing page, anchor or recording
fails it.

## Upstream docs

- [iced book](https://book.iced.rs/) and [API docs](https://docs.iced.rs/)
- [exwlshelleventloop](https://github.com/waycrate/exwlshelleventloop), the
  source of `iced_exwlshell` (and the fork carrying the active patches)
- [niri IPC](https://github.com/YaLTeR/niri) for the niri protocol
- [sway-ipc(7)](https://man.archlinux.org/man/sway-ipc.7) for the sway protocol
- [Hyprland IPC](https://wiki.hypr.land/IPC/) and its Lua dispatchers for Hyprland
- [zbus](https://z-galaxy.github.io/zbus/) for D-Bus data sources
