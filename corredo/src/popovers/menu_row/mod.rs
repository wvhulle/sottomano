use std::{borrow::Cow, time::Duration};

use iced::{
    Alignment, Element, Length, Padding,
    border::Radius,
    mouse::{Interaction, ScrollDelta},
    widget::{Row, Space, container, mouse_area, text::Wrapping},
};

use crate::press_actions::{Gesture, MouseGesture};

mod pointer_tracked_row;
mod row_emphasis;

use pointer_tracked_row::PointerTrackedRow;
pub use row_emphasis::MenuRowEmphasis;

use crate::{
    engagement::Engagement, popovers::CascadeDirection, theming::TextFace,
    value_controls::INLINE_SLIDER_WIDTH_PX,
};

pub(crate) enum RowGesture<Payload> {
    Inert,
    Publishes(Payload),
}

type ScrollAdjustment<'view, Message> = Box<dyn Fn(ScrollDelta) -> Message + 'view>;
type IconLooks<'view, Message> = Box<dyn Fn(Engagement) -> Element<'view, Message> + 'view>;

pub struct MenuRow<'view, Message> {
    content: MenuRowContent<'view, Message>,
    press: RowGesture<Message>,
    entered: RowGesture<Message>,
    right_pressed: RowGesture<Message>,
    middle_pressed: RowGesture<Message>,
    scrolled: RowGesture<ScrollAdjustment<'view, Message>>,
    cursor: RowCursor,
}

#[derive(Debug, Clone, Copy)]
enum RowCursor {
    FollowsPresses,
    Shows(Interaction),
}

