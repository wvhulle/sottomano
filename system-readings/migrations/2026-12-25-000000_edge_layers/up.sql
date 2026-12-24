CREATE TABLE edge_layers (
    edge TEXT PRIMARY KEY NOT NULL CHECK (edge IN ('top', 'bottom', 'left')),
    resting_form TEXT NOT NULL CHECK (resting_form IN ('shown', 'compact', 'hidden')),
    window_overlap TEXT NOT NULL CHECK (window_overlap IN ('reserved', 'overlapped'))
) STRICT;

INSERT INTO edge_layers (edge, resting_form, window_overlap) VALUES
    ('top', 'shown', 'reserved'),
    ('bottom', 'shown', 'reserved'),
    ('left', 'shown', 'reserved');
