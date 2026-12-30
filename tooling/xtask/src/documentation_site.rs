use std::{
    env,
    error::Error,
    fmt, fs, io,
    path::{self, Path, PathBuf},
    process::{Command, ExitStatus},
};

use clap::Args;
use sha2::{Digest, Sha256};

const BOOK_SOURCES: [&str; 4] = ["book.toml", "docs", "README.md", "logo.svg"];
const CODEBERG_LOGO_URL: &str = "https://codeberg.org/wvhulle/sottomano/raw/branch/main/logo.svg";
const PUBLISHED_SITE_URL: &str = "https://sottomano.work/";
const CODEBERG_RAW_BRANCH_MARKER: &str = "raw/branch/";
const RECORDING_HASH_LENGTH: usize = 12;
const DARK_RECORDINGS_PATH: &str = "/recordings/dark/";
const LIGHT_RECORDINGS_PATH: &str = "/recordings/light/";
const IMAGE_TAG_OPENING: &str = "<img ";
const DARK_RECORDING_TAG_OPENING: &str = "<img class=\"recording-dark\" loading=\"lazy\" ";
const LIGHT_RECORDING_TAG_OPENING: &str = "<img class=\"recording-light\" loading=\"lazy\" ";
const LATIN_UNICODES: &str = "U+0000-00FF,U+0131,U+0152-0153,U+02C6,U+02DA,U+02DC,U+2000-206F,\
                              U+2190-21FF,U+2212,U+2215,U+2500-259F";
const MDBOOK_THEME_LEFTOVERS: [&str; 3] = [
    "theme/favicon.svg",
    "theme/index.hbs",
    "guide/menu-icons.css",
];
const SUBSET_FONTS_DIRECTORY: &str = "docs/theme/fonts";

struct SubsetFont {
    source_file: &'static str,
    subset_file: &'static str,
}

const LILEX_SUBSET_FONTS: [SubsetFont; 2] = [
    SubsetFont {
        source_file: "Lilex[wght].ttf",
        subset_file: "lilex-variable.woff2",
    },
    SubsetFont {
        source_file: "Lilex-Italic.ttf",
        subset_file: "lilex-italic.woff2",
    },
];

const PLEX_SANS_SUBSET_FONTS: [SubsetFont; 3] = [
    SubsetFont {
        source_file: "IBMPlexSans-Regular.ttf",
        subset_file: "plex-sans-regular.woff2",
    },
    SubsetFont {
        source_file: "IBMPlexSans-SemiBold.ttf",
        subset_file: "plex-sans-semibold.woff2",
    },
    SubsetFont {
        source_file: "IBMPlexSans-Italic.ttf",
        subset_file: "plex-sans-italic.woff2",
    },
];

#[derive(Debug, Args)]
pub struct DocumentationSiteSources {
    #[arg(
        long,
        default_value = ".",
        help = "Checkout holding book.toml, docs/ and README.md."
    )]
    book_sources: PathBuf,
    #[arg(
        long,
        help = "Directory `cargo guide-docs` wrote; its files replace those in docs/guide."
    )]
    filled_guide: PathBuf,
    #[arg(
        long,
        help = "Directory of rendered recordings, published under /recordings."
    )]
    recordings: PathBuf,
    #[arg(long, help = "Directory with the Lilex TrueType fonts to subset.")]
    lilex_fonts: PathBuf,
    #[arg(
        long,
        help = "Directory with the IBM Plex Sans TrueType fonts to subset."
    )]
    plex_sans_fonts: PathBuf,
    #[arg(long, help = "Where to write the site; it must not exist yet.")]
    output: PathBuf,
}

#[derive(Debug)]
pub enum DocumentationSiteError {
    Filesystem(io::Error),
    ToolFailed {
        tool_name: &'static str,
        exit_status: ExitStatus,
    },
    CodebergHotlinksRemain(Vec<PathBuf>),
    SymlinksRemain(Vec<PathBuf>),
}

impl fmt::Display for DocumentationSiteError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DocumentationSiteError::Filesystem(io_error) => write!(formatter, "{io_error}"),
            DocumentationSiteError::ToolFailed {
                tool_name,
                exit_status,
            } => write!(formatter, "{tool_name} failed with {exit_status}"),
            DocumentationSiteError::CodebergHotlinksRemain(page_paths) => write!(
                formatter,
                "hotlinks to the Codeberg raw branches remain in {page_paths:?}"
            ),
            DocumentationSiteError::SymlinksRemain(link_paths) => write!(
                formatter,
                "static-web-server rejects symlinks that resolve outside the site root: \
                 {link_paths:?}"
            ),
        }
    }
}

