use std::{path::PathBuf, time::Duration};

use bytesize::ByteSize;
use sottomano_surfaces::{
    hover_cards::HoverTarget,
    window_list::{OutputWindowsMessage, workspace_window_rows::WindowListMessage},
};
use sottomano_system_ids::ProcessId;
use sottomano_system_readings::desktop_windows_apps::{
    nix_flake_pin::FlakePin,
    nix_package_facts::{
        ClosureFacts, Definition, Generation, NixPackageFacts, NixpkgsEntry, NixpkgsListing,
        Origin, PackageHomepage, PackageLicense, Upstream, UpstreamState,
    },
    nix_store_packages::{PackageVersion, StorePackage},
    process_tree_inspection::{CgroupScope, Inspection, Launch, LaunchBinary, Process},
};

use super::{
    firefox_window_tabs::{
        DOWNLOADING_WINDOW, FIREFOX_BROWSER_PID, ISSUES_WINDOW, PULL_REQUESTS_WINDOW,
        VIDEO_CALL_WINDOW,
    },
    terminal_hover_inspection::process,
};
use crate::fixtures::showcase_epoch;

const INIT_PROCESS: ProcessId = ProcessId::known(1);
const PRIVILEGED_CONTENT: ProcessId = ProcessId::known(4231);
const CALL_CONTENT: ProcessId = ProcessId::known(4232);
const FORGE_CONTENT: ProcessId = ProcessId::known(4233);
const MEDIA_DECODER: ProcessId = ProcessId::known(4234);

pub fn on_hover(target: &HoverTarget) -> Vec<OutputWindowsMessage> {
    match target {
        HoverTarget::Window(window)
            if [
                PULL_REQUESTS_WINDOW,
                ISSUES_WINDOW,
                VIDEO_CALL_WINDOW,
                DOWNLOADING_WINDOW,
            ]
            .contains(window) =>
        {
            vec![
                OutputWindowsMessage::WindowList(WindowListMessage::ProcessTreeScanned(Ok(
                    browser_processes(),
                ))),
                OutputWindowsMessage::WindowList(WindowListMessage::ProcessInspected(Box::new(
                    Ok(browser_inspection()),
                ))),
                OutputWindowsMessage::WindowList(WindowListMessage::PackageFactsRead(Box::new(
                    Ok(browser_package_facts()),
                ))),
            ]
        }
        _ => Vec::new(),
    }
}

fn browser_processes() -> Process {
    process(
        FIREFOX_BROWSER_PID,
        INIT_PROCESS,
        "firefox",
        486,
        vec![
            process(
                PRIVILEGED_CONTENT,
                FIREFOX_BROWSER_PID,
                "Privileged Cont",
                92,
                vec![],
            ),
            process(
                CALL_CONTENT,
                FIREFOX_BROWSER_PID,
                "Isolated Web Co",
                412,
                vec![],
            ),
            process(
                FORGE_CONTENT,
                FIREFOX_BROWSER_PID,
                "Isolated Web Co",
                268,
                vec![],
            ),
            process(
                MEDIA_DECODER,
                FIREFOX_BROWSER_PID,
                "RDD Process",
                74,
                vec![],
            ),
        ],
    )
}

fn firefox_store_package() -> StorePackage {
    StorePackage {
        root: PathBuf::from("/nix/store/3kq9v0c2m7x1firefox-146.0.1"),
        name: "firefox".to_owned(),
        version: PackageVersion::Versioned("146.0.1".to_owned()),
    }
}

fn browser_inspection() -> Inspection {
    Inspection {
        pid: FIREFOX_BROWSER_PID,
        launch: Launch {
            binary: LaunchBinary::Resolved(firefox_store_package().root.join("bin/firefox")),
            arguments: Vec::new(),
            scope: CgroupScope::Unit("app-firefox.scope".to_owned()),
        },
    }
}

fn browser_package_facts() -> NixPackageFacts {
    NixPackageFacts {
        package: firefox_store_package(),
        closure: ClosureFacts {
            closure_size: ByteSize::mib(1_240),
            path_count: 318,
            own_size: ByteSize::mib(292),
        },
        origin: Origin::Signed {
            by: vec!["cache.nixos.org-1".to_owned()],
        },
        registered: showcase_epoch() - Duration::from_hours(4 * 24),
        nixpkgs: NixpkgsListing::Listed(NixpkgsEntry {
            definition: Definition {
                file: "pkgs/applications/networking/browsers/firefox/packages/firefox.nix"
                    .to_owned(),
                url: "https://github.com/NixOS/nixpkgs/blob/nixos-unstable/pkgs/applications/networking/browsers/firefox/packages/firefox.nix".to_owned(),
            },
            homepage: PackageHomepage::Listed("https://www.mozilla.org/firefox/".to_owned()),
            license: PackageLicense::Spdx("MPL-2.0".to_owned()),
            generation: Generation::Current,
            pin: FlakePin::MatchesGeneration,
        }),
        upstream: Upstream {
            branch: "nixos-unstable".to_owned(),
            state: UpstreamState::UpToDate,
        },
    }
}
