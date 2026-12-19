use sottomano_app_integration::browser::firefox::{
    firefox_tabs::{BrowsingPrivacy, FirefoxTab, PageContainer, PageSite},
    tab_details::{
        PageAddress, PageDownloads, PageLoad, ReaderMode, ScreenShare, TabAttention, TabResidence,
        ZoomPercent,
    },
};
use sottomano_system_readings::desktop_windows_apps::{
    nix_flake_pin::FlakePin,
    nix_package_facts::{
        Generation, NixPackageFacts, NixpkgsListing, Origin, PackageHomepage, PackageLicense,
        UpstreamState,
    },
    nix_store_packages::{
        LaunchPackaging, PackageRuntime, PackageVersion, ProfileProvider, StorePackage,
    },
    process_tree_inspection::{CgroupScope, Inspection, Launch, LaunchBinary},
};
use sottomano_toml_config::severity::Severity;

use crate::{
    glyph_icons::simple_icons::SimpleIcon,
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::localized_quantities::Quantity,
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
        page_rows.push(LabeledValue::new(
            "Zoom",
            format!("{} %", firefox_tab.zoom.0),
        ));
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
    let mut package_rows = Vec::new();
    if let LaunchPackaging::Packaged { package, runtime } = &inspection.packaging {
        package_rows.push(LabeledValue::new("Package", package.name.as_str()));
        if let PackageRuntime::Separate(runtime) = runtime {
            package_rows.push(versioned("Runtime", runtime));
        }
    }
    package_rows.extend(
        inspection
            .referenced
            .iter()
            .map(|referenced| versioned("Referenced", referenced)),
    );
    if let ProfileProvider::Provided(profile) = &inspection.profile {
        package_rows.push(LabeledValue::new("Profile", profile.as_str()));
    }
    package_rows.extend(command(inspection));
    if package_rows.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no launch details recorded".into()),
        };
    }
    SectionBody::from(dictionary_table(package_rows))
}

pub fn nix_package_facts_section(nix_package_facts: &NixPackageFacts) -> SectionBody {
    let closure = &nix_package_facts.closure;
    let mut derivation_rows = Vec::new();
    if let NixpkgsListing::Listed(entry) = &nix_package_facts.nixpkgs {
        if let PackageHomepage::Listed(homepage) = &entry.homepage {
            derivation_rows.push(LabeledValue::new(
                "Homepage",
                homepage_link(homepage.clone()),
            ));
        }
        derivation_rows.push(LabeledValue::new(
            "Nix file",
            ValueCell::BrandedLink {
                label: entry.definition.file.clone(),
                url: entry.definition.url.clone(),
                glyph: SimpleIcon::NixOS.into(),
            },
        ));
        if let PackageLicense::Spdx(license) = &entry.license {
            derivation_rows.push(LabeledValue::new("License", license.as_str()));
        }
    }
    let rows = [
        Some(LabeledValue::new(
            "Closure size",
            format!(
                "{} in {} paths",
                closure.closure_size.display().iec(),
                closure.path_count
            ),
        )),
        Some(LabeledValue::new(
            "Own size",
            Quantity::size(closure.own_size),
        )),
        Some(LabeledValue::new(
            "Added",
            ValueCell::RelativeMoment(nix_package_facts.registered.into()),
        )),
        origin_entry(&nix_package_facts.origin),
    ];
    derivation_rows.extend(rows.into_iter().flatten());
    derivation_rows.extend(version_entries(nix_package_facts));
    SectionBody::from(dictionary_table(derivation_rows))
}

fn homepage_link(url: String) -> ValueCell {
    let label = ["https://", "http://"]
        .into_iter()
        .find_map(|scheme| url.strip_prefix(scheme))
        .unwrap_or(&url)
        .to_owned();
    ValueCell::Link { label, url }
}

fn origin_entry(origin: &Origin) -> Option<LabeledValue> {
    match origin {
        Origin::Signed { .. } => None,
        Origin::BuiltLocally => Some(LabeledValue::new("Obtained", "built locally")),
        Origin::Unsigned => {
            Some(LabeledValue::new("Obtained", "unsigned").level(Severity::Warning))
        }
    }
}

fn version_entries(nix_package_facts: &NixPackageFacts) -> Vec<LabeledValue> {
    let mut shown_versions: Vec<&str> = match &nix_package_facts.running.version {
        PackageVersion::Versioned(running_version) => vec![running_version.as_str()],
        PackageVersion::Unversioned => Vec::new(),
    };
    let mut entries: Vec<LabeledValue> = shown_versions
        .iter()
        .map(|running_version| LabeledValue::new("Running", *running_version))
        .collect();
    let NixpkgsListing::Listed(nixpkgs) = &nix_package_facts.nixpkgs else {
        return upstream_entries(nix_package_facts, &shown_versions, entries);
    };
    if let Generation::Rebuilt { version } = &nixpkgs.generation {
        let installed_value = if shown_versions.contains(&version.as_str()) {
            "rebuilt, restart to use it".to_owned()
        } else {
            shown_versions.push(version);
            format!("{version}, restart to use it")
        };
        entries.push(LabeledValue::new("Installed", installed_value).level(Severity::Warning));
    }
    if let FlakePin::Moved { version } = &nixpkgs.pin
        && !shown_versions.contains(&version.as_str())
    {
        shown_versions.push(version);
        entries.push(
            LabeledValue::new(
                "Pinned in flake.lock",
                format!("{version}, rebuild to install it"),
            )
            .level(Severity::Warning),
        );
    }
    upstream_entries(nix_package_facts, &shown_versions, entries)
}

fn upstream_entries(
    nix_package_facts: &NixPackageFacts,
    shown_versions: &[&str],
    mut entries: Vec<LabeledValue>,
) -> Vec<LabeledValue> {
    let upstream = &nix_package_facts.upstream;
    if let UpstreamState::Newer { version } = &upstream.state
        && !shown_versions.contains(&version.as_str())
    {
        entries.push(
            LabeledValue::new(format!("Latest in {}", upstream.branch), version.as_str())
                .level(Severity::Warning),
        );
    }
    entries
}

fn versioned(key: &'static str, package: &StorePackage) -> LabeledValue {
    let named = match &package.version {
        PackageVersion::Versioned(version) => format!("{} {version}", package.name),
        PackageVersion::Unversioned => package.name.clone(),
    };
    LabeledValue::new(key, named)
}

fn command(inspected: &Inspection) -> Vec<LabeledValue> {
    let launched = &inspected.launch;
    let arguments = beyond_binary(launched)
        .enumerate()
        .map(|(index, argument)| {
            let key = if index == 0 { "Command" } else { "" };
            LabeledValue::new(key, argument.as_str())
        });
    let mut command_rows = Vec::new();
    if let LaunchBinary::Resolved(binary) = &launched.binary {
        command_rows.push(LabeledValue::new("Binary", ValueCell::Path(binary.clone())));
    }
    command_rows.extend(arguments);
    if let CgroupScope::Unit(scope) = &launched.scope {
        command_rows.push(LabeledValue::new("Scope", scope.as_str()));
    }
    command_rows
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
