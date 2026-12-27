use corredo::popovers::{MenuRow, MenuRowContent, MenuRowLayout};
use iced::{Alignment, Element, widget::Row};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CascadeGroup, DrawPlacement, NodeValue, PanelItem, PinState,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    menu_handles::node_key::NodeKey,
    shell_theme::{
        engaged_looks::{glyph_looks, status_glyph},
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_toml_config::Config;

use super::{AreaInput, HomeAssistantGroup, HomeAssistantMessage};

fn server_glyph() -> IconGlyph {
    Phosphor::House(Weight::Regular).into()
}

impl HomeAssistantGroup {
    fn status_look(&self) -> StatusLook {
        match self.home.get() {
            Some(_) => StatusLook::default(),
            None => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
        }
    }

    fn headline_view<'node>(
        &'node self,
        config: &'node Config,
    ) -> Element<'node, HomeAssistantMessage> {
        if self.login(config).is_err() {
            return panel_text(&config.theme.font, "not set up").into();
        }
        NodeValue::from(&self.home).view(config, |home| {
            let area_count = home.areas.len();
            panel_text(
                &config.theme.font,
                format!(
                    "{area_count} {}",
                    if area_count == 1 { "area" } else { "areas" }
                ),
            )
            .into()
        })
    }

    #[must_use]
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, HomeAssistantMessage>> {
        if self.area_groups.is_empty() {
            return vec![CascadeGroup {
                key: self.state.key.clone(),
                group_row: self.view(config, clock, DrawPlacement::GroupRow(layout)),
                rows: Vec::new(),
            }];
        }
        self.area_groups
            .iter()
            .map(|(placement, area_group)| {
                let placement = placement.clone();
                CascadeGroup::with_rows_when_open(
                    area_group.state.key.clone(),
                    area_group.view(
                        config,
                        clock,
                        DrawPlacement::GroupRow(layout),
                        AreaInput { home: &self.home },
                    ),
                    open_submenus,
                    || area_group.rows_view(config, clock, layout, AreaInput { home: &self.home }),
                )
                .map(move |message| HomeAssistantMessage::Area(placement.clone(), message))
            })
            .collect()
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, HomeAssistantMessage> {
        let icon_size = config.theme.font.icon_size_px;
        match placement {
            DrawPlacement::GroupRow(layout) | DrawPlacement::IndicatorRow(layout) => MenuRow::new(
                MenuRowContent::new(self.to_string())
                    .icon(glyph_looks(server_glyph(), self.status_look(), icon_size))
                    .value(self.headline_view(config))
                    .toggles(self.state.toggles(config, [])),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                let pinned_header = (self.state.pin == PinState::Pinned).then(|| {
                    PanelItem::new(status_glyph(server_glyph(), self.status_look(), icon_size))
                        .value(self.headline_view(config))
                        .group_view(&self.state, config)
                });
                Row::with_children(pinned_header.into_iter().chain(self.area_groups.iter().map(
                    |(area_placement, area_group)| {
                        area_group
                            .view(
                                config,
                                clock,
                                DrawPlacement::PanelItem,
                                AreaInput { home: &self.home },
                            )
                            .map(move |message| {
                                HomeAssistantMessage::Area(area_placement.clone(), message)
                            })
                    },
                )))
                .align_y(Alignment::Center)
                .into()
            }
            DrawPlacement::Handle(_) => status_glyph(server_glyph(), self.status_look(), icon_size),
        }
    }
}
