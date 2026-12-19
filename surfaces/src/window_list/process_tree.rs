use std::{collections::BTreeSet, time::Duration};

use bytesize::ByteSize;
use corredo::{
    changing_text::{TransitionStyle, TransitioningText},
    data_tables::{AutoWidthColumn, auto_width_column, auto_width_table},
    press_actions::flash_on_press_text,
    theming::{secondary_text_color, success_color, text_color},
};
use iced::{
    Alignment, Color, Element, Padding, Theme,
    alignment::{Horizontal, Vertical},
    mouse::Interaction,
    widget::{Row, Space, container, mouse_area, text},
};
use sottomano_ctl::system_ids::ProcessId;
use sottomano_system_readings::desktop_windows_apps::process_tree_inspection::Process;
use sottomano_toml_config::{Config, severity::Severity};
use uom::{
    fmt::DisplayStyle::Abbreviation,
    si::{f64::Ratio, ratio::percent},
};

use crate::{
    glyph_icons::{icon_glyph::IconGlyph, phosphor, phosphor::Phosphor},
    hover_cards::{PopupMessage, hover_card_body::SectionWidget},
    localized_text::localized_durations::duration_text,
    shell_theme::{
        status_look::StatusLook,
        themed_text::{column_heading, panel_text, resolved_font_faces, resolved_text_face},
    },
    window_list::{OutputWindowsInteraction, workspace_window_rows::WindowListInteraction},
};

const NAME_WIDTH_PX: f32 = 220.0;
const MAX_CHILDREN: usize = 19;
const UNFOLDED_DEPTH_BY_DEFAULT: usize = 3;
const WARNING_CPU_PERCENT: f64 = 2.0;
const CRITICAL_CPU_PERCENT: f64 = 10.0;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Folding {
    toggled: BTreeSet<ProcessId>,
}

impl Folding {
    pub fn toggle(&mut self, pid: ProcessId) {
        if !self.toggled.remove(&pid) {
            self.toggled.insert(pid);
        }
    }

