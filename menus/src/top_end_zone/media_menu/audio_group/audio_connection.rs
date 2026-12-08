use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{engaged_looks::status_glyph, menu_row_metrics::menu_metrics},
};
use sottomano_system_readings::{
    SnapshotSource,
    media_playback_audio::pipewire_audio::{AudioState, DeviceDescription},
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        node_tree::{
            CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
            NodeValue, PanelItem, PanelNode,
        },
        subscribed_snapshot::SubscribedSnapshot,
    },
    top_end_zone::media_menu::audio_group::DefaultChannel,
};

const AUDIO_STATE_GLYPH: Phosphor = Phosphor::Waveform(Weight::Regular);

pub struct AudioConnection {
    pub state: IndicatorState,
}

impl PanelNode for AudioConnection {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent SubscribedSnapshot<AudioState>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &'node Config,
            audio: &'node SubscribedSnapshot<AudioState>,
        ) -> Element<'node, NodeStateMessage> {
            NodeValue::from(audio).view(config, |_| Space::new().into())
        }

        fn icon_view<'node>(
            config: &Config,
            audio: &SubscribedSnapshot<AudioState>,
        ) -> Element<'node, NodeStateMessage> {
            match audio.failure() {
                Some(cause) => status_glyph(
                    IconGlyph::from(AUDIO_STATE_GLYPH),
                    cause.shown_status_look(),
                    config.theme.font.icon_size_px,
                ),
                None => IconGlyph::from(AUDIO_STATE_GLYPH)
                    .view(config.theme.font.icon_size_px, text_color),
            }
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config, from_parent))
                    .value(value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, from_parent))
                .value(value_view(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent),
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

impl CardedNode for AudioConnection {
    fn name(&self) -> NodeName {
        NodeName::fixed(AudioState::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let audio = from_parent;
        let device_text = |channel: &DefaultChannel| match channel {
            DefaultChannel::Resolved(levels) => match &levels.device {
                DeviceDescription::Described(device) => device.clone(),
                DeviceDescription::Undescribed => "unnamed device".to_owned(),
            },
            DefaultChannel::Unresolved => "none".to_owned(),
        };
        self.gestures(config, from_parent)
            .hover_card([audio.section(|audio_state| {
                SectionBody::from(dictionary_table([
                    LabeledValue::new("Output", device_text(&audio_state.sink)),
                    LabeledValue::new("Input", device_text(&audio_state.source)),
                ]))
            })])
    }
}
