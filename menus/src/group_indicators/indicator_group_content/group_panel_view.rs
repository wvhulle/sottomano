use corredo::{
    orientation::Axis,
    panel_button::panel_button,
    popovers::NestedMenuOpenTrigger,
    theming::secondary_text_color,
    transitions::{expand_transition, reveal},
};
use iced::{
    Alignment, Element, Padding,
    widget::{Row, container, mouse_area},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    desktop_panels::panel_screen_edge::panel_edge,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{HoverTarget, PanelPinOrigin, hoverable},
    indicator_group_identity::IndicatorGroupIdentity,
    shell_theme::indicator_state::{Activity, IndicatorState},
};
use sottomano_toml_config::{Config, screen_edges::Position, severity::Severity};

use super::{
    GroupEvent, HandleScrollForwarding, IndicatorGroupContent, IndicatorGroupExpansionMessage,
    IndicatorListing,
};
use crate::group_indicators::group_indicator::GroupIndicator;

impl<'view> IndicatorGroupContent<'view> {
    #[must_use]
    pub fn view_events(
        self,
        config: &'view Config,
        panel_position: Position,
        clock: Clock,
    ) -> Element<'view, GroupEvent> {
        let content = self.alerts_shown();
        if let IndicatorListing::Listed(listed_indicators) = &content.listing
            && listed_indicators.is_empty()
        {
            return content.nothing_listed_handle(config, panel_position);
        }
        let IndicatorGroupContent {
            group_identity,
            group_title: _,
            expansion,
            on_expansion,
            headline_indicator,
            scroll_forwarding,
            listing,
            panel_pin,
            ..
        } = content;
        let handle_target = handle_hover_target(panel_pin, &group_identity);
        let expansion_event = move |message| GroupEvent::Interaction(on_expansion(message));
        let toggle = expansion_event(IndicatorGroupExpansionMessage::Toggle);
        let resting_activity = headline_indicator.face.icon.display_state().activity;
        let expansion_state = expansion.state;
        let expansion_duration = config.indicator_group_layout.expansion_duration;
        expand_transition(expansion_state, expansion_duration, move |reveal| {
            let handle = hoverable(
                NestedMenuOpenTrigger::Hover,
                panel_button(
                    headline_indicator.handle_view(config, reveal, resting_activity),
                    headline_indicator.handle_view(config, reveal, Activity::Engaged),
                    panel_edge(panel_position),
                )
                .opened(expansion_state)
                .on_press(toggle.clone())
                .into(),
                handle_target.clone(),
                GroupEvent::from,
            );
            let handle = match scroll_forwarding {
                HandleScrollForwarding::Forwarded(_) => {
                    let expansion_event = expansion_event.clone();
                    mouse_area(handle)
                        .on_scroll(move |delta| {
                            expansion_event(IndicatorGroupExpansionMessage::HandleScrolled(delta))
                        })
                        .into()
                }
                HandleScrollForwarding::NotForwarded => handle,
            };
            Row::new()
                .push(handle)
                .extend((reveal > 0.0).then(|| {
                    revealed_content(
                        config,
                        reveal,
                        indicators_row(
                            config,
                            &group_identity,
                            listing.iter(),
                            reveal,
                            clock,
                            panel_position,
                        ),
                    )
                }))
                .into()
        })
    }
    fn nothing_listed_handle(
        self,
        config: &'view Config,
        panel_position: Position,
    ) -> Element<'view, GroupEvent> {
        let IndicatorGroupContent {
            group_identity,
            headline_indicator,
            panel_pin,
            ..
        } = self;
        let dimmed_headline = headline_indicator.in_state(IndicatorState {
            activity: Activity::Off,
            severity: Severity::Normal,
        });
        let dimmed_handle = |nothing_listed_marker: Element<'view, GroupEvent>| {
            Row::with_children([
                dimmed_headline.handle_view(config, 0.0, Activity::Off),
                nothing_listed_marker,
            ])
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
        };
        let marker_view = || {
            IconGlyph::from(Phosphor::Empty(Weight::Regular))
                .view(config.theme.font.icon_size_px, secondary_text_color)
        };
        hoverable(
            NestedMenuOpenTrigger::Hover,
            panel_button(
                dimmed_handle(marker_view()),
                dimmed_handle(marker_view()),
                panel_edge(panel_position),
            )
            .into(),
            handle_hover_target(panel_pin, &group_identity),
            GroupEvent::from,
        )
    }
}

fn handle_hover_target(
    panel_pin: PanelPinOrigin,
    group_identity: &IndicatorGroupIdentity,
) -> HoverTarget {
    match panel_pin {
        PanelPinOrigin::Pinned(panel_pin) => HoverTarget::PinnedOnPanel(panel_pin),
        PanelPinOrigin::Unpinned => HoverTarget::GroupHeadline(Box::new(group_identity.clone())),
    }
}

fn indicators_row<'rows, 'view: 'rows>(
    config: &Config,
    group_identity: &IndicatorGroupIdentity,
    rows: impl IntoIterator<Item = &'rows GroupIndicator<'view>>,
    reveal: f32,
    clock: Clock,
    panel_position: Position,
) -> Element<'view, GroupEvent> {
    Row::with_children(rows.into_iter().map(|indicator| {
        indicator.view(
            config,
            reveal,
            clock,
            HoverTarget::Indicator(indicator.indicator_key(group_identity)),
            panel_position,
        )
    }))
    .spacing(config.theme.spacing.item_gap)
    .align_y(Alignment::Center)
    .into()
}

fn revealed_content<'view, Message: 'view>(
    config: &Config,
    reveal_fraction: f32,
    content: Element<'view, Message>,
) -> Element<'view, Message> {
    let gap = config.theme.spacing.item_gap;
    reveal(
        container(content).padding(Padding::ZERO.left(gap)),
        reveal_fraction,
        Axis::Horizontal,
    )
    .into()
}
