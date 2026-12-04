ALTER TABLE appearance_settings
    ADD COLUMN empty_menu_groups_shown INTEGER NOT NULL DEFAULT 0
    CHECK (empty_menu_groups_shown IN (0, 1));
