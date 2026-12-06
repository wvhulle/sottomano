use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::simple_icons::SimpleIcon,
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::{LabeledValue, ValueCell},
    },
};
use sottomano_system_readings::wallpaper_place_article::unsplash_photo_article::{
    PhotoCaption, PhotoCredit, Wallpaper,
};

use super::WallpaperGroup;
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::{
        display_menu::wallpaper_group::WallpaperGroupNode, menu_routing::PanelMenusMessage,
    },
};

#[derive(Debug, Clone, PartialEq)]
pub struct Photo {
    pub(super) file_name: String,
    photographer: PhotoCredit,
    caption: PhotoCaption,
    url: String,
}

impl Photo {
    pub(super) fn indicator(&self) -> GroupIndicator<'_> {
        GroupIndicator::glyph_only("Wallpaper photo", SimpleIcon::Unsplash.into())
            .with_readout(IndicatorReadout {
                label: match &self.photographer {
                    PhotoCredit::Photographer(text) if !text.is_empty() => {
                        ReadoutLabel::Labeled(text.clone())
                    }
                    PhotoCredit::Photographer(_) | PhotoCredit::Uncredited => {
                        ReadoutLabel::Unlabeled
                    }
                },
                gauge: ReadoutGauge::Ungauged,
                badge: ReadoutBadge::Unbadged,
            })
            .with_hover_card(Box::new(move |_| self.hover_card()))
    }

    pub(super) fn hover_card(&self) -> Vec<Section> {
        vec![
            Section::new(
                "Photo",
                dictionary_table(
                    [
                        Some(LabeledValue::new("File", self.file_name.as_str())),
                        match &self.photographer {
                            PhotoCredit::Photographer(photographer) => {
                                Some(LabeledValue::new("Photographer", photographer.as_str()))
                            }
                            PhotoCredit::Uncredited => None,
                        },
                        Some(LabeledValue::new(
                            "Unsplash",
                            ValueCell::BrandedLink {
                                label: "photo page".to_owned(),
                                url: self.url.clone(),
                                glyph: SimpleIcon::Unsplash.into(),
                            },
                        )),
                    ]
                    .into_iter()
                    .flatten(),
                ),
            ),
            Section::new(
                "Caption",
                dictionary_table(match &self.caption {
                    PhotoCaption::Described(caption) => {
                        Some(LabeledValue::new(" ", caption.as_str()))
                    }
                    PhotoCaption::Undescribed => None,
                }),
            ),
        ]
    }
}

impl From<&Wallpaper> for Photo {
    fn from(wallpaper: &Wallpaper) -> Self {
        Self {
            file_name: wallpaper.file_name.clone(),
            photographer: wallpaper.photographer.clone(),
            caption: wallpaper.caption.clone(),
            url: wallpaper.photo_url.clone(),
        }
    }
}

impl WallpaperGroup {
    pub(super) fn photo_credit_rows(&self) -> Vec<GroupIndicator<'_>> {
        let Some(lookup) = self.lookup.get() else {
            return Vec::new();
        };
        vec![lookup.photo.indicator().with_hover_card(Box::new(move |_| {
            self.lookup.hover_card_with(lookup.photo.hover_card())
        }))]
    }
}

pub struct PhotoCreditRow<'model> {
    pub group: WallpaperGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for PhotoCreditRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        self.indicator.node_source(self.group.config)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        self.indicator
            .section_nodes(&self.key(), Liveness::Closed, self.group.config, clock)
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group.identity(),
            &self.group.title(),
            self.group.node_states,
            &self.children(clock),
            clock,
        )
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let Self { group, indicator } = *self;
        indicator.node_view(
            &group.identity(),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