impl<'view, Message: Clone + 'view> MenuRow<'view, Message> {
    #[must_use]
    pub fn new(content: MenuRowContent<'view, Message>) -> Self {
        Self {
            content,
            press: RowGesture::Inert,
            entered: RowGesture::Inert,
            right_pressed: RowGesture::Inert,
            middle_pressed: RowGesture::Inert,
            scrolled: RowGesture::Inert,
            cursor: RowCursor::FollowsPresses,
        }
    }

    #[must_use]
    pub fn cursor(self, interaction: Interaction) -> Self {
        Self {
            cursor: RowCursor::Shows(interaction),
            ..self
        }
    }

    #[must_use]
    pub fn on_press(self, message: Message) -> Self {
        Self {
            press: RowGesture::Publishes(message),
            ..self
        }
    }

    #[must_use]
    pub fn on_enter(self, message: Message) -> Self {
        Self {
            entered: RowGesture::Publishes(message),
            ..self
        }
    }

    #[must_use]
    pub fn pressed_by(self, gestures: &[Gesture<Message>]) -> Self {
        gestures
            .iter()
            .fold(self, |row, gesture| match gesture.gesture {
                MouseGesture::LeftClick => row.on_press(gesture.handler.clone()),
                MouseGesture::MiddleClick => row.on_middle_press(gesture.handler.clone()),
                MouseGesture::RightClick => row.on_right_press(gesture.handler.clone()),
                MouseGesture::Scroll => row,
            })
    }

    #[must_use]
    pub fn on_right_press(self, message: Message) -> Self {
        Self {
            right_pressed: RowGesture::Publishes(message),
            ..self
        }
    }

    #[must_use]
    pub fn on_middle_press(self, message: Message) -> Self {
        Self {
            middle_pressed: RowGesture::Publishes(message),
            ..self
        }
    }

    #[must_use]
    pub fn on_scroll(self, adjust: impl Fn(ScrollDelta) -> Message + 'view) -> Self {
        Self {
            scrolled: RowGesture::Publishes(Box::new(adjust)),
            ..self
        }
    }

    #[must_use]
    pub fn view(self, layout: MenuRowLayout, metrics: MenuRowMetrics) -> Element<'view, Message> {
        let MenuRow {
            content,
            press,
            entered,
            right_pressed,
            middle_pressed,
            scrolled,
            cursor,
        } = self;
        let shown_cursor = match cursor {
            RowCursor::Shows(interaction) => interaction,
            RowCursor::FollowsPresses => match &press {
                RowGesture::Publishes(_) => Interaction::Pointer,
                RowGesture::Inert => match &right_pressed {
                    RowGesture::Publishes(_) => Interaction::ContextMenu,
                    RowGesture::Inert => Interaction::None,
                },
            },
        };
        let drawn = drawn_menu_row(metrics, content, layout, press);
        let gestured = mouse_area(drawn).interaction(shown_cursor);
        let gestured = match entered {
            RowGesture::Publishes(message) => gestured.on_enter(message),
            RowGesture::Inert => gestured,
        };
        let gestured = match right_pressed {
            RowGesture::Publishes(message) => gestured.on_right_press(message),
            RowGesture::Inert => gestured,
        };
        let gestured = match middle_pressed {
            RowGesture::Publishes(message) => gestured.on_middle_press(message),
            RowGesture::Inert => gestured,
        };
        match scrolled {
            RowGesture::Publishes(adjust) => gestured.on_scroll(adjust).into(),
            RowGesture::Inert => gestured.into(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct MenuRowLook {
    pub emphasis: MenuRowEmphasis,
    pub highlight_corners: Radius,
    pub highlight_inset_px: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MenuRowMetrics {
    pub face: TextFace,
    pub row_height_px: f32,
    pub icon_slot_px: f32,
    pub item_spacing_px: f32,
    pub side_inset_px: f32,
    pub highlight_inset_px: f32,
    pub label_mark_gap_px: f32,
    pub indent_step_px: f32,
    pub outline_width_px: f32,
}

impl Default for MenuRowMetrics {
    fn default() -> Self {
        Self {
            face: TextFace::default(),
            row_height_px: 28.0,
            icon_slot_px: 24.0,
            item_spacing_px: 8.0,
            side_inset_px: 8.0,
            highlight_inset_px: 4.0,
            label_mark_gap_px: 4.0,
            indent_step_px: 14.0,
            outline_width_px: 1.0,
        }
    }
}

enum RowIcon<'view, Message> {
    Absent,
    Shown(Element<'view, Message>),
    Engaging(IconLooks<'view, Message>),
}

impl<'view, Message: 'view> RowIcon<'view, Message> {
    fn slot_view(
        self,
        column: IconColumn,
        slot_width_px: f32,
        engagement: Engagement,
    ) -> Option<Element<'view, Message>> {
        match (self, column) {
            (RowIcon::Absent, IconColumn::Omitted) => None,
            (RowIcon::Absent, IconColumn::Reserved) => {
                Some(Space::new().width(slot_width_px).into())
            }
            (RowIcon::Shown(glyph), _) => Some(container(glyph).center_x(slot_width_px).into()),
            (RowIcon::Engaging(looks), _) => {
                Some(container(looks(engagement)).center_x(slot_width_px).into())
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconColumn {
    Reserved,
    Omitted,
}

impl IconColumn {
    #[must_use]
    pub fn shared_by(row_icons: impl IntoIterator<Item = IconColumn>) -> Self {
        if row_icons
            .into_iter()
            .any(|row_icon| row_icon == IconColumn::Reserved)
        {
            IconColumn::Reserved
        } else {
            IconColumn::Omitted
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuRowLayout {
    pub icon_column: IconColumn,
}

impl MenuRowLayout {
    #[must_use]
    pub fn in_panel(icon_column: IconColumn) -> Self {
        Self { icon_column }
    }
}

impl Default for MenuRowLayout {
    fn default() -> Self {
        Self {
            icon_column: IconColumn::Omitted,
        }
    }
}

pub struct MenuRowContent<'view, Message> {
    icon: RowIcon<'view, Message>,
    label: Cow<'view, str>,
    value: Element<'view, Message>,
    control: RowControl<'view, Message>,
    label_mark: LabelMark<'view, Message>,
    trailing_toggles: Vec<Element<'view, Message>>,
}

pub enum LabelMark<'view, Message> {
    Absent,
    Shown(Element<'view, Message>),
}

pub struct RowToggles<'view, Message> {
    pub label_mark: LabelMark<'view, Message>,
    pub trailing: Element<'view, Message>,
}

enum RowControl<'view, Message> {
    Absent,
    Shown(Element<'view, Message>),
}

pub enum ControlledValue<'view, Message> {
    Absent,
    Uncontrolled(Element<'view, Message>),
    Controlled {
        reading: Element<'view, Message>,
        control: Element<'view, Message>,
    },
}

impl<'view, Message: 'view> ControlledValue<'view, Message> {
    #[must_use]
    pub fn joined(self, gap_px: f32) -> Element<'view, Message> {
        match self {
            ControlledValue::Absent => Space::new().into(),
            ControlledValue::Uncontrolled(reading) => reading,
            ControlledValue::Controlled { reading, control } => {
                Row::with_children([reading, control])
                    .spacing(gap_px)
                    .align_y(Alignment::Center)
                    .into()
            }
        }
    }
}

impl<'view, Message: 'view> MenuRowContent<'view, Message> {
    #[must_use]
    pub fn new(label: impl Into<Cow<'view, str>>) -> Self {
        Self {
            icon: RowIcon::Absent,
            label: label.into(),
            value: Space::new().into(),
            control: RowControl::Absent,
            label_mark: LabelMark::Absent,
            trailing_toggles: Vec::new(),
        }
    }

    #[must_use]
    pub fn icon(self, looks: impl Fn(Engagement) -> Element<'view, Message> + 'view) -> Self {
        Self {
            icon: RowIcon::Engaging(Box::new(looks)),
            ..self
        }
    }

    #[must_use]
    pub fn glyph(self, glyph: impl Into<Element<'view, Message>>) -> Self {
        Self {
            icon: RowIcon::Shown(glyph.into()),
            ..self
        }
    }

    #[must_use]
    pub fn icon_column(&self) -> IconColumn {
        match self.icon {
            RowIcon::Absent => IconColumn::Omitted,
            RowIcon::Shown(_) | RowIcon::Engaging(_) => IconColumn::Reserved,
        }
    }

    #[must_use]
    pub fn value(self, value: impl Into<Element<'view, Message>>) -> Self {
        Self {
            value: value.into(),
            ..self
        }
    }

    #[must_use]
    pub fn controlled_value(self, controlled_value: ControlledValue<'view, Message>) -> Self {
        match controlled_value {
            ControlledValue::Absent => self,
            ControlledValue::Uncontrolled(reading) => self.value(reading),
            ControlledValue::Controlled { reading, control } => {
                self.value(reading).control(control)
            }
        }
    }

    #[must_use]
    pub fn control(self, control: impl Into<Element<'view, Message>>) -> Self {
        Self {
            control: RowControl::Shown(control.into()),
            ..self
        }
    }

    #[must_use]
    pub fn toggles(self, toggles: RowToggles<'view, Message>) -> Self {
        Self {
            label_mark: toggles.label_mark,
            trailing_toggles: vec![toggles.trailing],
            ..self
        }
    }
}

fn drawn_menu_row<'view, Message: Clone + 'view>(
    metrics: MenuRowMetrics,
    content: MenuRowContent<'view, Message>,
    layout: MenuRowLayout,
    press: RowGesture<Message>,
) -> Element<'view, Message> {
    let MenuRowContent {
        icon,
        label,
        value,
        control,
        label_mark,
        trailing_toggles,
    } = content;
    let control_slot = match control {
        RowControl::Absent => None,
        RowControl::Shown(shown_control) => Some(
            container(shown_control)
                .align_right(INLINE_SLIDER_WIDTH_PX)
                .into(),
        ),
    };
    let label_text = metrics.face.text(label).wrapping(Wrapping::None);
    let icon_slot = icon.slot_view(layout.icon_column, metrics.icon_slot_px, Engagement::AtRest);
    let line = Row::new()
        .extend(icon_slot)
        .push(
            container(
                Row::new()
                    .push(label_text)
                    .extend(match label_mark {
                        LabelMark::Absent => None,
                        LabelMark::Shown(shown_mark) => Some(shown_mark),
                    })
                    .spacing(metrics.label_mark_gap_px)
                    .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .clip(true),
        )
        .push(value)
        .extend(control_slot)
        .extend(trailing_toggles)
        .spacing(metrics.item_spacing_px)
        .height(Length::Fill)
        .align_y(Alignment::Center);
    match press {
        RowGesture::Inert => container(line)
            .width(Length::Fill)
            .height(Length::Fill)
            .into(),
        RowGesture::Publishes(press_message) => {
            mouse_area(container(line).width(Length::Fill).height(Length::Fill))
                .on_press(press_message)
                .into()
        }
    }
}

pub(crate) struct RowFrame<'view, Message> {
    pub(crate) leading: Vec<Element<'view, Message>>,
    pub(crate) trailing: Vec<Element<'view, Message>>,
    pub(crate) look: MenuRowLook,
    pub(crate) hover_reaction: RowHoverReaction<Message>,
}

pub(crate) fn framed_menu_row<'view, Message: Clone + 'view>(
    body: Element<'view, Message>,
    frame: RowFrame<'view, Message>,
    metrics: MenuRowMetrics,
) -> Element<'view, Message> {
    let RowFrame {
        leading,
        trailing,
        look,
        hover_reaction,
    } = frame;
    let line = Row::new()
        .extend(leading)
        .push(container(body).width(Length::Fill).height(Length::Fill))
        .extend(trailing)
        .spacing(metrics.item_spacing_px)
        .height(Length::Fill)
        .align_y(Alignment::Center);
    Element::new(PointerTrackedRow {
        body: container(line)
            .width(Length::Fill)
            .height(metrics.row_height_px)
            .padding(Padding::ZERO.horizontal(metrics.side_inset_px))
            .into(),
        look,
        hover_reaction,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SatelliteReach {
    Open(CascadeDirection),
    Closed,
}

#[derive(Clone)]
pub(crate) enum RowHoverReaction<Message> {
    Highlights,
    Reveals {
        reveal: Message,
        satellite_reach: SatelliteReach,
        reveal_delay: Duration,
    },
}
