use sottomano_app_integration::browser::firefox::{
    firefox_tabs::{BrowsingPrivacy, FirefoxTab, PageContainer, PageSite},
    tab_details::{
        PageAddress, PageDownloads, PageLoad, ReaderMode, ScreenShare, TabAttention, TabResidence,
        ZoomPercent,
    },
};
use sottomano_system_readings::desktop_windows_apps::{
    nix_package_facts::{Generation, NixPackageFacts, NixpkgsListing},
    nix_store_packages::PackageVersion,
    process_tree_inspection::{CgroupScope, Inspection, Launch, LaunchBinary},
};
use sottomano_toml_config::severity::Severity;

use crate::hover_cards::{
    hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
    installed_package_sections::{homepage_link, versioned},
    value_cells::{LabeledValue, ValueCell},
};

pub fn browser_page_section(firefox_tab: &FirefoxTab) -> SectionBody {
    let mut page_rows = Vec::new();
    if let PageSite::Hosted(host) = &firefox_tab.site {
        page_rows.push(LabeledValue::new("Site", host.as_str()));
    }
    if let PageContainer::Named(container_name) = &firefox_tab.container {
        page_rows.push(LabeledValue::new("Container", container_name.as_str()));
    }
    if let PageAddress::Linked(page_url) = &firefox_tab.address {
        page_rows.push(LabeledValue::new("Page", homepage_link(page_url.clone())));
    }
    if firefox_tab.privacy == BrowsingPrivacy::Private {
        page_rows.push(LabeledValue::new("Window", "private"));
    }
    let capturing_devices = firefox_tab.captures.capturing_devices();
    if !capturing_devices.is_empty() {
        page_rows.push(LabeledValue::new(
            "Capturing",
            capturing_devices
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", "),
        ));
    }
    if firefox_tab.screen_share != ScreenShare::Off {
        page_rows.push(LabeledValue::new(
            "Sharing",
            firefox_tab.screen_share.label(),
        ));
    }
    if firefox_tab.attention == TabAttention::Requested {
        page_rows.push(LabeledValue::new("Attention", "requested"));
    }
    if firefox_tab.residence == TabResidence::Unloaded {
        page_rows.push(LabeledValue::new("Memory", "unloaded"));
    }
    if firefox_tab.zoom != ZoomPercent::ACTUAL_SIZE {
        page_rows.push(LabeledValue::new("Zoom", firefox_tab.zoom.to_string()));
    }
    match firefox_tab.reader_mode {
        ReaderMode::On => page_rows.push(LabeledValue::new("Reader view", "on")),
        ReaderMode::Off => page_rows.push(LabeledValue::new("Reader view", "available")),
        ReaderMode::Unavailable => {}
    }
    if firefox_tab.load_state == PageLoad::Loading {
        page_rows.push(LabeledValue::new("Loading", "in progress"));
    }
    match firefox_tab.downloads {
        PageDownloads::Idle => {}
        PageDownloads::Unsized { received } => {
            page_rows.push(LabeledValue::new("Downloading", received.to_string()));
        }
        PageDownloads::Sized(sized_downloads) => {
            page_rows.push(LabeledValue::new(
                "Downloading",
                format!("{} of {}", sized_downloads.received, sized_downloads.total),
            ));
        }
    }
    SectionBody::from(dictionary_table(page_rows))
}

pub fn inspection_section(inspection: &Inspection) -> SectionBody {
    let launched = &inspection.launch;
    let binary_row = match &launched.binary {
        LaunchBinary::Resolved(binary) => {
            vec![LabeledValue::new("Binary", ValueCell::Path(binary.clone()))]
        }
        LaunchBinary::Unreadable => Vec::new(),
    };
    let argument_rows = beyond_binary(launched)
        .enumerate()
        .map(|(index, argument)| {
            let key = if index == 0 { "Command" } else { "" };
            LabeledValue::new(key, argument.as_str())
        });
    let scope_row = match &launched.scope {
        CgroupScope::Unit(scope) => vec![LabeledValue::new("Scope", scope.as_str())],
        CgroupScope::Unreported => Vec::new(),
    };
    let command_rows: Vec<LabeledValue> = binary_row
        .into_iter()
        .chain(argument_rows)
        .chain(scope_row)
        .collect();
    if command_rows.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no launch details recorded".into()),
        };
    }
    SectionBody::from(dictionary_table(command_rows))
}

pub fn running_package_section(nix_package_facts: &NixPackageFacts) -> SectionBody {
    let running = &nix_package_facts.package;
    let rebuilt_row = match &nix_package_facts.nixpkgs {
        NixpkgsListing::Listed(entry) => match &entry.generation {
            Generation::Rebuilt { version } => {
                let installed_value =
                    if running.version == PackageVersion::Versioned(version.clone()) {
                        "rebuilt, restart to use it".to_owned()
                    } else {
                        format!("{version}, restart to use it")
                    };
                vec![LabeledValue::new("Installed", installed_value).level(Severity::Warning)]
            }
            Generation::Current => Vec::new(),
        },
        NixpkgsListing::Unlisted => Vec::new(),
    };
    SectionBody::from(dictionary_table(
        [versioned("Running", running)]
            .into_iter()
            .chain(rebuilt_row),
    ))
}

fn beyond_binary(launched: &Launch) -> impl Iterator<Item = &String> {
    let echoed_binary_count = match &launched.binary {
        LaunchBinary::Resolved(binary) => launched
            .arguments
            .first()
            .filter(|first| binary.as_os_str() == first.as_str())
            .map_or(0, |_| 1),
        LaunchBinary::Unreadable => 0,
    };
    launched.arguments.iter().skip(echoed_binary_count)
}
