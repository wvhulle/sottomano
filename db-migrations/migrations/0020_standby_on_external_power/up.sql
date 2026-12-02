CREATE TABLE IF NOT EXISTS standby_on_external_power (
    id INTEGER PRIMARY KEY CHECK (id = 0),
    permitted INTEGER NOT NULL
);
