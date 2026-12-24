use std::{
    collections::{BTreeMap, BTreeSet},
    iter::once,
};

use iced::{Padding, Task, window::Id};
use iced_exwlshell::reexport::{Anchor, Layer, LayerSize, NewLayerShellSettings};
use sottomano_compositor_model::{
    compositor_backend::CompositorBackend, compositor_styling_model::StyledSurface,
};
use sottomano_panel_nodes::edge_layer_behaviour::{EdgeRestingForm, WindowOverlap};
use sottomano_surfaces::{
    background_runtime::layer_surfaces::{base_settings, input_regions},
    hover_cards::hover_card_surfaces::HoverCardPresence,
};
use sottomano_toml_config::screen_edges::{PerEdge, Position};

use crate::{
    desktop_shell::DesktopShell,
    screen_outputs::edge_backdrops::{panel_edge_anchor, panel_edge_strip_size},
    shell_message::{Message, OutputChange},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceRole {
    Panel,
    NotificationToasts,
    Reservation(Position),
}

impl SurfaceRole {
    fn layer(self, hover_card_presence: HoverCardPresence) -> Layer {
        match (self, hover_card_presence) {
            (Self::Panel, HoverCardPresence::Elsewhere)
            | (Self::NotificationToasts, HoverCardPresence::OnThisOutput) => Layer::Top,
            (Self::Panel, HoverCardPresence::OnThisOutput)
            | (Self::NotificationToasts, HoverCardPresence::Elsewhere) => Layer::Overlay,
            (Self::Reservation(_), _) => Layer::Bottom,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Surface {
    pub output: String,
    pub role: SurfaceRole,
    pub layer: Layer,
}

struct TrackedSurface {
    id: Id,
    layer: Layer,
}

fn restack_around_hover_card(
    surfaces: &mut BTreeMap<Id, Surface>,
    presence_on: impl Fn(&str) -> HoverCardPresence,
) -> Vec<Message> {
    surfaces
        .iter_mut()
        .filter_map(|(&id, surface)| {
            let layer = surface.role.layer(presence_on(surface.output.as_str()));
            (surface.layer != layer).then(|| {
                surface.layer = layer;
                Message::LayerChange { id, layer }
            })
        })
        .collect()
}

fn panel_settings(output: &str, layer: Layer) -> NewLayerShellSettings {
    NewLayerShellSettings {
        size: LayerSize::FILL,
        exclusive_zone: Some(-1),
        anchor: Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right,
        layer,
        ..base_settings(output, StyledSurface::Panel.namespace())
    }
}

#[derive(Debug, PartialEq, Eq)]
struct ToastSurfaceChanges {
    orphaned_surfaces: Vec<Id>,
    missing_outputs: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutputSurface<'outputs> {
    pub surface: Id,
    pub output: &'outputs str,
}

fn toast_surface_changes(
    panels: &[OutputSurface<'_>],
    toast_surfaces: &[OutputSurface<'_>],
) -> ToastSurfaceChanges {
    let panel_outputs: BTreeSet<&str> = panels.iter().map(|panel| panel.output).collect();
    ToastSurfaceChanges {
        orphaned_surfaces: toast_surfaces
            .iter()
            .filter(|toast_surface| !panel_outputs.contains(toast_surface.output))
            .map(|toast_surface| toast_surface.surface)
            .collect(),
        missing_outputs: panel_outputs
            .into_iter()
            .filter(|panel_output| {
                !toast_surfaces
                    .iter()
                    .any(|toast_surface| toast_surface.output == *panel_output)
            })
            .map(str::to_owned)
            .collect(),
    }
}

fn notification_toasts_settings(output: &str, layer: Layer) -> NewLayerShellSettings {
    NewLayerShellSettings {
        size: LayerSize::FILL,
        exclusive_zone: Some(-1),
        anchor: Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right,
        layer,
        ..base_settings(output, StyledSurface::NotificationToasts.namespace())
    }
}

fn reservation_settings(
    output: &str,
    position: Position,
    zone: i32,
    layer: Layer,
) -> NewLayerShellSettings {
    NewLayerShellSettings {
        size: panel_edge_strip_size(position, 1),
        exclusive_zone: Some(zone),
        anchor: panel_edge_anchor(position),
        layer,
        events_transparent: true,
        ..base_settings(output, "sottomano-reservation")
    }
}

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    #[tracing::instrument(level = "trace", skip_all)]
    pub fn apply_output_change(&mut self, change: OutputChange) -> Task<Message> {
        match change {
            OutputChange::Connected(name) => Task::batch([
                self.open_monitor_surfaces_once(&name),
                query_outputs(&self.compositor_backend),
            ]),
            OutputChange::Disconnected(name) => Task::batch([
                self.forget_output(&name),
                query_outputs(&self.compositor_backend),
            ]),
            OutputChange::Rearranged => query_outputs(&self.compositor_backend),
            OutputChange::Unavailable(reason) => {
                tracing::error!(%reason, "wayland: output tracking stopped");
                Task::none()
            }
        }
    }

    fn forget_output(&mut self, output: &str) -> Task<Message> {
        let stranded: Vec<Id> = self
            .surfaces
            .iter()
            .filter(|(_, surface)| surface.output == output)
            .map(|(&id, _)| id)
            .collect();
        self.hover_card.forget_output(output);
        Task::batch(stranded.into_iter().flat_map(|id| {
            [
                self.forget_window(id),
                Task::done(Message::RemoveWindow(id)),
            ]
        }))
    }

    #[tracing::instrument(level = "trace", skip_all)]
    pub fn forget_window(&mut self, window: Id) -> Task<Message> {
        self.surfaces.remove(&window);
        self.backdrops.remove(&window);
        self.sidebar_widths.remove(&window);
        self.edge_pointers.remove(&window);
        Task::none()
    }

    pub fn update_sidebar_width(&mut self, window: Id, width: f32) -> Task<Message> {
        self.sidebar_widths.insert(window, width);
        self.reserve()
    }

    pub fn panels(&self) -> impl Iterator<Item = OutputSurface<'_>> {
        self.surfaces
            .iter()
            .filter(|(_, surface)| surface.role == SurfaceRole::Panel)
            .map(|(&id, surface)| OutputSurface {
                surface: id,
                output: surface.output.as_str(),
            })
    }

    pub fn notification_toast_surfaces(&self) -> impl Iterator<Item = OutputSurface<'_>> {
        self.surfaces
            .iter()
            .filter(|(_, surface)| surface.role == SurfaceRole::NotificationToasts)
            .map(|(&id, surface)| OutputSurface {
                surface: id,
                output: surface.output.as_str(),
            })
    }

    #[must_use]
    pub fn panel_clearance(&self, output: &str) -> Padding {
        Padding::ZERO
            .top(self.reserved_zone(output, Position::Top) as f32)
            .bottom(self.reserved_zone(output, Position::Bottom) as f32)
    }

    #[allow(clippy::cast_possible_truncation)]
    fn reserved_zone(&self, output: &str, position: Position) -> i32 {
        let behaviour = *self.edge_layer_behaviours().edge(position);
        let thickness = match (behaviour.window_overlap, behaviour.resting_form, position) {
            (WindowOverlap::Overlapped, _, _) | (_, EdgeRestingForm::Hidden, _) => 0.0,
            (WindowOverlap::Reserved, EdgeRestingForm::Shown, Position::Top | Position::Bottom) => {
                self.config.desktop_panels.height
            }
            (
                WindowOverlap::Reserved,
                EdgeRestingForm::Compact,
                Position::Top | Position::Bottom,
            ) => self.config.desktop_panels.edge_reveal.sliver,
            (
                WindowOverlap::Reserved,
                EdgeRestingForm::Shown | EdgeRestingForm::Compact,
                Position::Left,
            ) => self
                .panels()
                .find(|panel| panel.output == output)
                .and_then(|panel| self.sidebar_widths.get(&panel.surface).copied())
                .unwrap_or_default(),
        };
        if thickness <= 0.0 {
            return 0;
        }
        (self
            .panel_contents
            .panel_menus
            .bottom_start
            .settings
            .panels_group
            .float_offset_px()
            + thickness)
            .ceil() as i32
    }

    pub fn reserve(&self) -> Task<Message> {
        Task::batch(
            self.surfaces
                .iter()
                .filter_map(|(&id, surface)| match surface.role {
                    SurfaceRole::Reservation(position) => {
                        Some(Task::done(Message::ExclusiveZoneChange {
                            id,
                            zone_size: self.reserved_zone(&surface.output, position),
                        }))
                    }
                    SurfaceRole::Panel | SurfaceRole::NotificationToasts => None,
                })
                .collect::<Vec<_>>(),
        )
    }

    fn track_new_surface(&mut self, output: &str, role: SurfaceRole) -> TrackedSurface {
        let id = Id::unique();
        let layer = role.layer(self.hover_card.presence_on(output));
        self.surfaces.insert(
            id,
            Surface {
                output: output.to_string(),
                role,
                layer,
            },
        );
        TrackedSurface { id, layer }
    }

    fn open_panel_and_reservations(&mut self, output: &str) -> Task<Message> {
        let panel = self.track_new_surface(output, SurfaceRole::Panel);
        self.edge_pointers.insert(panel.id, PerEdge::default());
        let panel_opens = [
            Task::done(Message::NewLayerShell {
                settings: panel_settings(output, panel.layer),
                id: panel.id,
            }),
            Task::done(input_regions(panel.id, Vec::new()).into()),
        ];
        let reservation_opens: Vec<Task<Message>> =
            [Position::Top, Position::Bottom, Position::Left]
                .into_iter()
                .map(|position| {
                    let zone = self.reserved_zone(output, position);
                    let reservation =
                        self.track_new_surface(output, SurfaceRole::Reservation(position));
                    Task::done(Message::NewLayerShell {
                        settings: reservation_settings(output, position, zone, reservation.layer),
                        id: reservation.id,
                    })
                })
                .collect();
        Task::batch(panel_opens.into_iter().chain(reservation_opens))
    }

    fn open_notification_toasts_surface(&mut self, output: &str) -> Task<Message> {
        let TrackedSurface { id, layer } =
            self.track_new_surface(output, SurfaceRole::NotificationToasts);
        Task::batch([
            Task::done(Message::NewLayerShell {
                settings: notification_toasts_settings(output, layer),
                id,
            }),
            Task::done(input_regions(id, Vec::new()).into()),
        ])
    }

    pub fn reconcile_overlay_surfaces(&mut self) -> Task<Message> {
        let panel_surfaces: BTreeMap<String, Id> = self
            .panels()
            .map(|panel| (panel.output.to_owned(), panel.surface))
            .collect();
        let hover_card_surfaces = self
            .hover_card
            .reconcile_with_panels(
                &panel_surfaces,
                self.clock.instant,
                self.config.overlay_surfaces.surface_morph_duration,
            )
            .map(Message::from);
        let toast_surfaces = self.reconcile_notification_toasts_surfaces();
        let hover_card = &self.hover_card;
        let restacked =
            restack_around_hover_card(&mut self.surfaces, |output| hover_card.presence_on(output));
        Task::batch(
            [hover_card_surfaces, toast_surfaces]
                .into_iter()
                .chain(restacked.into_iter().map(Task::done)),
        )
    }

    fn reconcile_notification_toasts_surfaces(&mut self) -> Task<Message> {
        let ToastSurfaceChanges {
            orphaned_surfaces,
            missing_outputs,
        } = toast_surface_changes(
            &self.panels().collect::<Vec<_>>(),
            &self.notification_toast_surfaces().collect::<Vec<_>>(),
        );
        let closes: Vec<Task<Message>> = orphaned_surfaces
            .into_iter()
            .map(|id| {
                if let Some(orphaned) = self.surfaces.remove(&id) {
                    self.hover_card.forget_toast_cards(&orphaned.output);
                }
                Task::done(Message::RemoveWindow(id))
            })
            .collect();
        let opens: Vec<Task<Message>> = missing_outputs
            .iter()
            .map(|output| self.open_notification_toasts_surface(output))
            .collect();
        Task::batch(closes.into_iter().chain(opens))
    }

    fn open_monitor_surfaces_once(&mut self, output: &str) -> Task<Message> {
        let _span = tracing::debug_span!("open monitor surfaces", output).entered();
        if self
            .surfaces
            .values()
            .any(|surface| surface.output == output)
        {
            return Task::none();
        }
        let panel_and_reservations = self.open_panel_and_reservations(output);
        let backdrops: Vec<Task<Message>> = [Position::Top, Position::Bottom]
            .into_iter()
            .map(|position| self.open_backdrop(output, position))
            .collect();
        Task::batch(once(panel_and_reservations).chain(backdrops))
    }
}

pub fn query_outputs(compositor: &impl CompositorBackend) -> Task<Message> {
    Task::perform(compositor.compositor_outputs(), |outputs| {
        Message::OutputsResolved(outputs.unwrap_or_default())
    })
}