    fn branch_folding(&self, node: &Process, depth: usize) -> BranchFolding {
        let unfolded_by_default = depth < UNFOLDED_DEPTH_BY_DEFAULT;
        if unfolded_by_default == self.toggled.contains(&node.pid) {
            BranchFolding::Collapsed
        } else {
            BranchFolding::Expanded
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BranchFolding {
    Collapsed,
    Expanded,
}

#[derive(Clone, Copy)]
enum Fold {
    Leaf,
    Folded { hidden: usize },
    Unfolded,
}

#[derive(Clone)]
struct Branch {
    depth: usize,
    entry: Entry,
}

#[derive(Clone)]
enum Entry {
    Listed(Listing),
    Elided { hidden: usize },
}

#[derive(Clone)]
struct Listing {
    name: String,
    fold: Fold,
    pid: ProcessId,
    cpu: Ratio,
    memory: ByteSize,
    threads: u64,
    uptime: Duration,
}

impl Listing {
    fn level(&self) -> Severity {
        cpu_level(self.cpu)
    }

    fn label(&self) -> String {
        match self.fold {
            Fold::Folded { hidden } => format!("{} +{hidden}", self.name),
            Fold::Leaf | Fold::Unfolded => self.name.clone(),
        }
    }
}

fn severity_tint(level: Severity, calm: fn(&Theme) -> Color) -> fn(&Theme) -> Color {
    match level {
        Severity::Quiet | Severity::Normal => calm,
        severity @ (Severity::Good | Severity::Warning | Severity::Critical) => StatusLook {
            severity,
            ..StatusLook::default()
        }
        .glyph_color(),
    }
}

fn styled_by(color: impl Fn(&Theme) -> Color + 'static) -> impl Fn(&Theme) -> text::Style {
    move |theme| text::Style {
        color: Some(color(theme)),
    }
}

fn cpu_text(share: Ratio) -> String {
    format!("{:.1}", share.into_format_args(percent, Abbreviation))
}

fn cpu_level(share: Ratio) -> Severity {
    if share >= Ratio::new::<percent>(CRITICAL_CPU_PERCENT) {
        Severity::Critical
    } else if share >= Ratio::new::<percent>(WARNING_CPU_PERCENT) {
        Severity::Warning
    } else {
        Severity::Normal
    }
}

pub struct ProcessTree<'view> {
    root: &'view Process,
    folding: &'view Folding,
    config: &'view Config,
    transition: TransitionStyle,
}

impl<'view> ProcessTree<'view> {
    #[must_use]
    pub fn new(
        root: &'view Process,
        folding: &'view Folding,
        config: &'view Config,
        transition: TransitionStyle,
    ) -> Self {
        Self {
            root,
            folding,
            config,
            transition,
        }
    }

    #[must_use]
    pub fn view(self) -> Element<'static, PopupMessage> {
        let mut branches = Vec::new();
        outline(self.root, 0, self.folding, &mut branches);

        let font = self.config.theme.font.clone();
        let monospace = self.config.theme.monospace_font.clone();
        let bold = resolved_font_faces(&monospace).bold;
        let transition = self.transition;
        let copy_flash = self.copy_flash();
        let outline_width = self.config.theme.line_widths.outlines_and_dividers;
        let highlight = Color::from(self.config.theme.palette.highlight.components);
        let locale = self.config.calendar.locale;
        let item_gap = self.config.theme.spacing.item_gap;

        auto_width_table(
            [
                auto_width_column(self.heading("Binary"), move |branch: Branch| {
                    let is_root = branch.depth == 0;
                    let caret_size = font.text_size_px;
                    let row = match branch.entry {
                        Entry::Listed(listing) => {
                            let level = listing.level();
                            let calm = if is_root { success_color } else { text_color };
                            let color = severity_tint(level, calm);
                            let name =
                                panel_text(&monospace, listing.label()).style(styled_by(color));
                            let name = if is_root { name.font(bold) } else { name };
                            let cell = TransitioningText::new(
                                container(name).max_width(NAME_WIDTH_PX),
                                listing.label(),
                                transition,
                                resolved_text_face(&monospace),
                                color,
                            )
                            .identified_by(&listing.pid);
                            Row::new()
                                .push(caret(
                                    &listing,
                                    caret_size,
                                    severity_tint(level, secondary_text_color),
                                ))
                                .push(Element::from(
                                    flash_on_press_text(
                                        cell,
                                        listing.name,
                                        PopupMessage::CopyText,
                                        outline_width,
                                        highlight,
                                    )
                                    .hold(copy_flash)
                                    .interaction(Interaction::Copy),
                                ))
                        }
                        Entry::Elided { hidden } => Row::new().push(blank(caret_size)).push(
                            panel_text(&font, format!("+{hidden} more")).style(text::secondary),
                        ),
                    };
                    let row = row.spacing(item_gap).align_y(Alignment::Center);
                    let indent = (caret_size + item_gap) * branch.depth as f32;
                    Element::from(container(row).padding(Padding::ZERO.left(indent)))
                })
                .align_y(Vertical::Top),
                self.number("PID", |listing| listing.pid.to_string()),
                self.number("CPU", |listing| cpu_text(listing.cpu)),
                self.number("Memory", |listing| {
                    listing.memory.display().iec().to_string()
                }),
                self.number("Threads", |listing| format!("{} thr", listing.threads)),
                self.number("Age", move |listing| duration_text(listing.uptime, locale)),
            ],
            branches,
        )
        .column_gap(self.config.theme.spacing.group_gap)
        .row_gap(item_gap)
        .into()
    }

    fn heading(&self, title: &str) -> Element<'static, PopupMessage> {
        column_heading(&self.config.theme.font, title.to_owned()).into()
    }

