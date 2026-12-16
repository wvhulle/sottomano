use std::time::{Duration, Instant};

use reqwest::Url;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{icon_glyph::IconGlyph, simple_icons::SimpleIcon},
    hover_cards::{
        hover_card_body::{Caption, Section, SectionBody, SectionContent, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
};
use sottomano_system_readings::{
    desktop_windows_apps::desktop_entries::{DesktopEntries, SchemeHandling},
    media_playback_audio::mpris_players::{Media, TrackAlbum, TrackSource, TrackTitle},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SearchPlatform {
    YouTubeMusic,
    Spotify,
    Bandcamp,
}

impl SearchPlatform {
    const ALL: [Self; 3] = [Self::YouTubeMusic, Self::Spotify, Self::Bandcamp];

    const fn name(self) -> &'static str {
        match self {
            Self::YouTubeMusic => "YouTube Music",
            Self::Spotify => "Spotify",
            Self::Bandcamp => "Bandcamp",
        }
    }

    fn glyph(self) -> IconGlyph {
        match self {
            Self::YouTubeMusic => SimpleIcon::YouTubeMusic.into(),
            Self::Spotify => SimpleIcon::Spotify.into(),
            Self::Bandcamp => SimpleIcon::Bandcamp.into(),
        }
    }

    const fn host(self) -> &'static str {
        match self {
            Self::YouTubeMusic => "music.youtube.com",
            Self::Spotify => "open.spotify.com",
            Self::Bandcamp => "bandcamp.com",
        }
    }

    fn hosting(url: &Url) -> Option<Self> {
        match url.host_str()? {
            "music.youtube.com" => Some(Self::YouTubeMusic),
            "open.spotify.com" => Some(Self::Spotify),
            "bandcamp.com" => Some(Self::Bandcamp),
            _ => None,
        }
    }

    fn url(self, query: &str, desktop_entries: &DesktopEntries) -> String {
        let mut search_url = Url::parse(&format!("https://{}/search", self.host()))
            .expect("platform hosts form valid https URLs");
        match self {
            Self::YouTubeMusic | Self::Bandcamp => {
                search_url.query_pairs_mut().append_pair("q", query);
                search_url.into()
            }
            Self::Spotify => {
                search_url
                    .path_segments_mut()
                    .expect("https URLs have path segments")
                    .push(query);
                self.spotify_link(search_url.path(), desktop_entries)
            }
        }
    }

    fn spotify_link(self, path: &str, desktop_entries: &DesktopEntries) -> String {
        if desktop_entries.scheme_handling("spotify") == SchemeHandling::Handled {
            format!("spotify{}", path.replace('/', ":"))
        } else {
            format!("https://{}{path}", self.host())
        }
    }
}

fn metadata_rows(media: &Media, desktop_entries: &DesktopEntries) -> Vec<LabeledValue> {
    let mut metadata_entries = Vec::new();
    if let TrackTitle::Titled(title) = &media.title {
        metadata_entries.push(LabeledValue::new("Title", title.clone()));
    }
    if let Some(artists) = media.joined_artists() {
        metadata_entries.push(LabeledValue::new("Artist", artists));
    }
    if let TrackAlbum::OnAlbum(album) = &media.album {
        metadata_entries.push(LabeledValue::new("Album", album.clone()));
    }
    if let TrackSource::Located(url) = &media.url
        && let Some(host) = url.host_str()
    {
        let label = host.to_owned();
        let link = match SearchPlatform::hosting(url) {
            Some(spotify @ SearchPlatform::Spotify) => ValueCell::BrandedLink {
                label,
                url: spotify.spotify_link(url.path(), desktop_entries),
                glyph: spotify.glyph(),
            },
            Some(platform @ (SearchPlatform::YouTubeMusic | SearchPlatform::Bandcamp)) => {
                ValueCell::BrandedLink {
                    label,
                    url: url.to_string(),
                    glyph: platform.glyph(),
                }
            }
            None => ValueCell::Link {
                label,
                url: url.to_string(),
            },
        };
        metadata_entries.push(LabeledValue::new("Source", link));
    }
    metadata_entries
}

fn playback_rows(media: &Media, now: Instant) -> Vec<LabeledValue> {
    let progress = media.progress;
    let status = media.status;
    let duration = |key, duration: Option<Duration>| {
        duration.map(|duration| LabeledValue::new(key, ValueCell::duration(duration)))
    };
    [
        LabeledValue::new("Player", media.identity.as_str()),
        LabeledValue::new("State", status.label()),
    ]
    .into_iter()
    .chain(
        [
            duration("Played", progress.played(status, now)),
            duration("Remaining", progress.remaining(status, now)),
            duration("Length", progress.length()),
        ]
        .into_iter()
        .flatten(),
    )
    .collect()
}

fn track_section(media: &Media, desktop_entries: &DesktopEntries, now: Instant) -> SectionBody {
    SectionBody::from(dictionary_table(
        metadata_rows(media, desktop_entries)
            .into_iter()
            .chain(playback_rows(media, now)),
    ))
}

pub struct TrackSearch {
    pub media: Media,
}

impl From<&Media> for TrackSearch {
    fn from(media: &Media) -> Self {
        TrackSearch {
            media: media.clone(),
        }
    }
}

fn track_search_section(search: &TrackSearch, desktop_entries: &DesktopEntries) -> SectionBody {
    match &search.media.title {
        TrackTitle::Titled(title) => search_section(title, &search.media, desktop_entries),
        TrackTitle::Untitled => SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("the track has no title to search for".into()),
        },
    }
}

fn search_section(title: &str, media: &Media, desktop_entries: &DesktopEntries) -> SectionBody {
    let query = media
        .joined_artists()
        .map_or_else(|| title.to_owned(), |artists| format!("{artists} {title}"));
    let playing_on = match &media.url {
        TrackSource::Located(url) => SearchPlatform::hosting(url),
        TrackSource::Unlocated => None,
    };
    let links: Vec<LabeledValue> = SearchPlatform::ALL
        .into_iter()
        .filter(move |platform| Some(*platform) != playing_on)
        .map(move |platform| {
            LabeledValue::new(
                platform.name(),
                ValueCell::BrandedLink {
                    label: query.clone(),
                    url: platform.url(&query, desktop_entries),
                    glyph: platform.glyph(),
                },
            )
        })
        .collect();
    SectionBody::from(dictionary_table(links))
}

pub(in crate::media_menu::media_group) fn track_hover_card(
    player_snapshot: &LatestSourceValue<Media>,
    desktop_entries: &DesktopEntries,
    clock: Clock,
) -> [Section; 2] {
    [
        player_snapshot.section(|media| track_section(media, desktop_entries, clock.instant)),
        player_snapshot.titled_section("Search", |player_snapshot_value| {
            let search = &TrackSearch::from(player_snapshot_value);
            track_search_section(search, desktop_entries)
        }),
    ]
}
