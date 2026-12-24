CREATE TABLE theme_selection (
    id INTEGER PRIMARY KEY NOT NULL CHECK (id = 0),
    shell_theme TEXT NOT NULL
        CHECK (shell_theme IN ('clear', 'office', 'frosted', 'floating_glass')),
    group_framing TEXT CHECK (group_framing IN ('joined', 'disconnected')),
    float_offset_px REAL CHECK (float_offset_px >= 0),
    edge_shadow_visibility TEXT CHECK (edge_shadow_visibility IN ('shown', 'hidden')),
    edge_shadow_opacity REAL CHECK (edge_shadow_opacity BETWEEN 0 AND 1),
    edge_shadow_reach_px REAL CHECK (edge_shadow_reach_px >= 0)
) STRICT;

INSERT INTO theme_selection (id, shell_theme) VALUES (0, 'clear');

CREATE TABLE layer_overrides (
    layer_name TEXT PRIMARY KEY NOT NULL
        CHECK (layer_name IN ('panels', 'sidebar', 'overlays', 'tooltips', 'menus')),
    opacity REAL CHECK (opacity BETWEEN 0 AND 1),
    corner_radius_px REAL CHECK (corner_radius_px >= 0),
    backdrop_blur TEXT CHECK (backdrop_blur IN ('blurred', 'clear')),
    shadow_casting TEXT CHECK (shadow_casting IN ('cast', 'omitted')),
    shadow_softness_px REAL CHECK (shadow_softness_px >= 0),
    shadow_opacity REAL CHECK (shadow_opacity BETWEEN 0 AND 1),
    outline_tracing TEXT CHECK (outline_tracing IN ('drawn', 'omitted')),
    outline_opacity REAL CHECK (outline_opacity BETWEEN 0 AND 1)
) STRICT;

DROP TABLE layer_styles;

ALTER TABLE appearance_settings DROP COLUMN panel_groups_disconnected;
ALTER TABLE appearance_settings DROP COLUMN panel_float_offset_px;
ALTER TABLE appearance_settings DROP COLUMN edge_shadow_shown;
ALTER TABLE appearance_settings DROP COLUMN edge_shadow_opacity;
ALTER TABLE appearance_settings DROP COLUMN edge_shadow_reach_px;
