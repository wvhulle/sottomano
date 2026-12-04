use std::{collections::BTreeMap, time::Duration};

use tokio::time::Instant;

use super::steam_dongle_hidraw::DongleInterface;

pub const CORRELATION_WINDOW: Duration = Duration::from_millis(25);

#[must_use]
pub fn serial_number_from_steam_handle(steam_handle: u64) -> String {
    let handle_digits = format!("{steam_handle:X}");
    let (family_letter, unit_digits) = handle_digits.split_at(handle_digits.len().min(1));
    format!("{family_letter}X{unit_digits}")
}

#[must_use]
pub fn sole_remaining_pair<'pads, 'interfaces, Pad>(
    unassigned_pads: &'pads [Pad],
    free_live_interfaces: &'interfaces [&'interfaces DongleInterface],
) -> Option<(&'pads Pad, &'interfaces DongleInterface)> {
    let [pad] = unassigned_pads else {
        return None;
    };
    let [interface] = free_live_interfaces else {
        return None;
    };
    Some((pad, interface))
}

#[must_use]
pub fn interface_changing_with_edge(
    edge_at: Instant,
    latest_button_change: &BTreeMap<DongleInterface, Instant>,
    is_candidate: impl Fn(&DongleInterface) -> bool,
) -> Option<&DongleInterface> {
    let mut candidates = latest_button_change
        .iter()
        .filter(|(interface, changed_at)| {
            is_candidate(interface)
                && edge_at.saturating_duration_since(**changed_at) <= CORRELATION_WINDOW
                && changed_at.saturating_duration_since(edge_at) <= CORRELATION_WINDOW
        })
        .map(|(interface, _)| interface);
    let sole_candidate = candidates.next()?;
    candidates.next().is_none().then_some(sole_candidate)
}
