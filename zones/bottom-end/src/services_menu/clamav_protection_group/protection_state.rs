use chrono::{DateTime, Locale, Utc};
use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Alignment, Element, widget::row};
use protection_status_proxy::{
    DaemonState, ExpiringReduction, OnAccessState, ProtectionReductions, ReductionsReading,
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, NodeValue,
    PanelItem, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table, shown_hover_card::HoverCard},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_durations::relative_moment_text,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
        themed_text::panel_text,
    },
};
use sottomano_system_readings::clamav_protection::{
    lazaret_dbus_daemon_state::DaemonStateSource,
    lazaret_dbus_on_access_state::OnAccessStateSource,
    lazaret_dbus_protection_reductions::ReductionsReadingSource,
};
use sottomano_toml_config::{Config, severity::Severity};

pub const PROTECTION_STATE_NAME: &str = "Protection";

#[derive(Clone, Copy)]
pub struct ProtectionReadings<'parent> {
    pub daemon: &'parent LatestSourceValue<DaemonStateSource>,
    pub on_access: &'parent LatestSourceValue<OnAccessStateSource>,
    pub reductions: &'parent LatestSourceValue<ReductionsReadingSource>,
}

pub struct ProtectionStateIndicator {
    pub state: IndicatorState,
}

fn daemon_text(daemon_state: DaemonState) -> &'static str {
    match daemon_state {
        DaemonState::Answering => "answering",
        DaemonState::ActiveNotAnswering => "not answering",
        DaemonState::Stopped => "stopped",
        DaemonState::UnitStateUnknown => "unknown",
        DaemonState::NotSetUp => "not set up",
    }
}

fn daemon_severity(daemon_state: DaemonState) -> Severity {
    match daemon_state {
        DaemonState::Answering => Severity::Good,
        DaemonState::ActiveNotAnswering | DaemonState::Stopped => Severity::Critical,
        DaemonState::NotSetUp => Severity::Warning,
        DaemonState::UnitStateUnknown => Severity::Normal,
    }
}

fn on_access_text(on_access_state: OnAccessState) -> &'static str {
    match on_access_state {
        OnAccessState::Monitoring => "monitoring",
        OnAccessState::Stopped => "stopped",
        OnAccessState::UnitStateUnknown => "unknown",
        OnAccessState::NotSetUp => "not set up",
    }
}

fn on_access_severity(on_access_state: OnAccessState) -> Severity {
    match on_access_state {
        OnAccessState::Monitoring => Severity::Good,
        OnAccessState::Stopped | OnAccessState::NotSetUp => Severity::Warning,
        OnAccessState::UnitStateUnknown => Severity::Normal,
    }
}

fn reductions_severity(reductions_reading: &ReductionsReading) -> Severity {
    match reductions_reading {
        ReductionsReading::Read(protection_reductions)
            if protection_reductions.permanent.is_empty()
                && protection_reductions.expiring.is_empty() =>
        {
            Severity::Good
        }
        ReductionsReading::Read(_) => Severity::Warning,
        ReductionsReading::OverridesUnreadable => Severity::Normal,
    }
}

fn protection_look(readings: ProtectionReadings) -> StatusLook {
    match NodeValue::from(readings.daemon) {
        NodeValue::Fresh(daemon_state) | NodeValue::Stale(daemon_state) => StatusLook {
            severity: [
                daemon_severity(*daemon_state),
                readings
                    .on_access
                    .get()
                    .map_or(Severity::Normal, |on_access| on_access_severity(*on_access)),
                readings
                    .reductions
                    .get()
                    .map_or(Severity::Normal, reductions_severity),
            ]
            .into_iter()
            .max()
            .unwrap_or_default(),
            ..StatusLook::default()
        },
        NodeValue::Missing(cause) => cause.status_look(),
        NodeValue::Valueless => StatusLook::default(),
    }
}

