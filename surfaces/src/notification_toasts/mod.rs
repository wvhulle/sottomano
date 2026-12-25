pub mod announced_change;
pub mod membership_changes;
pub mod ongoing_toast;
pub mod state_toast;
pub mod toast_anchor_geometry;
pub mod toast_body;
pub mod toast_card;
pub mod toast_card_backdrop;
pub mod toast_chimes;
pub mod toast_identity;
pub mod toast_lifecycle;
pub mod toast_messages;
pub mod toast_notice;
pub mod toast_placement;
pub mod toast_preferences;
pub mod toast_reply;
pub mod toast_requests;
mod toast_stacking;
pub mod toast_updates;
pub mod typing_under_cards;
pub mod window_anchored_toasts;

use std::cmp::Reverse;

use corredo::{
    orientation::Axis,
    transitions::{reveal, transition},
};
use iced::{
    Padding, Subscription,
    futures::{StreamExt, stream},
    theme::palette::Extended,
    time::Instant,
};
use sottomano_compositor_model::{
    compositor_ids::WindowId,
    compositor_requests::{CompositorRequest, CompositorRequestFailure},
};
use sottomano_shell_themes::layer_appearance::LayerAppearance;
use sottomano_system_readings::{
    desktop_notifications::{
        freedesktop_notification_server::NotificationSignals,
        notification_data::{NotificationData, NotificationId},
    },
    desktop_windows_apps::window_edge_placement::Placement,
    theme_icons::icon_requests::IconRequest,
};
use sottomano_toml_config::{Config, severity::Severity};
use toast_card::{
    ToastCard,
    toast_card_icons::{CardBadge, CardIcon, CardImage},
};
pub use toast_lifecycle::Notification;
use toast_lifecycle::{BodyClick, ToastKind, ToastPresence, toast_reveal::ToastReveal};
use toast_placement::{AnchoredToast, ToastAnchor};
use toast_preferences::{AlertSound, ToastArrangement};
use toast_reply::ReplyFocus;
use tokio::time::sleep_until;
use window_anchored_toasts::WindowAnchoredToasts;

use crate::{
    background_runtime::{clock::Clock, layer_surfaces::SurfaceRequest},
    hover_cards::PopupMessage,
    icon_catalog::drawable_icon_catalog::IconCatalog,
    notification_toasts::{
        announced_change::ChangeToastRequest,
        ongoing_toast::OngoingKey,
        toast_identity::ToastId,
        toast_messages::{NotificationMessage, ToastLifecycleMessage},
        typing_under_cards::CardBackgroundFade,
    },
};

const DEFAULT_ACTION: &str = "default";

#[derive(Debug, Clone, Copy)]
pub struct NotificationSettings {
    pub alert_sound: AlertSound,
    pub toast_arrangement: ToastArrangement,
}

