use std::time::SystemTime;

use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::icon_glyph::IconGlyph,
    hover_cards::{HoverTarget, IndicatorKey, MouseGesture, PressAction},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity},
    notification_toasts::ongoing_toast::{OngoingKey, OngoingToast},
    shell_theme::indicator_state::{Activity, IndicatorState},
};
use sottomano_toml_config::{Config, screen_edges::Position, severity::Severity};

use super::{
    IndicatorGroupContent, IndicatorGroupExpansion, IndicatorGroupExpansionMessage,
    IndicatorListing,
};
use crate::{
    group_indicators::group_indicator::GroupIndicator, group_menus::group_menu_state::GroupMenuPin,
    panel_menus::agenda_menu::clock_group::ClockInteraction,
};

fn shown_state_indicator<'indicator>(shown_state: IndicatorState) -> GroupIndicator<'indicator> {
    GroupIndicator::glyph_only("Shown state reading", IconGlyph::default(), shown_state)
        .with_hover_card(Box::new(|_| Vec::new()))
}

fn group_showing(
    expansion: &IndicatorGroupExpansion,
    shown_state: IndicatorState,
) -> IndicatorGroupContent<'_> {
    IndicatorGroupContent::expandable(
        IndicatorGroupFamily::Weather,
        GroupIndicator::glyph_only(
            IndicatorGroupFamily::Weather.title(),
            IconGlyph::default(),
            IndicatorState {
                activity: Activity::On,
                severity: Severity::Normal,
            },
        ),
        expansion,
        ClockInteraction::Expansion,
        IndicatorListing::Listed(Vec::from([shown_state_indicator(shown_state)])),
    )
}

#[test]
fn a_critical_indicator_rises_onto_the_panel_without_a_toast() {
    let expansion = IndicatorGroupExpansion::default();
    let group = group_showing(
        &expansion,
        IndicatorState {
            activity: Activity::On,
            severity: Severity::Critical,
        },
    );
    assert_eq!(
        group.panel_raises(Severity::Critical),
        vec![GroupMenuPin::Item(IndicatorKey {
            group: IndicatorGroupIdentity::sole(IndicatorGroupFamily::Weather),
            name: "Shown state reading".into(),
        })]
    );
}

#[test]
fn a_warning_indicator_stays_in_its_menu_below_a_critical_threshold() {
    let expansion = IndicatorGroupExpansion::default();
    let group = group_showing(
        &expansion,
        IndicatorState {
            activity: Activity::On,
            severity: Severity::Warning,
        },
    );
    assert_eq!(group.panel_raises(Severity::Critical), Vec::new());
    assert_eq!(group.listing.highest_alert_severity(), Severity::Warning);
}

#[test]
fn an_indicator_card_lists_the_current_press() {
    let expansion = IndicatorGroupExpansion::default();
    let group_pressing = |description| {
        IndicatorGroupContent::expandable(
            IndicatorGroupFamily::VpnTunnels,
            GroupIndicator::glyph_only(
                IndicatorGroupFamily::VpnTunnels.title(),
                IconGlyph::default(),
                IndicatorState {
                    activity: Activity::On,
                    severity: Severity::Normal,
                },
            ),
            &expansion,
            ClockInteraction::Expansion,
            IndicatorListing::Listed(Vec::from([shown_state_indicator(IndicatorState {
                activity: Activity::On,
                severity: Severity::Normal,
            })
            .on_press(
                description,
                ClockInteraction::Expansion(IndicatorGroupExpansionMessage::Toggle),
            )])),
        )
    };
    let indicator_key = IndicatorKey {
        group: IndicatorGroupIdentity::sole(IndicatorGroupFamily::VpnTunnels),
        name: "Shown state reading".into(),
    };
    let listed_actions = |description| {
        let group = group_pressing(description);
        assert!(
            group
                .hover_card(
                    &HoverTarget::Indicator(indicator_key.clone()),
                    Clock::real()
                )
                .is_some()
        );
        group
            .indicator(&indicator_key)
            .map(GroupIndicator::press_actions)
    };
    assert_eq!(
        listed_actions("connect the VPN"),
        Some(vec![PressAction::new(
            MouseGesture::LeftClick,
            "connect the VPN"
        )])
    );
    assert_eq!(
        listed_actions("disconnect the VPN"),
        Some(vec![PressAction::new(
            MouseGesture::LeftClick,
            "disconnect the VPN"
        )])
    );
}

