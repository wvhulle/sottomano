use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, IndicatorNode, NodeValue, Presence, SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_keys::login_session_indicators::LoginSessionIndicatorKey,
    shell_theme::themed_text::panel_text,
};
use sottomano_system_readings::{
    Source,
    login_session_presence::logind_session_facts::{SessionIdentity, SessionIdentitySource},
};
use sottomano_toml_config::Config;

use super::{LoginSessionGroup, LoginSessionInput, LoginSessionReading};

fn account_section(identity: &SessionIdentity) -> SectionBody {
    SectionBody {
        caption: Caption::Captioned(
            "The user this session runs as; everything above runs with its permissions.".into(),
        ),
        content: SectionContent::Table(dictionary_table([
            LabeledValue::new("User", identity.user.clone()),
            LabeledValue::new("User id", identity.uid.to_string()),
        ])),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AccountIndicatorSection {
    User,
}

pub struct AccountIndicator {
    pub state: ChildState,
    pub sections: BTreeMap<AccountIndicatorSection, SectionNode<AccountIndicator>>,
}

impl Default for AccountIndicator {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                AccountIndicatorSection::User,
                SectionNode::<AccountIndicator>::listed(
                    SessionIdentitySource::NAME,
                    |_node, input, _config, _clock| input.identity.section(account_section),
                ),
            )]),
        }
    }
}

impl Display for AccountIndicator {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        LoginSessionIndicatorKey::Account.fmt(formatter)
    }
}

impl Index<AccountIndicatorSection> for AccountIndicator {
    type Output = SectionNode<AccountIndicator>;

    fn index(&self, section: AccountIndicatorSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for AccountIndicator {
    type ChildKey = AccountIndicatorSection;
    type Child = SectionNode<AccountIndicator>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = LoginSessionInput<'parent>;
    type Message = LoginSessionReading;

    fn child_keys(&self) -> impl Iterator<Item = AccountIndicatorSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<LoginSessionGroup> for AccountIndicator {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: LoginSessionInput<'_>, _clock: Clock) -> Presence {
        input.identity_presence()
    }

    fn icon<'node>(
        &'node self,
        _input: LoginSessionInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, LoginSessionReading> {
        IconGlyph::from(Phosphor::User(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        input: LoginSessionInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, LoginSessionReading> {
        ControlledValue::Uncontrolled(NodeValue::from(input.identity).view(config, |identity| {
            if identity.user.is_empty() {
                Space::new().into()
            } else {
                panel_text(&config.theme.font, identity.user.clone()).into()
            }
        }))
    }
}
