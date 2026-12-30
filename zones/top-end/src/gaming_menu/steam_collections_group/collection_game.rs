use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use bytesize::ByteSize;
use corredo::{
    popovers::ControlledValue,
    press_actions::{MouseGesture, PressAction},
};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    node_tree::{
        ChildState, GestureResponse, IndicatorNode, NodeGestures, Presence, PressStates,
        SectionNode,
        panel_node::PanelNode,
        press_states::{PressNode, PressOffer},
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{icon_glyph::IconGlyph, simple_icons::SimpleIcon},
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_keys::steam_library_indicators::SteamAppKey,
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::StatusLook,
};
use sottomano_toml_config::Config;
use uom::si::f64::Ratio;

use super::{
    super::steam_library_entries::{installed_entry, library_share, steam_game_icon_request},
    hand_picked_collection::{CollectionInput, HandPickedCollection, OpenGamePage},
};

pub struct CollectionGame {
    pub state: ChildState,
    pub app: SteamAppKey,
    pub sections: BTreeMap<CollectionGameSection, SectionNode<CollectionGame>>,
    pub press_states: PressStates<CollectionGame, ()>,
}

impl CollectionGame {
    pub(crate) fn listed_sections() -> BTreeMap<CollectionGameSection, SectionNode<CollectionGame>>
    {
        BTreeMap::from([(
            CollectionGameSection::Installed,
            SectionNode::<CollectionGame>::listed("Installed", |node, input, config, _clock| {
                input
                    .library
                    .titled_section("Installed", |_| node.installed_body(input, config))
            }),
        )])
    }

    pub(crate) fn listed_presses() -> PressStates<CollectionGame, ()> {
        PressStates {
            current: |_node, _input| PressOffer::Offered(()),
            presses: BTreeMap::from([(
                (),
                vec![PressNode {
                    gesture: MouseGesture::LeftClick,
                    does: "open this game's page in Steam",
                    respond: |node: &CollectionGame, (), _input, _config| {
                        GestureResponse::Sends(OpenGamePage {
                            app_id: node.app.app_id,
                        })
                    },
                }],
            )]),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CollectionGameSection {
    Installed,
}

impl From<SteamAppKey> for CollectionGame {
    fn from(app: SteamAppKey) -> Self {
        Self {
            state: ChildState::default(),
            app,
            sections: Self::listed_sections(),
            press_states: Self::listed_presses(),
        }
    }
}

impl CollectionGame {
    fn share_of_library(&self, input: CollectionInput<'_>) -> Option<Ratio> {
        let entry = installed_entry(input.library, self.app.app_id)?;
        Some(library_share(entry.installed_app, input.library.get()?))
    }

    fn installed_body(&self, input: CollectionInput<'_>, config: &Config) -> SectionBody {
        let locale = config.calendar.locale;
        let share = self.share_of_library(input).map(|share| {
            LabeledValue::new(
                "Share of library",
                Quantity::share(share).localized_text(locale),
            )
        });
        let Some(entry) = installed_entry(input.library, self.app.app_id) else {
            return SectionBody::from(dictionary_table([]));
        };
        let installed_app = entry.installed_app;
        SectionBody::from(dictionary_table(
            [
                LabeledValue::new(
                    "Folder",
                    installed_app.install_directory.display().to_string(),
                ),
                LabeledValue::new(
                    "Size",
                    Quantity::size(ByteSize::b(installed_app.size_on_disk_bytes))
                        .localized_text(locale),
                ),
            ]
            .into_iter()
            .chain(share)
            .chain([
                LabeledValue::new(
                    "Free on its drive",
                    Quantity::size(ByteSize::b(entry.folder_usage.free_bytes))
                        .localized_text(locale),
                ),
                LabeledValue::new("App id", installed_app.app_id.number.to_string()),
            ]),
        ))
    }
}

impl Display for CollectionGame {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        self.app.fmt(formatter)
    }
}

impl Index<CollectionGameSection> for CollectionGame {
    type Output = SectionNode<CollectionGame>;

    fn index(&self, section: CollectionGameSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for CollectionGame {
    type ChildKey = CollectionGameSection;
    type Child = SectionNode<CollectionGame>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = CollectionInput<'parent>;
    type Message = OpenGamePage;

    fn child_keys(&self) -> impl Iterator<Item = CollectionGameSection> {
        self.sections.keys().copied()
    }
}

impl CollectionGame {
    pub(crate) fn discovered_glyph() -> IconGlyph {
        SimpleIcon::Steam.into()
    }
}

impl IndicatorNode<HandPickedCollection> for CollectionGame {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: CollectionInput<'_>, _clock: Clock) -> Presence {
        match installed_entry(input.library, self.app.app_id) {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }
    fn node_glyph(&self) -> IconGlyph {
        Self::discovered_glyph()
    }

    fn icon<'node>(
        &'node self,
        input: CollectionInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, OpenGamePage> {
        input
            .icon_catalog
            .drawable_icon(&steam_game_icon_request(self.app.app_id))
            .view(config.theme.font.icon_size_px, config)
    }
    fn value<'node>(
        &'node self,
        input: CollectionInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, OpenGamePage> {
        match self.share_of_library(input) {
            Some(share) => ControlledValue::Uncontrolled(
                Gauge::new(
                    share,
                    StatusLook::default(),
                    config.theme.font.icon_size_px,
                    config.theme.line_widths.fill_gauges,
                )
                .live(share)
                .into(),
            ),
            None => ControlledValue::Absent,
        }
    }

    fn pinned_view<'node>(
        &'node self,
        input: CollectionInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, OpenGamePage> {
        self.icon(input, config, clock)
    }

    fn gestures<'node>(
        &'node self,
        input: CollectionInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, OpenGamePage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