impl Default for NotificationSettings {
    fn default() -> Self {
        Self {
            alert_sound: AlertSound::Audible,
            toast_arrangement: ToastArrangement::BesideSender,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ToastSurfaceStyle {
    pub notification_appearance: LayerAppearance,
    pub panel_appearance: LayerAppearance,
    pub panel_clearance: Padding,
    pub background_fade: CardBackgroundFade,
}

pub trait ToastLayerHost:
    Clone
    + Send
    + 'static
    + From<PopupMessage>
    + From<SurfaceRequest>
    + From<NotificationMessage>
    + From<CompositorRequestFailure>
    + From<CompositorRequest>
{
}

impl<Routed> ToastLayerHost for Routed where
    Routed: Clone
        + Send
        + 'static
        + From<PopupMessage>
        + From<SurfaceRequest>
        + From<NotificationMessage>
        + From<CompositorRequestFailure>
        + From<CompositorRequest>
{
}

pub(super) struct SnoozedOngoingToast {
    key: OngoingKey,
    snoozed_at: Severity,
}

enum SignalConnection {
    Awaiting,
    Connected(NotificationSignals),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum HoveredToast {
    Unhovered,
    Hovered(ToastId),
}

struct HeldNotification {
    id: NotificationId,
    data: NotificationData,
}

enum ToastAdmission {
    Showing,
    HoldingForQuietHours { held: Vec<HeldNotification> },
}

pub struct NotificationLayer<Routed> {
    signal_connection: SignalConnection,
    pub settings: NotificationSettings,
    admission: ToastAdmission,
    pub live: Vec<Notification<Routed>>,
    hovered: HoveredToast,
    reply_focus: ReplyFocus,
    snoozed: Vec<SnoozedOngoingToast>,
    previous_changes: Vec<ChangeToastRequest<Routed>>,
}

impl<Routed> Default for NotificationLayer<Routed> {
    fn default() -> Self {
        Self {
            signal_connection: SignalConnection::Awaiting,
            settings: NotificationSettings::default(),
            admission: ToastAdmission::Showing,
            live: Vec::new(),
            hovered: HoveredToast::Unhovered,
            reply_focus: ReplyFocus::default(),
            snoozed: Vec::new(),
            previous_changes: Vec::new(),
        }
    }
}

impl<Routed: Clone> NotificationLayer<Routed> {
    #[must_use]
    pub fn held_count(&self) -> usize {
        match &self.admission {
            ToastAdmission::Showing => 0,
            ToastAdmission::HoldingForQuietHours { held } => held.len(),
        }
    }

    #[must_use]
    pub fn icon_requests(&self) -> Vec<IconRequest> {
        self.live
            .iter()
            .flat_map(|notification| {
                let image_icon = match &notification.icons.image {
                    CardImage::Icon(icon) | CardImage::Preview { icon, .. } => Some(icon),
                    CardImage::Imageless => None,
                };
                let badge_icon = match &notification.icons.badge {
                    CardBadge::Badged(icon) => Some(icon),
                    CardBadge::Unbadged => None,
                };
                image_icon
                    .into_iter()
                    .chain(badge_icon)
                    .filter_map(CardIcon::icon_request)
                    .cloned()
            })
            .collect()
    }

    #[must_use]
    pub fn anchored_toasts<'view>(
        &'view self,
        output: &str,
        icon_catalog: &'view IconCatalog,
        config: &'view Config,
        extended_palette: Extended,
        ToastSurfaceStyle {
            notification_appearance,
            panel_appearance,
            panel_clearance,
            background_fade,
        }: ToastSurfaceStyle,
        clock: Clock,
    ) -> WindowAnchoredToasts<'view> {
        let mut ordered: Vec<&Notification<Routed>> = self
            .live
            .iter()
            .rev()
            .filter(|toast| toast.place.assigned_output() == Some(output))
            .collect();
        ordered
            .sort_by_key(|notif| Reverse(matches!(notif.place.anchor, ToastAnchor::Window { .. })));
        let appear = config.notification_toasts.card.appear;
        let toasts = ordered
            .into_iter()
            .map(|notif| AnchoredToast {
                id: notif.id.clone(),
                anchor: notif.place.anchor,
                card: transition(
                    notif.presence,
                    move || ToastReveal::unstarted(appear),
                    move |toast_reveal: &ToastReveal, now| {
                        reveal(
                            ToastCard::new(
                                notif,
                                icon_catalog,
                                config,
                                extended_palette,
                                notification_appearance,
                                panel_appearance,
                                clock.wall,
                            )
                            .background_fade(background_fade)
                            .reveal(toast_reveal.opacity(now)),
                            toast_reveal.slot_fraction(now),
                            Axis::Vertical,
                        )
                        .scale(toast_reveal.scale(now))
                    },
                )
                .on_finish(NotificationMessage::Lifecycle(match notif.presence {
                    ToastPresence::Shown => ToastLifecycleMessage::CardAppeared(notif.id.clone()),
                    ToastPresence::Withdrawing { .. } => {
                        ToastLifecycleMessage::CardCollapsed(notif.id.clone())
                    }
                }))
                .into(),
            })
            .collect();
        WindowAnchoredToasts::new(
            output,
            toasts,
            panel_clearance,
            &notification_appearance,
            background_fade,
            config,
        )
    }

    #[must_use]
    pub fn next_expiry(&self) -> Option<Instant> {
        self.showing()
            .filter_map(|notification| notification.countdown.deadline())
            .min()
    }

    pub fn expiry_subscription(&self) -> Subscription<NotificationMessage> {
        self.next_expiry()
            .map_or_else(Subscription::none, |deadline| {
                Subscription::run_with(deadline, |&deadline| {
                    stream::once(sleep_until(deadline.into()))
                        .map(|()| NotificationMessage::Lifecycle(ToastLifecycleMessage::ExpiryDue))
                })
            })
    }

    fn showing(&self) -> impl Iterator<Item = &Notification<Routed>> {
        self.live
            .iter()
            .filter(|notif| notif.presence == ToastPresence::Shown)
    }

    fn anchored_window_id(&self, id: &ToastId, placement: &Placement) -> Option<WindowId> {
        let notif = self.showing().find(|toast| toast.id == *id)?;
        notif.place.window.open_in(placement)
    }

    fn routed_message_for(&self, toast_id: &ToastId, action_key: &str) -> Option<Routed> {
        let notif = self.showing().find(|toast| toast.id == *toast_id)?;
        if action_key == DEFAULT_ACTION {
            return match &notif.body_click {
                BodyClick::Shell(message) => Some(message.as_ref().clone()),
                BodyClick::DbusDefaultAction => None,
            };
        }
        match &notif.kind {
            ToastKind::Ongoing {
                action_messages, ..
            } => action_key
                .parse::<usize>()
                .inspect_err(|parse_failure| {
                    tracing::warn!(
                        action_key,
                        toast = ?toast_id,
                        error = %parse_failure,
                        "notification toasts: action key is not an index"
                    );
                })
                .ok()
                .and_then(|index| action_messages.get(index))
                .cloned(),
            ToastKind::Event { .. } => None,
        }
    }
}
