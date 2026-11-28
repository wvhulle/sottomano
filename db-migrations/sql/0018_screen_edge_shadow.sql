CREATE TABLE IF NOT EXISTS screen_edge_shadow (
    id INTEGER PRIMARY KEY CHECK (id = 0),
    shown INTEGER NOT NULL,
    opacity REAL NOT NULL,
    reach_px REAL NOT NULL
);
