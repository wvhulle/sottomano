use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::ControlledValue,
    press_actions::{MouseGesture, PressAction},
    theming::text_color,
};
use iced::{
    Element, Subscription, Task,
    widget::{Space, container, text::Wrapping},
};
use sottomano_compositor_model::{
    compositor_requests::CompositorRequest, program_launches::ProgramLaunch,
};
use sottomano_panel_nodes::{
    group_indicators::{
        group_notices::{ActionableShellNotice, ShellNotice},
        node_tree::{
            ChildEvent, ChildState, GestureResponse, IndicatorNode, Liveness, NodeAction,
            NodeGestures, NodeValue, PressStates, SectionNode,
            panel_node::PanelNode,
            press_states::{PressNode, PressOffer},
        },
    },
    group_menus::group_menu_state::GroupMenuMessage,
    menu_update::ShellRequest,
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{SourceDelivery, logged_failure_task, source_subscription},
        clock::Clock,
    },
    glyph_icons::icon_glyph::IconGlyph,
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::clipboard_indicators::ClipboardIndicatorKey,
    menu_handles::menu_group_keys::SessionGroupKey,
    shell_theme::themed_text::panel_text,
};
use sottomano_system_commands::desktop_windows_apps::{
    clipboard_share_command::share_copied_text,
    default_browser_search::{DefaultBrowserSearchError, default_browser_search_launch},
    virtual_keyboard_typing::type_into_focused_field,
};
use sottomano_system_readings::{
    desktop_notifications::spec_hints::SoundRequest,
    desktop_windows_apps::clipboard_selection_watch::{
        ClipboardSelectionWatchSource, CopiedSelection, WatchedSelection, secret_text::CopiedSecret,
    },
};
use sottomano_toml_config::{Config, notification_categories::NotificationCategory};

use super::{
    ClipboardGroup,
    copied_content_preview::{
        CopiedContentKind, PREVIEW_WIDTH_PX, copied_content_preview, copy_toast_actions,
        copy_toast_body, text_block, type_actions,
    },
};

const COPY_TOAST_SUMMARY: &str = "Copied";
const CLIPBOARD_TITLE: &str = "Clipboard";

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CurrentClipboardSection {
    Contents,
}

pub struct CurrentClipboard {
    pub state: ChildState,
    pub selection: LatestSourceValue<ClipboardSelectionWatchSource>,
    pub sections: BTreeMap<CurrentClipboardSection, SectionNode<CurrentClipboard>>,
    pub press_states: PressStates<CurrentClipboard, ()>,
}

#[derive(Debug, Clone)]
pub enum CurrentClipboardMessage {
    Watched(SourceDelivery<ClipboardSelectionWatchSource>),
    ShowCopyToast,
    TypeCopiedText,
    Open(String),
    Search(String),
    SearchLaunchResolved(Result<ProgramLaunch, DefaultBrowserSearchError>),
    Share(Vec<String>),
}

impl Default for CurrentClipboard {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            selection: LatestSourceValue::default(),
            sections: BTreeMap::from([(
                CurrentClipboardSection::Contents,
                SectionNode::<CurrentClipboard>::listed(
                    CLIPBOARD_TITLE,
                    |node, (), _config, _clock| {
                        node.selection
                            .titled_section(CLIPBOARD_TITLE, clipboard_section)
                    },
                ),
            )]),
            press_states: PressStates {
                current: |_node, ()| PressOffer::Offered(()),
                presses: BTreeMap::from([(
                    (),
                    vec![PressNode {
                        gesture: MouseGesture::LeftClick,
                        does: "Show the copy toast",
                        respond: |_node, (), (), _config| {
                            GestureResponse::Sends(CurrentClipboardMessage::ShowCopyToast)
                        },
                    }],
                )]),
            },
        }
    }
}

fn content_kind(watched: &WatchedSelection) -> CopiedContentKind {
    match watched {
        WatchedSelection::Copied(copied) => copied_content_preview(copied).kind,
        WatchedSelection::Secret(_) => CopiedContentKind::Secret,
        WatchedSelection::Empty => CopiedContentKind::OtherFormats,
    }
}

