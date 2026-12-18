use std::{
    collections::{HashMap, hash_map::Entry},
    sync::Arc,
};

use corredo::{
    changing_text::{TextEffects, TextPresence, TransitionStyle, TransitioningText},
    theming::{TextFace, secondary_text_color, text_color},
};
use iced::{Color, Element, Task, widget::Space};
use sottomano_system_readings::{
    desktop_windows_apps::desktop_entries::DesktopEntries,
    theme_icons::{
        icon_requests::{IconRequest, RequestedIcon, ResolvedIcon, resolved_icons},
        icon_theme_setting::IconThemeSettingError,
        theme_directory_index::{
            ThemeDirectoryIndex, ThemeIndexError, indexed_icon_theme, xdg_icon_search_roots,
        },
    },
};
use sottomano_toml_config::Config;

use crate::{
    glyph_icons::icon_glyph::IconGlyph,
    icon_catalog::{icon_handle::IconHandle, pixmap_handles::PixmapHandles},
    shell_theme::themed_text::{hover_card_text_effects, resolved_text_face},
};

#[derive(Debug, Clone, PartialEq)]
pub struct DrawableIcon {
    pub handle: IconHandle,
    pub design_side_px: f32,
}

#[derive(Clone, Copy)]
pub struct DrawableIconSources<'sources> {
    pub icon_catalog: &'sources IconCatalog,
    pub pixmap_handles: &'sources PixmapHandles,
}

#[derive(Debug, Clone)]
pub enum CatalogIcon {
    Pending,
    Drawable(DrawableIcon),
    Missing,
    Unloadable,
}

#[derive(Debug, Clone)]
enum ThemeIndexing {
    Unnamed,
    SettingFailed,
    Indexing {
        theme_name: String,
    },
    Indexed {
        theme_name: String,
        theme_index: Arc<ThemeDirectoryIndex>,
    },
    IndexFailed {
        theme_name: String,
    },
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum IconThemeProblem {
    #[error(transparent)]
    Setting(IconThemeSettingError),
    #[error("cannot index the icon theme {theme_name}: {index_failure}")]
    Index {
        theme_name: String,
        index_failure: Arc<ThemeIndexError>,
    },
    #[error(
        "the icon theme {theme_name} inherits {}, which is not installed; icons only that theme provides are missing",
        .missing_themes.join(", ")
    )]
    MissingInherited {
        theme_name: String,
        missing_themes: Vec<String>,
    },
}

#[derive(Debug, Clone)]
pub enum ThemeReport {
    Unchanged,
    Healthy,
    Problem(IconThemeProblem),
}

pub struct CatalogUpdate {
    pub task: Task<CatalogMessage>,
    pub theme_report: ThemeReport,
}

#[derive(Debug, Clone, Copy)]
pub enum IconLookup<'catalog> {
    Drawable(&'catalog DrawableIcon),
    Pending,
    Missing,
}

impl IconLookup<'_> {
    #[must_use]
    pub fn shown(self, config: &Config) -> ShownIcon {
        match self {
            IconLookup::Drawable(drawable_icon) => ShownIcon::Drawable(drawable_icon.clone()),
            IconLookup::Pending => ShownIcon::Pending {
                effects: hover_card_text_effects(config.hover_cards.loading),
                face: resolved_text_face(&config.theme.font),
                highlight: Color::from(config.theme.palette.highlight.components),
            },
            IconLookup::Missing => ShownIcon::Missing,
        }
    }

    #[must_use]
    pub fn view<'view, Message: 'view>(
        self,
        side_px: f32,
        config: &Config,
    ) -> Element<'view, Message> {
        self.shown(config).view(side_px)
    }
}

#[derive(Debug, Clone)]
pub enum ShownIcon {
    Drawable(DrawableIcon),
    Pending {
        effects: TextEffects,
        face: TextFace,
        highlight: Color,
    },
    Missing,
}

impl ShownIcon {
    pub fn view<'view, Message: 'view>(&self, side_px: f32) -> Element<'view, Message> {
        match self {
            ShownIcon::Drawable(drawable_icon) => drawable_icon.handle.view(side_px),
            ShownIcon::Pending {
                effects,
                face,
                highlight,
            } => TransitioningText::new(
                Space::new().width(side_px).height(side_px),
                String::new(),
                TransitionStyle {
                    effects: *effects,
                    presence: TextPresence::Placeholder,
                    highlight: *highlight,
                },
                *face,
                secondary_text_color,
            )
            .into(),
            ShownIcon::Missing => IconGlyph::default().view(side_px, text_color),
        }
    }
}

