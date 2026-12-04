use sottomano_system_readings::sqlite_state_store::migrated_in_memory_store;

use super::{
    GroupCollapsing, PanelGroupFraming, PanelLayout, PanelSettingsGroup, PanelSettingsMessage,
    sqlite_panel_layout::{read_layout, write_layout},
};

#[test]
fn panel_layout_survives_a_round_trip() {
    let mut connection = migrated_in_memory_store();
    let stored = PanelLayout {
        group_framing: PanelGroupFraming::Disconnected,
        group_collapsing: GroupCollapsing::StayExpanded,
        float_offset_px: 3.25,
    };
    write_layout(&mut connection, stored).unwrap();
    assert_eq!(read_layout(&mut connection).unwrap(), stored);
}

#[test]
fn an_unwritten_panel_layout_keeps_its_defaults() {
    let mut connection = migrated_in_memory_store();
    assert_eq!(
        read_layout(&mut connection).unwrap(),
        PanelLayout::default()
    );
}

#[test]
fn a_loaded_panel_layout_reads_back_unchanged() {
    let loaded = PanelLayout {
        group_framing: PanelGroupFraming::Disconnected,
        group_collapsing: GroupCollapsing::StayExpanded,
        float_offset_px: 6.0,
    };
    let mut panel_settings_group = PanelSettingsGroup::default();
    let _ = panel_settings_group.update(PanelSettingsMessage::LayoutAdopted(loaded));
    assert_eq!(
        panel_settings_group.group_framing,
        PanelGroupFraming::Disconnected
    );
    assert_eq!(
        panel_settings_group.group_collapsing,
        GroupCollapsing::StayExpanded
    );
    assert!((panel_settings_group.float_offset_px() - 6.0).abs() < f32::EPSILON);
}
