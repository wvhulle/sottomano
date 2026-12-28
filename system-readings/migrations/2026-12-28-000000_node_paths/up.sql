DROP TABLE panel_pins;
DROP TABLE alert_watches;

CREATE TABLE panel_pins (
    node_path TEXT PRIMARY KEY NOT NULL CHECK (json_valid(node_path))
) STRICT;

CREATE TABLE alert_watches (
    node_path TEXT PRIMARY KEY NOT NULL CHECK (json_valid(node_path)),
    watching TEXT NOT NULL CHECK (watching IN ('watched', 'unwatched'))
) STRICT;

INSERT INTO panel_pins (node_path)
VALUES ('{"Group":{"Agenda":"Notification"}}'), ('{"Group":{"Session":"Tray"}}');
