use std::marker::PhantomData;

use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::icon_glyph::IconGlyph,
    hover_cards::hover_card_body::{Section, hover_card_source_delivery::SourceDelivery},
    indicator_group_identity::NodeName,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::SnapshotSource;
use sottomano_toml_config::{Config, severity::Severity};

use crate::{
    group_indicators::{
        indicator_drawing::NodeIcon,
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{Absence, Held, Indicator, PanelNode, Presence},
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

pub enum Staleness<S: SnapshotSource> {
    Current,
    StaleAfterFailure(S::Error),
}

pub enum AbsenceCause<S: SnapshotSource> {
    Awaiting,
    SourceAbsent,
    FetchFailed(S::Error),
}

impl<S: SnapshotSource> AbsenceCause<S> {
    #[must_use]
    pub fn shown_status_look(&self) -> StatusLook {
        match self {
            AbsenceCause::Awaiting => StatusLook {
                activity: Activity::Pending,
                ..StatusLook::default()
            },
            AbsenceCause::SourceAbsent => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
            AbsenceCause::FetchFailed(_) => StatusLook {
                activity: Activity::Off,
                severity: Severity::Critical,
            },
        }
    }

    #[must_use]
    pub fn source_state(&self) -> Section {
        match self {
            AbsenceCause::Awaiting => Section::source_state::<S>(SourceDelivery::Loading, ""),
            AbsenceCause::SourceAbsent => {
                Section::source_state::<S>(SourceDelivery::Failed, "not present on this system")
            }
            AbsenceCause::FetchFailed(fetch_failure) => {
                Section::source_state::<S>(SourceDelivery::Failed, fetch_failure.to_string())
            }
        }
    }
}

pub struct AbsentSource<'model, Source: SnapshotSource> {
    pub cause: &'model AbsenceCause<Source>,
    pub glyph: IconGlyph,
}

impl<'model, Source: SnapshotSource> PanelNode<'model> for AbsentSource<'model, Source> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(Source::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(self.glyph)
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        vec![self.cause.source_state()]
    }
}

impl<'model, Source: SnapshotSource> Indicator<'model> for AbsentSource<'model, Source> {
    type Reading = Source;

    fn reading(&self) -> Held<'model, Source> {
        Held::Absent(Absence {
            status_look: self.cause.shown_status_look(),
            presence: Presence::Listed,
        })
    }
}

pub struct AwaitingSource<Source: SnapshotSource> {
    pub glyph: IconGlyph,
    pub source: PhantomData<Source>,
}

impl<Source: SnapshotSource> PanelNode<'_> for AwaitingSource<Source> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(Source::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(self.glyph)
    }
}

impl<'model, Source: SnapshotSource> Indicator<'model> for AwaitingSource<Source> {
    type Reading = Source;

    fn reading(&self) -> Held<'model, Source> {
        Held::Absent(Absence {
            status_look: AbsenceCause::<Source>::Awaiting.shown_status_look(),
            presence: Presence::Listed,
        })
    }
}
