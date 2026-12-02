INSERT OR IGNORE INTO pinned_sole_groups (menu_topic, group_family)
SELECT 'storage', group_family FROM pinned_sole_groups
WHERE menu_topic = 'hardware' AND group_family IN ('storage_space', 'physical_drive');

INSERT OR IGNORE INTO pinned_instance_groups (menu_topic, group_family, group_instance)
SELECT 'storage', group_family, group_instance FROM pinned_instance_groups
WHERE menu_topic = 'hardware' AND group_family IN ('storage_space', 'physical_drive');

INSERT OR IGNORE INTO pinned_sole_group_items (menu_topic, group_family, item_key)
SELECT 'storage', group_family, item_key FROM pinned_sole_group_items
WHERE menu_topic = 'hardware' AND group_family IN ('storage_space', 'physical_drive');

INSERT OR IGNORE INTO pinned_instance_group_items (menu_topic, group_family, group_instance, item_key)
SELECT 'storage', group_family, group_instance, item_key FROM pinned_instance_group_items
WHERE menu_topic = 'hardware' AND group_family IN ('storage_space', 'physical_drive');

DELETE FROM pinned_sole_groups WHERE menu_topic = 'hardware' AND group_family IN ('storage_space', 'physical_drive');

DELETE FROM pinned_instance_groups WHERE menu_topic = 'hardware' AND group_family IN ('storage_space', 'physical_drive');

DELETE FROM pinned_sole_group_items WHERE menu_topic = 'hardware' AND group_family IN ('storage_space', 'physical_drive');

DELETE FROM pinned_instance_group_items WHERE menu_topic = 'hardware' AND group_family IN ('storage_space', 'physical_drive');