impl Error for DocumentationSiteError {}

impl From<io::Error> for DocumentationSiteError {
    fn from(io_error: io::Error) -> Self {
        DocumentationSiteError::Filesystem(io_error)
    }
}

struct VersionedRecordingLink {
    site_path: String,
    versioned_path: String,
}

pub fn build_documentation_site(
    site_sources: &DocumentationSiteSources,
) -> Result<(), DocumentationSiteError> {
    let output_directory = path::absolute(&site_sources.output)?;
    let staging_directory = env::temp_dir().join("sottomano-documentation-sources");
    if staging_directory.exists() {
        fs::remove_dir_all(&staging_directory)?;
    }
    BOOK_SOURCES.iter().try_for_each(|book_source| {
        copy_dereferenced(
            &site_sources.book_sources.join(book_source),
            &staging_directory.join(book_source),
        )
    })?;
    files_below(&site_sources.filled_guide)?
        .into_iter()
        .try_for_each(|guide_file| {
            let relative_path = guide_file
                .strip_prefix(&site_sources.filled_guide)
                .expect("files_below yields paths inside the directory it walks");
            let staged_path = staging_directory.join("docs/guide").join(relative_path);
            staged_path
                .parent()
                .map_or(Ok(()), fs::create_dir_all)
                .and_then(|()| fs::copy(&guide_file, staged_path))
                .map(|_byte_count| ())
        })?;
    run_tool(
        "mdbook-mermaid",
        Command::new("mdbook-mermaid")
            .arg("install")
            .arg(&staging_directory),
    )?;
    rewrite_site_links(&staging_directory, &site_sources.recordings)?;
    run_tool(
        "mdbook",
        Command::new("mdbook")
            .arg("build")
            .arg(&staging_directory)
            .arg("--dest-dir")
            .arg(&output_directory),
    )?;
    MDBOOK_THEME_LEFTOVERS
        .iter()
        .try_for_each(|leftover_file| fs::remove_file(output_directory.join(leftover_file)))?;
    subset_site_fonts(
        &site_sources.lilex_fonts,
        &LILEX_SUBSET_FONTS,
        &output_directory,
    )?;
    subset_site_fonts(
        &site_sources.plex_sans_fonts,
        &PLEX_SANS_SUBSET_FONTS,
        &output_directory,
    )?;
    copy_dereferenced(
        &site_sources.recordings,
        &output_directory.join("recordings"),
    )?;
    copy_dereferenced(
        &staging_directory.join("logo.svg"),
        &output_directory.join("logo.svg"),
    )?;
    check_published_site(&output_directory)
}

fn rewrite_site_links(
    staging_directory: &Path,
    recordings_directory: &Path,
) -> Result<(), DocumentationSiteError> {
    let recording_links: Vec<VersionedRecordingLink> = files_below(recordings_directory)?
        .into_iter()
        .filter(|recording_path| {
            recording_path
                .extension()
                .is_some_and(|extension| extension == "webp")
        })
        .map(|recording_path| -> io::Result<VersionedRecordingLink> {
            let content_hash = format!("{:x}", Sha256::digest(fs::read(&recording_path)?));
            let relative_path = recording_path
                .strip_prefix(recordings_directory)
                .expect("files_below yields paths inside the directory it walks");
            let site_path = format!("/recordings/{}", relative_path.display());
            Ok(VersionedRecordingLink {
                versioned_path: format!("{site_path}?v={}", &content_hash[..RECORDING_HASH_LENGTH]),
                site_path,
            })
        })
        .collect::<io::Result<_>>()?;
    files_below(&staging_directory.join("docs"))?
        .into_iter()
        .chain([staging_directory.join("README.md")])
        .filter(|page_path| {
            page_path
                .extension()
                .is_some_and(|extension| extension == "md")
        })
        .try_for_each(|page_path| {
            let page_markdown: String = fs::read_to_string(&page_path)?
                .replace(CODEBERG_LOGO_URL, "/logo.svg")
                .replace(PUBLISHED_SITE_URL, "/")
                .split_inclusive('\n')
                .map(|markdown_line| {
                    if markdown_line.contains(DARK_RECORDINGS_PATH) {
                        format!(
                            "{}{}",
                            markdown_line.replace(IMAGE_TAG_OPENING, DARK_RECORDING_TAG_OPENING),
                            markdown_line
                                .replace(DARK_RECORDINGS_PATH, LIGHT_RECORDINGS_PATH)
                                .replace(IMAGE_TAG_OPENING, LIGHT_RECORDING_TAG_OPENING)
                        )
                    } else {
                        markdown_line.to_owned()
                    }
                })
                .collect();
            let versioned_markdown =
                recording_links
                    .iter()
                    .fold(page_markdown, |markdown, recording_link| {
                        markdown.replace(&recording_link.site_path, &recording_link.versioned_path)
                    });
            fs::write(&page_path, versioned_markdown)
        })?;
    Ok(())
}

