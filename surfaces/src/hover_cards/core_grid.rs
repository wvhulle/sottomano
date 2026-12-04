use corredo::theming::{SMALL_CORNER_RADIUS_PX, unlit_track_outline};
use iced::{
    Border, Color, Element, Length,
    widget::{Row, container, progress_bar},
};
use sottomano_toml_config::Config;
use uom::si::ratio::ratio;

use crate::{
    hover_cards::{
        PopupMessage,
        hover_card_body::hover_card_figure_payloads::{PhysicalCoreCells, ThreadCell},
    },
    shell_theme::status_look::StatusLook,
};

pub struct CoreCellGrid<'cores> {
    cores: &'cores [PhysicalCoreCells],
    config: &'cores Config,
}

impl<'cores> CoreCellGrid<'cores> {
    #[must_use]
    pub fn new(cores: &'cores [PhysicalCoreCells], config: &'cores Config) -> Self {
        Self { cores, config }
    }

    #[must_use]
    pub fn view(self) -> Element<'static, PopupMessage> {
        let gap = self.config.theme.spacing.item_gap;
        Row::with_children(self.cores.iter().map(|core| self.core_cell(core)))
            .spacing(gap)
            .into()
    }

    fn core_cell(&self, core: &PhysicalCoreCells) -> Element<'static, PopupMessage> {
        let side = self.config.theme.font.text_size_px;
        let outline_width = self.config.theme.line_widths.outlines_and_dividers;
        container(
            Row::with_children(core.threads.iter().map(|thread| thread_column(*thread)))
                .spacing(outline_width)
                .height(Length::Fill),
        )
        .padding(outline_width)
        .width(side)
        .height(side)
        .style(move |theme| container::Style {
            border: unlit_track_outline(theme, outline_width).rounded(SMALL_CORNER_RADIUS_PX),
            ..container::Style::default()
        })
        .into()
    }
}

fn thread_column(thread: ThreadCell) -> Element<'static, PopupMessage> {
    let bar_color = StatusLook {
        severity: thread.level,
        ..StatusLook::default()
    }
    .glyph_color();
    progress_bar(0.0..=1.0, thread.fill.get::<ratio>() as f32)
        .vertical()
        .length(Length::Fill)
        .girth(Length::Fill)
        .style(move |theme| progress_bar::Style {
            background: Color::TRANSPARENT.into(),
            bar: bar_color(theme).into(),
            border: Border::default(),
        })
        .into()
}