fn clipboard_section(watched: &WatchedSelection) -> SectionBody {
    match watched {
        WatchedSelection::Empty => SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("the clipboard is empty".into()),
        },
        WatchedSelection::Secret(CopiedSecret::NotText) => SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph(
                "a password manager marked the copied content secret".into(),
            ),
        },
        WatchedSelection::Secret(CopiedSecret::Text(secret)) => SectionBody {
            caption: Caption::Captioned(
                "A password manager marked the copied content secret.".into(),
            ),
            content: SectionContent::Table(dictionary_table([LabeledValue::new(
                "Copied",
                secret.masked(),
            )])),
        },
        WatchedSelection::Copied(copied) => {
            let preview = copied_content_preview(copied);
            SectionBody {
                caption: Caption::Uncaptioned,
                content: SectionContent::Table(dictionary_table([
                    LabeledValue::new("Copied", preview.headline),
                    LabeledValue::new("Detail", preview.detail),
                ])),
            }
        }
    }
}

impl CurrentClipboard {
    fn shared_text(&self) -> Option<&str> {
        match self.selection.get()? {
            WatchedSelection::Copied(CopiedSelection::Text { text, .. }) => Some(text),
            WatchedSelection::Copied(
                CopiedSelection::Image { .. } | CopiedSelection::Unpreviewed { .. },
            )
            | WatchedSelection::Empty
            | WatchedSelection::Secret(_) => None,
        }
    }

    fn typed_text(&self) -> Option<String> {
        match self.selection.get()? {
            WatchedSelection::Secret(CopiedSecret::Text(secret)) => Some(String::from(secret)),
            WatchedSelection::Secret(CopiedSecret::NotText) => None,
            WatchedSelection::Copied(_) | WatchedSelection::Empty => {
                self.shared_text().map(ToOwned::to_owned)
            }
        }
    }

    fn copy_toast(&self, config: &Config) -> NodeAction<CurrentClipboardMessage> {
        let Some(watched) = self.selection.get() else {
            return NodeAction::None;
        };
        let bodiless_notice = ShellNotice {
            sound: SoundRequest::Suppressed,
            ..ShellNotice::new(
                IndicatorGroupFamily::Clipboard,
                content_kind(watched).glyph(),
                COPY_TOAST_SUMMARY,
                NotificationCategory::Unspecified,
                GroupMenuMessage::expand_group(SessionGroupKey::Clipboard.into()),
            )
        };
        match watched {
            WatchedSelection::Empty => NodeAction::None,
            WatchedSelection::Copied(copied) => {
                NodeAction::NotifyWithActions(ActionableShellNotice {
                    notice: bodiless_notice.with_body(copy_toast_body(copied, &config.clipboard)),
                    action_buttons: copy_toast_actions(copied, &config.clipboard),
                })
            }
            WatchedSelection::Secret(CopiedSecret::Text(secret)) => {
                NodeAction::NotifyWithActions(ActionableShellNotice {
                    notice: bodiless_notice
                        .with_body(text_block(&secret.masked(), &config.clipboard)),
                    action_buttons: type_actions(&String::from(secret)),
                })
            }
            WatchedSelection::Secret(CopiedSecret::NotText) => {
                NodeAction::NotifyWithActions(ActionableShellNotice {
                    notice: bodiless_notice,
                    action_buttons: Vec::new(),
                })
            }
        }
    }