fn subset_site_fonts(
    source_fonts_directory: &Path,
    subset_fonts: &[SubsetFont],
    output_directory: &Path,
) -> Result<(), DocumentationSiteError> {
    let subset_fonts_directory = output_directory.join(SUBSET_FONTS_DIRECTORY);
    fs::create_dir_all(&subset_fonts_directory)?;
    subset_fonts.iter().try_for_each(|subset_font| {
        run_tool(
            "pyftsubset",
            Command::new("pyftsubset")
                .arg(source_fonts_directory.join(subset_font.source_file))
                .arg(format!("--unicodes={LATIN_UNICODES}"))
                .arg("--layout-features=*")
                .arg("--flavor=woff2")
                .arg(format!(
                    "--output-file={}",
                    subset_fonts_directory
                        .join(subset_font.subset_file)
                        .display()
                )),
        )
    })
}

fn check_published_site(output_directory: &Path) -> Result<(), DocumentationSiteError> {
    let site_files = files_below(output_directory)?;
    let hotlinking_pages: Vec<PathBuf> = site_files
        .iter()
        .filter(|site_path| {
            site_path
                .extension()
                .is_some_and(|extension| extension == "html")
        })
        .map(|page_path| -> io::Result<Option<PathBuf>> {
            let page_html = fs::read_to_string(page_path)?;
            Ok(page_html
                .contains(CODEBERG_RAW_BRANCH_MARKER)
                .then(|| page_path.clone()))
        })
        .filter_map(Result::transpose)
        .collect::<io::Result<_>>()?;
    if !hotlinking_pages.is_empty() {
        return Err(DocumentationSiteError::CodebergHotlinksRemain(
            hotlinking_pages,
        ));
    }
    let symlink_paths: Vec<PathBuf> = site_files
        .into_iter()
        .map(|site_path| -> io::Result<Option<PathBuf>> {
            let is_symlink = fs::symlink_metadata(&site_path)?.file_type().is_symlink();
            Ok(is_symlink.then_some(site_path))
        })
        .filter_map(Result::transpose)
        .collect::<io::Result<_>>()?;
    if !symlink_paths.is_empty() {
        return Err(DocumentationSiteError::SymlinksRemain(symlink_paths));
    }
    run_tool(
        "lychee",
        Command::new("lychee")
            .args([
                "--no-progress",
                "--offline",
                "--include-fragments",
                "--root-dir",
            ])
            .arg(output_directory)
            .arg(output_directory.join("**").join("*.html")),
    )
}

fn run_tool(
    tool_name: &'static str,
    tool_command: &mut Command,
) -> Result<(), DocumentationSiteError> {
    let exit_status = tool_command.status()?;
    if exit_status.success() {
        Ok(())
    } else {
        Err(DocumentationSiteError::ToolFailed {
            tool_name,
            exit_status,
        })
    }
}

fn copy_dereferenced(source_path: &Path, destination_path: &Path) -> io::Result<()> {
    if !fs::metadata(source_path)?.is_dir() {
        if let Some(parent_directory) = destination_path.parent() {
            fs::create_dir_all(parent_directory)?;
        }
        return fs::write(destination_path, fs::read(source_path)?);
    }
    fs::create_dir_all(destination_path)?;
    fs::read_dir(source_path)?.try_for_each(|directory_entry| {
        let directory_entry = directory_entry?;
        copy_dereferenced(
            &directory_entry.path(),
            &destination_path.join(directory_entry.file_name()),
        )
    })
}

fn files_below(directory: &Path) -> io::Result<Vec<PathBuf>> {
    fs::read_dir(directory)?
        .map(|directory_entry| -> io::Result<Vec<PathBuf>> {
            let entry_path = directory_entry?.path();
            if fs::symlink_metadata(&entry_path)?.is_dir() {
                files_below(&entry_path)
            } else {
                Ok(vec![entry_path])
            }
        })
        .try_fold(Vec::new(), |mut collected_paths, nested_paths| {
            collected_paths.extend(nested_paths?);
            Ok(collected_paths)
        })
}
