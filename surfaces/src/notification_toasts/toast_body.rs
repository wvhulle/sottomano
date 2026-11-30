use maud::{Markup, Render, html};
use sottomano_system_readings::desktop_notifications::notification_data::NotificationBody;

#[derive(Debug, Clone)]
pub enum ToastBody {
    Bodiless,
    Structured(Markup),
}

impl PartialEq for ToastBody {
    fn eq(&self, other: &Self) -> bool {
        match self {
            ToastBody::Bodiless => matches!(other, ToastBody::Bodiless),
            ToastBody::Structured(markup) => match other {
                ToastBody::Structured(other_markup) => markup.0 == other_markup.0,
                ToastBody::Bodiless => false,
            },
        }
    }
}

impl From<Markup> for ToastBody {
    fn from(markup: Markup) -> Self {
        ToastBody::Structured(markup)
    }
}

impl From<ToastBody> for NotificationBody {
    fn from(toast_body: ToastBody) -> Self {
        NotificationBody::from(&toast_body)
    }
}

impl From<&ToastBody> for NotificationBody {
    fn from(toast_body: &ToastBody) -> Self {
        match toast_body {
            ToastBody::Bodiless => NotificationBody::Bodiless,
            ToastBody::Structured(markup) => NotificationBody::Text(markup.0.clone()),
        }
    }
}

pub fn definition_list<Term: Render, Value: Render>(
    rows: impl IntoIterator<Item = (Term, Value)>,
) -> Markup {
    html! {
        dl {
            @for (term, value) in rows {
                dt { (term) }
                dd { (value) }
            }
        }
    }
}
