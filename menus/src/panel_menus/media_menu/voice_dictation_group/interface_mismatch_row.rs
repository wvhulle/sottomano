use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::LabeledValue,
    },
    shell_theme::status_look::Activity,
};
use sottomano_system_readings::{
    SnapshotSource,
    voice_dictation_input::notulist_dbus_interface_mismatch::NotulistInterfaceMismatch,
};
use sottomano_toml_config::severity::Severity;

use super::{VoiceDictationGroup, VoiceDictationSource};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::{
        media_menu::voice_dictation_group::VoiceDictationGroupNode, menu_routing::PanelMenusMessage,
    },
};

const MISMATCH_REMEDY: &str =
    "build sottomano and notulist against the same notulist-client revision";

pub(crate) const NOTULIST_INTERFACE_MISMATCH_FALLBACK_GLYPH: IconGlyph =
    IconGlyph::Phosphor(Phosphor::LinkBreak(Weight::Regular));

pub fn notulist_interface_mismatch_indicator(
    mismatch: &NotulistInterfaceMismatch,
) -> GroupIndicator<'_> {
    GroupIndicator::glyph_only(
        NotulistInterfaceMismatch::NAME,
        Phosphor::LinkBreak(Weight::Regular).into(),
    )
    .with_activity(Activity::Off)
    .with_severity(Severity::Critical)
    .with_hover_card(Box::new(move |_| {
        notulist_interface_mismatch_hover_card(mismatch)
    }))
}

pub fn notulist_interface_mismatch_hover_card(
    mismatch: &NotulistInterfaceMismatch,
) -> Vec<Section> {
    vec![Section::new(
        "Versions",
        dictionary_table(interface_mismatch_rows(mismatch)),
    )]
}

fn interface_mismatch_rows(mismatch: &NotulistInterfaceMismatch) -> [LabeledValue; 3] {
    let offered_description = if mismatch.offered_versions.is_empty() {
        "no version of this interface".to_owned()
    } else {
        mismatch.offered_versions.join(", ")
    };
    [
        LabeledValue::new("Expected", mismatch.expected_interface.clone()),
        LabeledValue::new("Offered", offered_description),
        LabeledValue::new("Fix", MISMATCH_REMEDY),
    ]
}

impl VoiceDictationGroup {
    pub(super) fn interface_mismatch_indicator_rows(&self) -> Vec<GroupIndicator<'_>> {
        self.interface_mismatch
            .indicator_rows(
                |held_snapshot| notulist_interface_mismatch_indicator(held_snapshot).when_shown(),
                NOTULIST_INTERFACE_MISMATCH_FALLBACK_GLYPH,
            )
            .into_iter()
            .map(|row| self.interface_mismatch_indicator(row))
            .collect()
    }

    fn interface_mismatch_indicator<'view>(
        &'view self,
        mismatch_indicator: GroupIndicator<'view>,
    ) -> GroupIndicator<'view> {
        mismatch_indicator
            .with_hover_card(Box::new(move |_| {
                self.interface_mismatch
                    .sections_described_by(notulist_interface_mismatch_hover_card)
            }))
            .refreshed_by(Self::refreshed_from(
                VoiceDictationSource::InterfaceMismatch,
            ))
    }
}

pub struct InterfaceMismatchRow<'model> {
    pub group: VoiceDictationGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for InterfaceMismatchRow<'model> {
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