#[derive(Debug, Clone)]
pub enum CatalogMessage {
    ThemeIndexed {
        generation: u64,
        theme_index: Arc<ThemeDirectoryIndex>,
    },
    IconsResolved {
        generation: u64,
        requested_icons: Vec<RequestedIcon>,
    },
    ThemeIndexFailed {
        generation: u64,
        index_failure: Arc<ThemeIndexError>,
    },
}

#[derive(Debug, Clone)]
pub struct IconCatalog {
    theme_index: ThemeIndexing,
    catalog_icons: HashMap<IconRequest, CatalogIcon>,
    generation: u64,
}

impl Default for IconCatalog {
    fn default() -> Self {
        Self {
            theme_index: ThemeIndexing::Unnamed,
            catalog_icons: HashMap::new(),
            generation: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SeededIcon {
    pub request: IconRequest,
    pub drawable_icon: DrawableIcon,
}

impl FromIterator<SeededIcon> for IconCatalog {
    fn from_iter<SeededIcons: IntoIterator<Item = SeededIcon>>(seeded_icons: SeededIcons) -> Self {
        Self {
            catalog_icons: seeded_icons
                .into_iter()
                .map(|seeded_icon| {
                    (
                        seeded_icon.request,
                        CatalogIcon::Drawable(seeded_icon.drawable_icon),
                    )
                })
                .collect(),
            ..Self::default()
        }
    }
}

impl CatalogIcon {
    fn outdated(self) -> Self {
        match self {
            CatalogIcon::Drawable(drawable_icon) => CatalogIcon::Drawable(drawable_icon),
            CatalogIcon::Pending | CatalogIcon::Missing | CatalogIcon::Unloadable => {
                CatalogIcon::Pending
            }
        }
    }
}

impl From<ResolvedIcon> for CatalogIcon {
    fn from(resolved: ResolvedIcon) -> Self {
        match resolved {
            ResolvedIcon::Loaded(loaded_icon) => CatalogIcon::Drawable(DrawableIcon {
                handle: IconHandle::from(&loaded_icon.drawing),
                design_side_px: loaded_icon.design_side_px,
            }),
            ResolvedIcon::Missing => CatalogIcon::Missing,
            ResolvedIcon::Unloadable(_) => CatalogIcon::Unloadable,
        }
    }
}

impl IconCatalog {
    #[must_use]
    pub fn drawable_icon(&self, request: &IconRequest) -> IconLookup<'_> {
        match self.catalog_icons.get(request) {
            Some(CatalogIcon::Drawable(drawable_icon)) => IconLookup::Drawable(drawable_icon),
            Some(CatalogIcon::Missing | CatalogIcon::Unloadable) => IconLookup::Missing,
            Some(CatalogIcon::Pending) | None => IconLookup::Pending,
        }
    }

    pub fn refresh(&mut self) -> Task<CatalogMessage> {
        match &self.theme_index {
            ThemeIndexing::Unnamed | ThemeIndexing::SettingFailed => Task::none(),
            ThemeIndexing::Indexing { theme_name }
            | ThemeIndexing::Indexed { theme_name, .. }
            | ThemeIndexing::IndexFailed { theme_name } => self.reindex(theme_name.clone()),
        }
    }

    pub fn fail_setting(&mut self, setting_failure: IconThemeSettingError) -> ThemeReport {
        self.generation += 1;
        self.theme_index = ThemeIndexing::SettingFailed;
        self.mark_all_missing();
        ThemeReport::Problem(IconThemeProblem::Setting(setting_failure))
    }

    fn mark_all_missing(&mut self) {
        self.catalog_icons
            .values_mut()
            .for_each(|catalog_icon| *catalog_icon = CatalogIcon::Missing);
    }

    pub fn reindex(&mut self, theme_name: String) -> Task<CatalogMessage> {
        self.generation += 1;
        self.theme_index = ThemeIndexing::Indexing {
            theme_name: theme_name.clone(),
        };
        self.catalog_icons = self
            .catalog_icons
            .drain()
            .map(|(request, catalog_icon)| (request, catalog_icon.outdated()))
            .collect();
        let generation = self.generation;
        Task::perform(
            indexed_icon_theme(theme_name, xdg_icon_search_roots()),
            move |indexing| match indexing {
                Ok(theme_index) => CatalogMessage::ThemeIndexed {
                    generation,
                    theme_index: Arc::new(theme_index),
                },
                Err(index_failure) => CatalogMessage::ThemeIndexFailed {
                    generation,
                    index_failure: Arc::new(index_failure),
                },
            },
        )
    }

    pub fn request(
        &mut self,
        requests: impl IntoIterator<Item = IconRequest>,
        desktop_entries: &Arc<DesktopEntries>,
    ) -> Task<CatalogMessage> {
        let unseen_requests: Vec<IconRequest> = requests
            .into_iter()
            .filter(|request| match self.catalog_icons.entry(request.clone()) {
                Entry::Vacant(vacant_entry) => {
                    vacant_entry.insert(match self.theme_index {
                        ThemeIndexing::SettingFailed | ThemeIndexing::IndexFailed { .. } => {
                            CatalogIcon::Missing
                        }
                        ThemeIndexing::Unnamed
                        | ThemeIndexing::Indexing { .. }
                        | ThemeIndexing::Indexed { .. } => CatalogIcon::Pending,
                    });
                    true
                }
                Entry::Occupied(_) => false,
            })
            .collect();
        self.resolve(unseen_requests, desktop_entries)
    }

    pub fn update(
        &mut self,
        message: CatalogMessage,
        desktop_entries: &Arc<DesktopEntries>,
    ) -> CatalogUpdate {
        match message {
            CatalogMessage::ThemeIndexed {
                generation,
                theme_index,
            } if generation == self.generation => {
                let ThemeIndexing::Indexing { theme_name } = &self.theme_index else {
                    return CatalogUpdate {
                        task: Task::none(),
                        theme_report: ThemeReport::Unchanged,
                    };
                };
                let theme_name = theme_name.clone();
                let theme_report = match theme_index.missing_themes.as_slice() {
                    [] => ThemeReport::Healthy,
                    missing_themes => ThemeReport::Problem(IconThemeProblem::MissingInherited {
                        theme_name: theme_name.clone(),
                        missing_themes: missing_themes.to_vec(),
                    }),
                };
                self.theme_index = ThemeIndexing::Indexed {
                    theme_name,
                    theme_index,
                };
                let known_requests = self.catalog_icons.keys().cloned().collect();
                CatalogUpdate {
                    task: self.resolve(known_requests, desktop_entries),
                    theme_report,
                }
            }
            CatalogMessage::IconsResolved {
                generation,
                requested_icons,
            } if generation == self.generation => {
                requested_icons.into_iter().for_each(|requested_icon| {
                    self.catalog_icons.insert(
                        requested_icon.request,
                        CatalogIcon::from(requested_icon.resolved),
                    );
                });
                CatalogUpdate {
                    task: Task::none(),
                    theme_report: ThemeReport::Unchanged,
                }
            }
            CatalogMessage::ThemeIndexFailed {
                generation,
                index_failure,
            } if generation == self.generation => {
                let ThemeIndexing::Indexing { theme_name } = &self.theme_index else {
                    return CatalogUpdate {
                        task: Task::none(),
                        theme_report: ThemeReport::Unchanged,
                    };
                };
                let theme_name = theme_name.clone();
                self.theme_index = ThemeIndexing::IndexFailed {
                    theme_name: theme_name.clone(),
                };
                self.mark_all_missing();
                CatalogUpdate {
                    task: Task::none(),
                    theme_report: ThemeReport::Problem(IconThemeProblem::Index {
                        theme_name,
                        index_failure,
                    }),
                }
            }
            CatalogMessage::ThemeIndexed { .. }
            | CatalogMessage::IconsResolved { .. }
            | CatalogMessage::ThemeIndexFailed { .. } => CatalogUpdate {
                task: Task::none(),
                theme_report: ThemeReport::Unchanged,
            },
        }
    }

    fn resolve(
        &self,
        requests: Vec<IconRequest>,
        desktop_entries: &Arc<DesktopEntries>,
    ) -> Task<CatalogMessage> {
        let ThemeIndexing::Indexed { theme_index, .. } = &self.theme_index else {
            return Task::none();
        };
        if requests.is_empty() {
            return Task::none();
        }
        let generation = self.generation;
        Task::perform(
            resolved_icons(
                Arc::clone(theme_index),
                Arc::clone(desktop_entries),
                requests,
            ),
            move |requested_icons| CatalogMessage::IconsResolved {
                generation,
                requested_icons,
            },
        )
    }
}
