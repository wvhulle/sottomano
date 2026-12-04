use super::*;

#[test]
fn playstation_and_xbox_names_select_the_same_buttons() {
    let config: GamepadBindingsConfig = toml::from_str(
        "[typed_keys]\ncross = \"Return\"\nb = \"Escape\"\ncreate = \"Tab\"\nmenu = \
         \"space\"\n[compositor_actions]\nl1 = \"move_left\"\nps = \"toggle_overview\"\n",
    )
    .unwrap();
    assert_eq!(
        config.claimed_role(GamepadButton::Back),
        Some(ButtonRole::TypedKey("Tab"))
    );
    assert_eq!(
        config.claimed_role(GamepadButton::Start),
        Some(ButtonRole::TypedKey("space"))
    );
    assert_eq!(
        config.claimed_role(GamepadButton::South),
        Some(ButtonRole::TypedKey("Return"))
    );
    assert_eq!(
        config.claimed_role(GamepadButton::East),
        Some(ButtonRole::TypedKey("Escape"))
    );
    assert_eq!(
        config.claimed_role(GamepadButton::LeftShoulder),
        Some(ButtonRole::Compositor(CompositorAction::MoveLeft))
    );
    assert_eq!(
        config.claimed_role(GamepadButton::Guide),
        Some(ButtonRole::Compositor(CompositorAction::ToggleOverview))
    );
}

#[test]
fn a_button_in_two_sections_is_reported_and_the_first_purpose_wins() {
    let mut config = GamepadBindingsConfig::default();
    config
        .compositor_actions
        .insert(GamepadButton::LeftTrigger, CompositorAction::CloseWindow);
    assert_eq!(
        config.conflicting_buttons(),
        BTreeSet::from([GamepadButton::LeftTrigger])
    );
    assert_eq!(
        config.claimed_role(GamepadButton::LeftTrigger),
        Some(ButtonRole::PushToTalk)
    );
}
