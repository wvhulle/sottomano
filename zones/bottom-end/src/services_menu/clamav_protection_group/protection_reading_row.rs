use std::marker::PhantomData;

use chrono::{DateTime, Locale, Utc};
use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Alignment, Element, widget::row};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, NodeValue,
    PanelItem, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::Phosphor,
    hover_cards::{
        hover_card_body::{SectionBody, shown_hover_card::HoverCard},
        latest_source_value::LatestSourceValue,
        value_cells::ValueCell,
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
        themed_text::panel_text,
    },
};
use sottomano_system_readings::Source;
use sottomano_toml_config::Config;

pub trait ProtectionReading: Source {
    const GLYPH: Phosphor;

    fn reading_look(&self, clock: Clock) -> StatusLook;

    fn reading_text(&self, clock: Clock, locale: Locale) -> String;

    fn reading_section(&self) -> SectionBody;
}

pub enum UnixMoment {
    Dated(DateTime<Utc>),
    OutOfRange,
}

impl From<i64> for UnixMoment {
    fn from(unix_seconds: i64) -> Self {
        DateTime::from_timestamp(unix_seconds, 0).map_or(UnixMoment::OutOfRange, UnixMoment::Dated)
    }
}

impl From<UnixMoment> for ValueCell {
    fn from(moment: UnixMoment) -> Self {
        match moment {
            UnixMoment::Dated(at) => ValueCell::RelativeMoment(at),
            UnixMoment::OutOfRange => ValueCell::Blank,
        }
    }
}

pub struct ProtectionReadingRow<Reading> {
    pub state: IndicatorState,
    pub reading_kind: PhantomData<Reading>,
}

impl<Reading> From<IndicatorState> for ProtectionReadingRow<Reading> {
    fn from(state: IndicatorState) -> Self {
        Self {
            state,
            reading_kind: PhantomData,
        }
    }
}

fn reading_look<Reading: ProtectionReading>(
    latest: &LatestSourceValue<Reading>,
    clock: Clock,
) -> StatusLook {
    match NodeValue::from(latest) {
        NodeValue::Fresh(reading) | NodeValue::Stale(reading) => reading.reading_look(clock),
        NodeValue::Missing(cause) => cause.status_look(),
        NodeValue::Valueless => StatusLook::default(),
    }
}

impl<Reading: ProtectionReading> PanelNode for ProtectionReadingRow<Reading> {
    type Message = NodeStateMessage;
    type FromParent<'parent>
        = &'parent LatestSourceValue<Reading>
    where
        Self: 'parent;
    type ParentState<'parent>
        = &'parent GroupState
    where
        Self: 'parent;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node, Reading: ProtectionReading>(
            config: &'node Config,
            clock: Clock,
            latest: &'node LatestSourceValue<Reading>,
        ) -> Element<'node, NodeStateMessage> {
            NodeValue::from(latest).view(config, |reading| {
                panel_text(
                    &config.theme.font,
                    reading.reading_text(clock, config.calendar.locale),
                )
                .style(reading.reading_look(clock).text_style())
                .into()
            })
        }

        let look = reading_look(from_parent, clock);
        let icon_view =
            move || status_glyph(Reading::GLYPH.into(), look, config.theme.font.icon_size_px);
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view())
                    .value(value_view(config, clock, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(
                row![icon_view(), value_view(config, clock, from_parent)]
                    .spacing(config.theme.spacing.item_gap)
                    .align_y(Alignment::Center)
                    .into(),
            )
            .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, clock, from_parent),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
    }
}

impl<Reading: ProtectionReading> CardedNode for ProtectionReadingRow<Reading> {
    fn name(&self) -> NodeName {
        NodeName::fixed(Reading::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent)
            .hover_card([from_parent.section(ProtectionReading::reading_section)])
    }
}
