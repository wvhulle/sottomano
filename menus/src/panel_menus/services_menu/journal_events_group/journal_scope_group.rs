use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::systemd_units_journal::{
    SystemdUnitScope, journal_coredumps::CoredumpEntry,
    journal_kernel_errors::RepeatedKernelMessage, journal_oom_kills::OomKillEntry,
    journal_service_errors::ServiceErrorEntry,
};
use sottomano_toml_config::Config;

use super::{
    JournalEventsInteraction, JournalEventsMessage, coredump_log::CoredumpLog,
    kernel_log::KernelLog, oom_kill_log::OomKillLog, service_errors::ServiceErrorLog,
};
use crate::group_indicators::{
    glyph_headline::GlyphHeadline,
    indicator_drawing::NodeIcon,
    panel_node::{ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode},
    subscribed_snapshot::SubscribedSnapshot,
};

pub struct JournalScopeGroup {
    pub(super) unit_scope: SystemdUnitScope,
    pub(super) kernel: SubscribedSnapshot<Vec<RepeatedKernelMessage>>,
    pub(super) service_errors: SubscribedSnapshot<Vec<ServiceErrorEntry>>,
    pub(super) coredumps: SubscribedSnapshot<Vec<CoredumpEntry>>,
    pub(super) oom_kills: SubscribedSnapshot<Vec<OomKillEntry>>,
}

impl JournalScopeGroup {
    pub(super) const fn family(&self) -> IndicatorGroupFamily {
        match self.unit_scope {
            SystemdUnitScope::SystemWide => IndicatorGroupFamily::SystemJournal,
            SystemdUnitScope::UserSession => IndicatorGroupFamily::UserJournal,
        }
    }
}

impl JournalScopeGroup {
    fn scope_glyph(&self) -> IconGlyph {
        match self.unit_scope {
            SystemdUnitScope::SystemWide => Phosphor::Scroll(Weight::Regular).into(),
            SystemdUnitScope::UserSession => Phosphor::UserList(Weight::Regular).into(),
        }
    }
}

impl<'model> PanelNode<'model> for &'model JournalScopeGroup {
    type Message = JournalEventsMessage;
    type Interaction = JournalEventsInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(self.family().title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(self.scope_glyph())
    }

    fn children(&self, _config: &'model Config, clock: Clock) -> Vec<ErasedNode<'model>> {
        let scope_group = *self;
        let now = clock.wall;
        vec![
            ErasedIndicator(KernelLog { scope_group, now }).into(),
            ErasedIndicator(ServiceErrorLog { scope_group, now }).into(),
            ErasedIndicator(CoredumpLog { scope_group, now }).into(),
            ErasedIndicator(OomKillLog { scope_group, now }).into(),
        ]
    }
}

impl<'model> IndicatorGroup<'model> for &'model JournalScopeGroup {
    type Headline = ErasedIndicator<GlyphHeadline>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(self.family())
    }

    fn headline(&self) -> ErasedIndicator<GlyphHeadline> {
        ErasedIndicator(GlyphHeadline {
            name: NodeName::fixed(self.family().title()),
            status: StatusLook::default(),
        })
    }
}