#[test]
fn an_empty_group_keeps_its_panel_handle() {
    let expansion = IndicatorGroupExpansion::default();
    let config = Config::default();
    let empty_group = IndicatorGroupContent::expandable(
        IndicatorGroupFamily::Weather,
        GroupIndicator::glyph_only(
            IndicatorGroupFamily::Weather.title(),
            IconGlyph::default(),
            IndicatorState {
                activity: Activity::On,
                severity: Severity::Normal,
            },
        ),
        &expansion,
        ClockInteraction::Expansion,
        IndicatorListing::Listed(Vec::new()),
    );
    assert_eq!(
        empty_group
            .hover_card(
                &HoverTarget::GroupHeadline(Box::new(IndicatorGroupIdentity::sole(
                    IndicatorGroupFamily::Weather
                ))),
                Clock::real(),
            )
            .map(|hover_card| hover_card.sections.len()),
        Some(0)
    );
    let _panel_handle = empty_group.view_events(&config, Position::Top, Clock::real());
}

#[test]
fn an_ongoing_toast_raises_an_idle_indicator_alert_severity() {
    let toasting_indicator = shown_state_indicator(IndicatorState {
        activity: Activity::On,
        severity: Severity::Normal,
    })
    .ongoing_toasts([OngoingToast::new(
        "Shown state reading".into(),
        OngoingKey::ConfigFile,
        Severity::Critical,
        "Failed".into(),
        SystemTime::UNIX_EPOCH,
        ClockInteraction::Expansion(IndicatorGroupExpansionMessage::Toggle),
    )]);
    assert_eq!(toasting_indicator.alert_severity(), Severity::Critical);
    let expansion = IndicatorGroupExpansion::default();
    let shown_group = IndicatorGroupContent::expandable(
        IndicatorGroupFamily::Weather,
        shown_state_indicator(IndicatorState {
            activity: Activity::On,
            severity: Severity::Normal,
        }),
        &expansion,
        ClockInteraction::Expansion,
        IndicatorListing::Listed(Vec::from([toasting_indicator])),
    )
    .alerts_shown();
    assert_eq!(
        shown_group.headline_indicator.face.icon.display_state(),
        IndicatorState {
            activity: Activity::On,
            severity: Severity::Critical
        }
    );
    assert!(
        shown_group
            .listing
            .iter()
            .all(|indicator| indicator.face.icon.display_state()
                == IndicatorState {
                    activity: Activity::On,
                    severity: Severity::Critical
                })
    );
}

#[test]
fn a_good_indicator_turns_its_idle_headline_good() {
    let expansion = IndicatorGroupExpansion::default();
    let shown_group = group_showing(
        &expansion,
        IndicatorState {
            activity: Activity::On,
            severity: Severity::Good,
        },
    )
    .alerts_shown();
    assert_eq!(shown_group.listing.highest_alert_severity(), Severity::Good);
    assert_eq!(
        shown_group.headline_indicator.face.icon.display_state(),
        IndicatorState {
            activity: Activity::On,
            severity: Severity::Good
        }
    );
}

#[test]
fn a_warning_outranks_a_good_indicator_in_the_headline() {
    let expansion = IndicatorGroupExpansion::default();
    let shown_group = IndicatorGroupContent::expandable(
        IndicatorGroupFamily::Weather,
        shown_state_indicator(IndicatorState {
            activity: Activity::On,
            severity: Severity::Normal,
        }),
        &expansion,
        ClockInteraction::Expansion,
        IndicatorListing::Listed(Vec::from([
            shown_state_indicator(IndicatorState {
                activity: Activity::On,
                severity: Severity::Good,
            }),
            shown_state_indicator(IndicatorState {
                activity: Activity::On,
                severity: Severity::Warning,
            }),
        ])),
    )
    .alerts_shown();
    assert_eq!(
        shown_group.headline_indicator.face.icon.display_state(),
        IndicatorState {
            activity: Activity::On,
            severity: Severity::Warning
        }
    );
}

#[test]
fn raising_a_pending_headline_keeps_it_pending() {
    let raised_headline = shown_state_indicator(IndicatorState {
        activity: Activity::Pending,
        severity: Severity::Normal,
    })
    .raised_to(Severity::Warning);
    assert_eq!(
        raised_headline.face.icon.display_state(),
        IndicatorState {
            activity: Activity::Pending,
            severity: Severity::Warning
        }
    );
}