    fn handled(
        &mut self,
        message: CurrentClipboardMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<CurrentClipboardMessage> {
        match message {
            CurrentClipboardMessage::Watched(delivery) => {
                let announced_copy = !self.selection.awaits_first_value()
                    && matches!(
                        delivery,
                        Ok(WatchedSelection::Copied(_) | WatchedSelection::Secret(_))
                    );
                self.selection.receive(delivery, clock);
                if announced_copy {
                    self.copy_toast(config)
                } else {
                    NodeAction::None
                }
            }
            CurrentClipboardMessage::ShowCopyToast => self.copy_toast(config),
            CurrentClipboardMessage::TypeCopiedText => {
                let Some(typed_text) = self.typed_text() else {
                    return NodeAction::None;
                };
                NodeAction::Run(logged_failure_task(
                    "clipboard: type into the focused field".to_owned(),
                    type_into_focused_field(typed_text),
                ))
            }
            CurrentClipboardMessage::Search(searched_text) => NodeAction::Run(Task::perform(
                default_browser_search_launch(searched_text),
                CurrentClipboardMessage::SearchLaunchResolved,
            )),
            CurrentClipboardMessage::SearchLaunchResolved(Ok(search_launch)) => {
                NodeAction::from(search_launch)
            }
            CurrentClipboardMessage::SearchLaunchResolved(Err(search_failure)) => {
                tracing::warn!(error = %search_failure, "clipboard: cannot search in the default browser");
                NodeAction::None
            }
            CurrentClipboardMessage::Open(target) => NodeAction::Shell(ShellRequest::Compositor(
                CompositorRequest::Spawn(ProgramLaunch::new("xdg-open", [target])),
            )),
            CurrentClipboardMessage::Share(command) => {
                let Some(copied_text) = self.shared_text() else {
                    return NodeAction::None;
                };
                NodeAction::Run(logged_failure_task(
                    "clipboard: share command".to_owned(),
                    share_copied_text(command, copied_text.to_owned()),
                ))
            }
        }
    }
}

impl Display for CurrentClipboard {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        ClipboardIndicatorKey::CurrentClipboard.fmt(formatter)
    }
}

impl Index<CurrentClipboardSection> for CurrentClipboard {
    type Output = SectionNode<CurrentClipboard>;

    fn index(&self, section: CurrentClipboardSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for CurrentClipboard {
    type ChildKey = CurrentClipboardSection;
    type Child = SectionNode<CurrentClipboard>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ();
    type Message = CurrentClipboardMessage;

    fn child_keys(&self) -> impl Iterator<Item = CurrentClipboardSection> {
        self.sections.keys().copied()
    }
}

fn clipped_text<'node>(
    shown_text: String,
    config: &Config,
) -> Element<'node, CurrentClipboardMessage> {
    container(panel_text(&config.theme.font, shown_text).wrapping(Wrapping::None))
        .max_width(PREVIEW_WIDTH_PX)
        .clip(true)
        .into()
}

impl IndicatorNode<ClipboardGroup> for CurrentClipboard {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        CopiedContentKind::OtherFormats.glyph()
    }

    fn icon<'node>(
        &'node self,
        _input: (),
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, CurrentClipboardMessage> {
        self.selection
            .get()
            .map_or(CopiedContentKind::OtherFormats, content_kind)
            .glyph()
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        _input: (),
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, CurrentClipboardMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(&self.selection).view(config, |watched| {
            match watched {
                WatchedSelection::Copied(copied) => {
                    clipped_text(copied_content_preview(copied).headline, config)
                }
                WatchedSelection::Secret(CopiedSecret::Text(secret)) => {
                    clipped_text(secret.masked(), config)
                }
                WatchedSelection::Empty | WatchedSelection::Secret(CopiedSecret::NotText) => {
                    Space::new().into()
                }
            }
        }))
    }

    fn gestures<'node>(
        &'node self,
        input: (),
        config: &'node Config,
    ) -> NodeGestures<'node, CurrentClipboardMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }

    fn update(
        &mut self,
        message: CurrentClipboardMessage,
        _input: (),
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<CurrentClipboardMessage>> {
        self.handled(message, config, clock).map(ChildEvent::Node)
    }

    fn subscription(
        &self,
        _input: (),
        _liveness: Liveness,
        _config: &Config,
    ) -> Subscription<CurrentClipboardMessage> {
        source_subscription(ClipboardSelectionWatchSource).map(CurrentClipboardMessage::Watched)
    }
}