    fn number(
        &self,
        title: &str,
        field: impl Fn(&Listing) -> String + 'static,
    ) -> AutoWidthColumn<'static, Branch, PopupMessage> {
        let font = self.config.theme.monospace_font.clone();
        let transition = self.transition;
        let copy_flash = self.copy_flash();
        let outline_width = self.config.theme.line_widths.outlines_and_dividers;
        let highlight = Color::from(self.config.theme.palette.highlight.components);
        auto_width_column(self.heading(title), move |branch: Branch| {
            let Entry::Listed(listing) = branch.entry else {
                return blank(0.0);
            };
            let text = field(&listing);
            let color = severity_tint(listing.level(), secondary_text_color);
            let cell = TransitioningText::new(
                panel_text(&font, text.clone()).style(styled_by(color)),
                text.clone(),
                transition,
                resolved_text_face(&font),
                color,
            )
            .identified_by(&listing.pid);
            Element::from(
                flash_on_press_text(cell, text, PopupMessage::CopyText, outline_width, highlight)
                    .hold(copy_flash)
                    .interaction(Interaction::Copy),
            )
        })
        .align_x(Horizontal::Right)
        .align_y(Vertical::Top)
    }

    fn copy_flash(&self) -> Duration {
        self.config.hover_cards.copy_flash_duration
    }
}

fn blank(size: f32) -> Element<'static, PopupMessage> {
    Space::new().width(size).height(size).into()
}

fn caret(
    listing: &Listing,
    size: f32,
    color: impl Fn(&Theme) -> Color + 'static,
) -> Element<'static, PopupMessage> {
    match listing.fold {
        Fold::Leaf => blank(size),
        Fold::Folded { .. } => fold_toggle(
            Phosphor::CaretRight(phosphor::Weight::Bold),
            listing.pid,
            size,
            color,
        ),
        Fold::Unfolded => fold_toggle(
            Phosphor::CaretDown(phosphor::Weight::Bold),
            listing.pid,
            size,
            color,
        ),
    }
}

fn fold_toggle(
    icon: Phosphor,
    pid: ProcessId,
    size: f32,
    color: impl Fn(&Theme) -> Color + 'static,
) -> Element<'static, PopupMessage> {
    mouse_area(IconGlyph::from(icon).view(size, color))
        .on_press(PopupMessage::OutputWindows(
            OutputWindowsInteraction::WindowList(WindowListInteraction::ProcessFoldToggled(pid)),
        ))
        .interaction(Interaction::Pointer)
        .into()
}

impl Branch {
    fn listed_process(node: &Process, depth: usize, fold: Fold) -> Self {
        Self {
            depth,
            entry: Entry::Listed(Listing {
                name: node.name.clone(),
                fold,
                pid: node.pid,
                cpu: node.cpu_total(),
                memory: node.memory,
                threads: node.threads,
                uptime: node.uptime,
            }),
        }
    }

    fn unfolded(node: &Process, depth: usize) -> Self {
        let fold = if node.children.is_empty() {
            Fold::Leaf
        } else {
            Fold::Unfolded
        };
        Self::listed_process(node, depth, fold)
    }

    fn folded(node: &Process, depth: usize) -> Self {
        match node.count() - 1 {
            0 => Self::unfolded(node, depth),
            hidden => Self::listed_process(node, depth, Fold::Folded { hidden }),
        }
    }
}

fn outline(node: &Process, depth: usize, folding: &Folding, branches: &mut Vec<Branch>) {
    if folding.branch_folding(node, depth) == BranchFolding::Collapsed {
        branches.push(Branch::folded(node, depth));
        return;
    }
    branches.push(Branch::unfolded(node, depth));
    for child in node.children.iter().take(MAX_CHILDREN) {
        outline(child, depth + 1, folding, branches);
    }
    if let Some(hidden) = node
        .children
        .len()
        .checked_sub(MAX_CHILDREN)
        .filter(|hidden| *hidden > 0)
    {
        branches.push(Branch {
            depth: depth + 1,
            entry: Entry::Elided { hidden },
        });
    }
}

#[must_use]
pub fn process_tree_widget(root: &Process, folding: &Folding) -> SectionWidget {
    let root = root.clone();
    let folding = folding.clone();
    SectionWidget::drawn(move |card| card.process_tree(&root, &folding))
}
