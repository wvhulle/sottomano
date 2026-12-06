use sottomano_surfaces::indicator_group_identity::NodeName;

use crate::{
    group_indicators::{
        glyph_headline::GlyphHeadline,
        indicator_drawing::NodeIcon,
        panel_node::{ErasedIndicator, IndicatorGroup, PanelNode, SharedSource},
    },
    panel_menus::{
        Clock, Config, IndicatorGroupFamily, IndicatorGroupIdentity,
        virtualization_menu::{
            ErasedNode, MicrovmGuestsGroup,
            microvm_guests_group::{
                MicrovmGuestsInteraction, PanelMenusMessage, PhantomData, Refresh,
                SourcePlaceholder, Subscription, microvm_glyph,
            },
        },
    },
};
impl<'model> PanelNode<'model> for &'model MicrovmGuestsGroup {
    type Message = PanelMenusMessage;
    type Interaction = MicrovmGuestsInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::MicrovmGuests.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(microvm_glyph())
    }

    fn source(&self, _config: &Config) -> Subscription<PanelMenusMessage> {
        MicrovmGuestsGroup::listing_sources()
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let microvm_guests = *self;
        let unit_nodes: Vec<ErasedNode<'model>> = match microvm_guests.units.get() {
            Some(units) => units
                .units
                .iter()
                .map(|unit| microvm_guests.unit_node(unit))
                .collect(),
            None => vec![
                ErasedIndicator(SourcePlaceholder {
                    snapshot: &microvm_guests.units,
                    glyph: microvm_glyph(),
                    refresh: Refresh::Unrefreshable,
                    source: PhantomData,
                })
                .into(),
            ],
        };
        unit_nodes
            .into_iter()
            .chain(microvm_guests.unmanaged_guest_nodes())
            .chain([SharedSource::listed("MicrovmGuests rows", move || {
                microvm_guests.guest_sources()
            })])
            .collect()
    }
}

impl<'model> IndicatorGroup<'model> for &'model MicrovmGuestsGroup {
    type Headline = ErasedIndicator<GlyphHeadline>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::MicrovmGuests)
    }

    fn headline(&self) -> ErasedIndicator<GlyphHeadline> {
        ErasedIndicator(GlyphHeadline {
            name: NodeName::fixed(IndicatorGroupFamily::MicrovmGuests.title()),
            status: self.shown_status_look(),
        })
    }
}
