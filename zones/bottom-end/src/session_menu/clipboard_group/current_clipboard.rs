use std::{borrow::Cow, iter::once};

use corredo::{
    popovers::{MenuRow, MenuRowContent},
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
            CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
            NodeGesture, NodeGestures, NodeStateMessage, NodeValue, PanelItem, PanelNode,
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
    hover_cards::{
        MouseGesture,
        hover_card_body::{
            Caption, SectionBody, SectionContent, dictionary_table, shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_identity::{IndicatorGroupFamily, NodeName},
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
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

use super::copied_content_preview::{
    CopiedContentKind, PREVIEW_WIDTH_PX, copied_content_preview, copy_toast_actions,
    copy_toast_body, text_block, type_actions,
};

pub(super) const CURRENT_CLIPBOARD_NAME: &str = "Current";
const COPY_TOAST_SUMMARY: &str = "Copied";

pub struct CurrentClipboard {
    pub selection: LatestSourceValue<ClipboardSelectionWatchSource>,
    pub state: IndicatorState,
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
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for CurrentClipboardMessage {
    fn from(message: NodeStateMessage) -> Self {
        CurrentClipboardMessage::State(message)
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

    fn copy_toast(
        &self,
        config: &Config,
        group_state: &GroupState,
    ) -> NodeAction<CurrentClipboardMessage> {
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
                GroupMenuMessage::expand_group(group_state.identity.clone()),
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
}

impl PanelNode for CurrentClipboard {
    type Message = CurrentClipboardMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, CurrentClipboardMessage> {
        fn value_view<'node>(
            config: &'node Config,
            selection: &'node LatestSourceValue<ClipboardSelectionWatchSource>,
        ) -> Element<'node, CurrentClipboardMessage> {
            NodeValue::from(selection).view(config, |watched| match watched {
                WatchedSelection::Copied(copied) => container(
                    panel_text(&config.theme.font, copied_content_preview(copied).headline)
                        .wrapping(Wrapping::None),
                )
                .max_width(PREVIEW_WIDTH_PX)
                .clip(true)
                .into(),
                WatchedSelection::Secret(CopiedSecret::Text(secret)) => container(
                    panel_text(&config.theme.font, secret.masked()).wrapping(Wrapping::None),
                )
                .max_width(PREVIEW_WIDTH_PX)
                .clip(true)
                .into(),
                WatchedSelection::Empty | WatchedSelection::Secret(CopiedSecret::NotText) => {
                    Space::new().into()
                }
            })
        }

        fn icon_view<'node>(
            config: &Config,
            selection: &LatestSourceValue<ClipboardSelectionWatchSource>,
        ) -> Element<'node, CurrentClipboardMessage> {
            selection
                .get()
                .map_or(CopiedContentKind::OtherFormats, content_kind)
                .glyph()
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config, &self.selection))
                    .value(value_view(config, &self.selection))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, &self.selection))
                .value(value_view(config, &self.selection))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, &self.selection),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, CurrentClipboardMessage> {
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: Cow::Borrowed("Show the copy toast"),
                response: GestureResponse::Sends(CurrentClipboardMessage::ShowCopyToast),
            }],
        }
    }

    fn update(
        &mut self,
        message: CurrentClipboardMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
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
                    self.copy_toast(config, parent_state)
                } else {
                    NodeAction::None
                }
            }
            CurrentClipboardMessage::ShowCopyToast => self.copy_toast(config, parent_state),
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
            CurrentClipboardMessage::State(message) => self.state.update(message, parent_state),
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<CurrentClipboardMessage> {
        source_subscription(ClipboardSelectionWatchSource).map(CurrentClipboardMessage::Watched)
    }
}

impl CardedNode for CurrentClipboard {
    fn name(&self) -> NodeName {
        NodeName::fixed(CURRENT_CLIPBOARD_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent).hover_card(once(
            self.selection
                .titled_section("Clipboard", clipboard_section),
        ))
    }
}
