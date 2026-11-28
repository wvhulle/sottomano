INSERT OR IGNORE INTO pinned_sole_groups (menu_topic, group_family)
SELECT menu_topic, 'vpn_tunnels' FROM pinned_sole_groups
WHERE group_family IN ('wireguard_tunnels', 'network_manager_vpns');

INSERT OR IGNORE INTO pinned_sole_group_items (menu_topic, group_family, item_key)
SELECT menu_topic, 'vpn_tunnels', item_key FROM pinned_sole_group_items
WHERE group_family IN ('wireguard_tunnels', 'network_manager_vpns');

DELETE FROM pinned_sole_groups
WHERE group_family IN ('wireguard_tunnels', 'network_manager_vpns');

DELETE FROM pinned_sole_group_items
WHERE group_family IN ('wireguard_tunnels', 'network_manager_vpns');
