use std::collections::HashMap;

use super::{
    BodyFormat, FocusedWindowPolicy, NotificationSeverity, NotifyRequest, SenderBinding,
    TitledWindow, ToastExpiry, ToastWindowTarget, action_meanings::ActionMeaning, toast_hint_names,
};

#[test]
fn only_stated_action_meanings_travel_as_a_hint() {
    let request: NotifyRequest = serde_json::from_str(
        r#"{
            "summary": "Downloaded",
            "program": "firefox",
            "actions": [
                {"key": "open", "label": "Open", "meaning": {"stated": "open"}},
                {"key": "other", "label": "Other"}
            ]
        }"#,
    )
    .unwrap();
    let hints = request.bus_hints(SenderBinding::Independent);
    let stated_meanings: HashMap<String, ActionMeaning> = hints
        .get(toast_hint_names::ACTION_MEANINGS)
        .and_then(|meanings_json| <&str>::try_from(meanings_json).ok())
        .map(|meanings_json| serde_json::from_str(meanings_json).unwrap())
        .unwrap();
    assert_eq!(
        stated_meanings,
        HashMap::from([("open".to_owned(), ActionMeaning::Open)])
    );
}

#[test]
fn a_minimal_request_shows_a_normal_toast_at_the_sender_window() {
    let request: NotifyRequest =
        serde_json::from_str(r#"{"summary": "Turn complete", "program": "maki"}"#).unwrap();
    assert_eq!(request.window, ToastWindowTarget::SenderWindow);
    assert_eq!(request.notification.severity, NotificationSeverity::Normal);
    assert_eq!(
        request.notification.focused_window,
        FocusedWindowPolicy::Show
    );
    assert!(request.notification.body.is_empty());
    assert_eq!(request.format, BodyFormat::Literal);
}

#[test]
fn a_full_request_names_its_window_body_and_actions() {
    let request: NotifyRequest = serde_json::from_str(
        r#"{
            "summary": "Cursor finished in sottomano",
            "program": "cursor",
            "severity": "critical",
            "focused_window": "skip",
            "body": "**Done.**",
            "format": "markdown",
            "actions": [{"key": "move", "label": "Move here"}],
            "window": {"titled-window": {"app_id": "cursor", "title_part": "sottomano"}}
        }"#,
    )
    .unwrap();
    assert_eq!(
        request.window,
        ToastWindowTarget::TitledWindow(TitledWindow {
            app_id: "cursor".to_owned(),
            title_part: "sottomano".to_owned(),
        })
    );
    assert_eq!(request.format, BodyFormat::Markdown);
    assert_eq!(request.notification.actions[0].key, "move");
    assert_eq!(
        request.notification.focused_window,
        FocusedWindowPolicy::Skip
    );
}

#[test]
fn a_requested_expiry_travels_as_a_millisecond_hint() {
    let request: NotifyRequest = serde_json::from_str(
        r#"{"summary": "Bash failed", "program": "claude", "expiry": {"after-millis": 5000}}"#,
    )
    .unwrap();
    assert_eq!(request.expiry, ToastExpiry::AfterMillis(5000));
    let hints = request.bus_hints(SenderBinding::Independent);
    assert_eq!(
        hints
            .get(toast_hint_names::EXPIRE_AFTER_MILLIS)
            .and_then(|millis| u32::try_from(millis).ok()),
        Some(5000)
    );
}

#[test]
fn a_request_without_expiry_sends_no_expiry_hint() {
    let request: NotifyRequest =
        serde_json::from_str(r#"{"summary": "Turn complete", "program": "maki"}"#).unwrap();
    assert_eq!(request.expiry, ToastExpiry::SeverityDefault);
    assert!(
        !request
            .bus_hints(SenderBinding::Independent)
            .contains_key(toast_hint_names::EXPIRE_AFTER_MILLIS)
    );
}

#[test]
fn literal_bodies_are_escaped() {
    assert_eq!(
        BodyFormat::Literal.markup("cargo test <all> & more"),
        "cargo test &lt;all&gt; &amp; more"
    );
}

#[test]
fn html_bodies_pass_unchanged() {
    assert_eq!(BodyFormat::Html.markup("<b>done</b>"), "<b>done</b>");
}

#[test]
fn markdown_bodies_render_as_html_with_raw_html_shown_as_text() {
    assert_eq!(
        BodyFormat::Markdown.markup("**nobody** adds `services.bootvine` <now>"),
        "<p><strong>nobody</strong> adds <code>services.bootvine</code> &lt;now&gt;</p>\n"
    );
}

#[test]
fn a_browser_window_target_and_a_replaced_toast_travel_as_hints() {
    let request: NotifyRequest = serde_json::from_str(
        r#"{
            "summary": "Downloading",
            "program": "firefox",
            "window": {"browser-window": 17},
            "replacement": {"replacing": 5}
        }"#,
    )
    .unwrap();
    let hints = request.bus_hints(SenderBinding::Independent);
    assert_eq!(
        hints
            .get(toast_hint_names::BROWSER_WINDOW)
            .and_then(|window_number| i32::try_from(window_number).ok()),
        Some(17)
    );
    assert_eq!(
        hints
            .get(toast_hint_names::REPLACES_TOAST)
            .and_then(|replaced_toast| u32::try_from(replaced_toast).ok()),
        Some(5)
    );
}