fn reduced_text(
    protection_reductions: &ProtectionReductions,
    clock: Clock,
    locale: Locale,
) -> String {
    match protection_reductions
        .expiring
        .iter()
        .map(|expiring_reduction| expiring_reduction.restored_at)
        .min()
    {
        Some(restored_at) => format!(
            "reduced, restored {}",
            relative_moment_text(DateTime::<Utc>::from(restored_at), clock.utc(), locale)
        ),
        None => "reduced".to_owned(),
    }
}

fn protection_text(
    daemon_state: DaemonState,
    readings: ProtectionReadings,
    clock: Clock,
    locale: Locale,
) -> String {
    if daemon_state != DaemonState::Answering {
        return format!("daemon {}", daemon_text(daemon_state));
    }
    if let Some(ReductionsReading::Read(protection_reductions)) = readings.reductions.get()
        && (!protection_reductions.permanent.is_empty()
            || !protection_reductions.expiring.is_empty())
    {
        return reduced_text(protection_reductions, clock, locale);
    }
    match readings.on_access.get() {
        Some(OnAccessState::Monitoring) => "full".to_owned(),
        Some(on_access) => format!("on-access {}", on_access_text(*on_access)),
        None => format!("daemon {}", daemon_text(daemon_state)),
    }
}

fn reductions_section(reductions_reading: &ReductionsReading) -> SectionBody {
    match reductions_reading {
        ReductionsReading::Read(protection_reductions)
            if protection_reductions.permanent.is_empty()
                && protection_reductions.expiring.is_empty() =>
        {
            SectionBody::from(dictionary_table([LabeledValue::new(
                "Reduced settings",
                "none",
            )
            .level(Severity::Good)]))
        }
        ReductionsReading::Read(protection_reductions) => SectionBody::from(dictionary_table(
            protection_reductions
                .permanent
                .iter()
                .map(|setting| {
                    LabeledValue::new(format!("{setting} reduced"), "until changed back")
                        .level(Severity::Warning)
                })
                .chain(protection_reductions.expiring.iter().map(
                    |ExpiringReduction {
                         setting,
                         restored_at,
                     }| {
                        LabeledValue::new(
                            format!("{setting} restored"),
                            ValueCell::RelativeMoment(DateTime::<Utc>::from(*restored_at)),
                        )
                        .level(Severity::Warning)
                    },
                )),
        )),
        ReductionsReading::OverridesUnreadable => {
            SectionBody::from(dictionary_table([LabeledValue::new(
                "Reduced settings",
                "unreadable",
            )]))
        }
    }
}

impl PanelNode for ProtectionStateIndicator {
    type Message = NodeStateMessage;
    type FromParent<'parent> = ProtectionReadings<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &'node Config,
            clock: Clock,
            readings: ProtectionReadings<'node>,
        ) -> Element<'node, NodeStateMessage> {
            NodeValue::from(readings.daemon).view(config, |daemon_state| {
                panel_text(
                    &config.theme.font,
                    protection_text(*daemon_state, readings, clock, config.calendar.locale),
                )
                .style(protection_look(readings).text_style())
                .into()
            })
        }

        let look = protection_look(from_parent);
        let icon_view = move || {
            status_glyph(
                Phosphor::ShieldCheck(Weight::Regular).into(),
                look,
                config.theme.font.icon_size_px,
            )
        };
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

impl CardedNode for ProtectionStateIndicator {
    fn name(&self) -> NodeName {
        NodeName::fixed(PROTECTION_STATE_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent).hover_card([
            from_parent.daemon.section(|daemon_state| {
                SectionBody::from(dictionary_table([LabeledValue::new(
                    "Scanner daemon",
                    daemon_text(*daemon_state),
                )
                .level(daemon_severity(*daemon_state))]))
            }),
            from_parent.on_access.section(|on_access_state| {
                SectionBody::from(dictionary_table([LabeledValue::new(
                    "On-access scanning",
                    on_access_text(*on_access_state),
                )
                .level(on_access_severity(*on_access_state))]))
            }),
            from_parent.reductions.section(reductions_section),
        ])
    }
}
