DROP TABLE alert_watches;
DROP TABLE panel_pins;

CREATE TABLE panel_pins (
    group_family TEXT NOT NULL CHECK (group_family <> ''),
    group_instance TEXT NOT NULL,
    indicator_name TEXT NOT NULL,
    PRIMARY KEY (group_family, group_instance, indicator_name)
) STRICT;

CREATE TABLE alert_watches (
    group_family TEXT NOT NULL CHECK (group_family <> ''),
    group_instance TEXT NOT NULL,
    indicator_name TEXT NOT NULL,
    watching TEXT NOT NULL CHECK (watching IN ('watched', 'unwatched')),
    PRIMARY KEY (group_family, group_instance, indicator_name)
) STRICT;

INSERT INTO panel_pins (group_family, group_instance, indicator_name)
VALUES ('notification', '', ''), ('tray', '', '');
