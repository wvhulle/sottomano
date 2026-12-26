use std::{
    collections::BTreeMap,
    error::Error,
    fmt, fs, io,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
};

use flate2::read::GzDecoder;
use reqwest::blocking::Client;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use toml::de::Error as TomlParseError;

const ICON_SETS_MANIFEST: &str = "icon-sets.toml";
const ICON_SETS_DIRECTORY: &str = "target/icon-sets";
const UNPACKED_DIGEST_STAMP: &str = ".sha256";

#[derive(Debug, Deserialize)]
struct PinnedIconSet {
    url: String,
    sha256: String,
    svg_directory: String,
    #[serde(default)]
    alias_directories: Vec<String>,
    variable: String,
}

#[derive(Debug)]
pub enum IconSetFetchError {
    Filesystem(io::Error),
    Download(reqwest::Error),
    Manifest(TomlParseError),
    ArchiveDigestMismatch,
}

impl fmt::Display for IconSetFetchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IconSetFetchError::Filesystem(io_error) => write!(formatter, "{io_error}"),
            IconSetFetchError::Download(download_error) => write!(formatter, "{download_error}"),
            IconSetFetchError::Manifest(manifest_error) => {
                write!(
                    formatter,
                    "{ICON_SETS_MANIFEST} is invalid: {manifest_error}"
                )
            }
            IconSetFetchError::ArchiveDigestMismatch => write!(
                formatter,
                "the downloaded archive does not match the sha256 in {ICON_SETS_MANIFEST}"
            ),
        }
    }
}

impl Error for IconSetFetchError {}

impl From<io::Error> for IconSetFetchError {
    fn from(io_error: io::Error) -> Self {
        IconSetFetchError::Filesystem(io_error)
    }
}

impl From<reqwest::Error> for IconSetFetchError {
    fn from(download_error: reqwest::Error) -> Self {
        IconSetFetchError::Download(download_error)
    }
}

impl From<TomlParseError> for IconSetFetchError {
    fn from(manifest_error: TomlParseError) -> Self {
        IconSetFetchError::Manifest(manifest_error)
    }
}

pub fn fetch_icon_sets(workspace_root: &Path) -> Result<(), IconSetFetchError> {
    let manifest_text = fs::read_to_string(workspace_root.join(ICON_SETS_MANIFEST))?;
    let pinned_icon_sets: BTreeMap<String, PinnedIconSet> = toml::from_str(&manifest_text)?;
    let http_client = Client::new();
    pinned_icon_sets
        .iter()
        .try_for_each(|(set_name, pinned_set)| {
            let unpack_directory = workspace_root.join(ICON_SETS_DIRECTORY).join(set_name);
            let digest_stamp_path = unpack_directory.join(UNPACKED_DIGEST_STAMP);
            let unpacked_digest = match fs::read_to_string(&digest_stamp_path) {
                Err(io_error) if io_error.kind() == io::ErrorKind::NotFound => String::new(),
                stamp_read => stamp_read?,
            };
            if unpacked_digest != pinned_set.sha256 {
                println!("downloading {set_name} from {}", pinned_set.url);
                let archive_bytes = http_client
                    .get(&pinned_set.url)
                    .send()?
                    .error_for_status()?
                    .bytes()?;
                if format!("{:x}", Sha256::digest(&archive_bytes)) != pinned_set.sha256 {
                    return Err(IconSetFetchError::ArchiveDigestMismatch);
                }
                if unpack_directory.exists() {
                    fs::remove_dir_all(&unpack_directory)?;
                }
                unpack_without_top_directory(&archive_bytes, &unpack_directory)?;
                let svg_directory = unpack_directory.join(&pinned_set.svg_directory);
                pinned_set
                    .alias_directories
                    .iter()
                    .try_for_each(|alias_directory| {
                        link_aliases_into(&unpack_directory.join(alias_directory), &svg_directory)
                    })?;
                fs::write(&digest_stamp_path, &pinned_set.sha256)?;
            }
            println!(
                "{} = {}",
                pinned_set.variable,
                unpack_directory.join(&pinned_set.svg_directory).display()
            );
            Ok(())
        })
}

fn link_aliases_into(alias_directory: &Path, svg_directory: &Path) -> io::Result<()> {
    fs::read_dir(alias_directory)?.try_for_each(|alias_outcome| {
        let alias_entry = alias_outcome?;
        symlink(
            fs::read_link(alias_entry.path())?,
            svg_directory.join(alias_entry.file_name()),
        )
    })
}

fn unpack_without_top_directory(archive_bytes: &[u8], unpack_directory: &Path) -> io::Result<()> {
    fs::create_dir_all(unpack_directory)?;
    tar::Archive::new(GzDecoder::new(archive_bytes))
        .entries()?
        .try_for_each(|entry_outcome| {
            let mut archive_entry = entry_outcome?;
            let relative_path: PathBuf = archive_entry.path()?.components().skip(1).collect();
            if relative_path.as_os_str().is_empty() {
                return Ok(());
            }
            let destination_path = unpack_directory.join(relative_path);
            if let Some(parent_directory) = destination_path.parent() {
                fs::create_dir_all(parent_directory)?;
            }
            archive_entry.unpack(&destination_path).map(drop)
        })
}
