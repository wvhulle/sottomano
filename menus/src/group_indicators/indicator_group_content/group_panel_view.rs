use corredo::{
    engagement::Engagement,
    orientation::Axis,
    panel_button::panel_button,
    popovers::NestedMenuOpenTrigger,
    transitions::{expand_transition, reveal},
};
use iced::{
    Alignment, Element, Padding,
    widget::{Row, container, mouse_area},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    desktop_panels::panel_screen_edge::panel_edge,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{HoverTarget, PanelPinOrigin, hoverable},
    indicator_group_identity::IndicatorGroupIdentity,
    shell_theme::{
        engaged_looks::glyph_looks,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_toml_config::{Config, screen_edges::Position, severity::Severity};

use super::{
    GroupEvent, HandleScrollForwarding, IndicatorGroupContent, IndicatorGroupExpansionMessage,
    IndicatorListing,
};
use crate::group_indicators::group_indicator::GroupIndicator;

impl<'view> IndicatorGroupContent<'view> {
    #[must_use]
    pub fn panel_view(
        self,
        config: &'view Config,
        panel_position: Position,
        clock: Clock,
    ) -> Element<'view, GroupEvent> {
        let listing = self.listing();
        self.view_events(listing, config, panel_position, clock)
    }

    #[must_use]
    pub fn view_events(
        self,
        listing: IndicatorListing<'view>,
        config: &'view Config,
        panel_position: Position,
        clock: Clock,
    ) -> Element<'view, GroupEvent> {
        if let IndicatorListing::Listed(listed_indicators) = &listing
            && listed_indicators.is_empty()
        {
            return self.nothing_listed_handle(config, panel_position);
        }
        let group_alert_severity = listing.highest_alert_severity();
        let listing = listing.map_indicators(GroupIndicator::alert_raised);
        let IndicatorGroupContent {
            group_identity,
            expansion,
            on_expansion,
            headline_indicator,
            scroll_forwarding,
            panel_pin,
            ..
        } = self;
        let headline_indicator = headline_indicator.raised_to(group_alert_severity);
        let handle_target = handle_hover_target(panel_pin, &group_identity);
        let expansion_event = move |message| GroupEvent::Interaction(on_expansion(message));
        let toggle = expansion_event(IndicatorGroupExpansionMessage::Toggle);
        let expansion_state = expansion.state;
        let expansion_duration = config.indicator_group_layout.expansion_duration;
        expand_transition(expansion_state, expansion_duration, move |reveal| {
            let handle = hoverable(
                NestedMenuOpenTrigger::Hover,
                panel_button(
                    |engagement| headline_indicator.handle_view(config, reveal, engagement),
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
        let dimmed_headline = headline_indicator.with_status_look(StatusLook {
            activity: Activity::Off,
            ..StatusLook::default()
        });
        let marker_looks = glyph_looks(
            Phosphor::Empty(Weight::Regular).into(),
            StatusLook {
                severity: Severity::Quiet,
                ..StatusLook::default()
            },
            config.theme.font.icon_size_px,
        );
        let dimmed_handle = |engagement: Engagement| {
            Row::with_children([
                dimmed_headline.handle_view(config, 0.0, engagement),
                marker_looks(engagement),
            ])
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
        };
        hoverable(
            NestedMenuOpenTrigger::Hover,
            panel_button(
                |engagement| dimmed_handle(engagement).into(),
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
    clock: Clock,
    panel_position: Position,
) -> Element<'view, GroupEvent> {
    Row::with_children(rows.into_iter().map(|indicator| {
        indicator.view(
            config,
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
