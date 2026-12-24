ALTER TABLE appearance_settings
    ADD COLUMN panel_groups_disconnected INTEGER NOT NULL DEFAULT 0
    CHECK (panel_groups_disconnected IN (0, 1));
ALTER TABLE appearance_settings
    ADD COLUMN panel_float_offset_px REAL NOT NULL DEFAULT 0.0
    CHECK (panel_float_offset_px >= 0);
ALTER TABLE appearance_settings
    ADD COLUMN edge_shadow_shown INTEGER NOT NULL DEFAULT 1
    CHECK (edge_shadow_shown IN (0, 1));
ALTER TABLE appearance_settings
    ADD COLUMN edge_shadow_opacity REAL NOT NULL DEFAULT 1.0
    CHECK (edge_shadow_opacity BETWEEN 0 AND 1);
ALTER TABLE appearance_settings
    ADD COLUMN edge_shadow_reach_px REAL NOT NULL DEFAULT 70.0
    CHECK (edge_shadow_reach_px >= 0);

CREATE TABLE layer_styles (
    layer_name TEXT PRIMARY KEY NOT NULL
        CHECK (layer_name IN ('panels', 'sidebar', 'overlays', 'tooltips', 'menus')),
    opacity REAL NOT NULL CHECK (opacity BETWEEN 0 AND 1),
    corner_radius_px REAL NOT NULL CHECK (corner_radius_px >= 0),
    backdrop_blurred INTEGER NOT NULL CHECK (backdrop_blurred IN (0, 1)),
    shadow_cast INTEGER NOT NULL CHECK (shadow_cast IN (0, 1)),
    shadow_softness_px REAL NOT NULL CHECK (shadow_softness_px >= 0),
    shadow_opacity REAL NOT NULL CHECK (shadow_opacity BETWEEN 0 AND 1),
    outline_drawn INTEGER NOT NULL CHECK (outline_drawn IN (0, 1)),
    outline_opacity REAL NOT NULL CHECK (outline_opacity BETWEEN 0 AND 1)
) STRICT;

DROP TABLE layer_overrides;
DROP TABLE theme_selection;
