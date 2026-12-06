CREATE TABLE alert_watches (
    group_family TEXT NOT NULL CHECK (group_family <> ''),
    group_instance TEXT NOT NULL,
    indicator_name TEXT NOT NULL,
    watching TEXT NOT NULL CHECK (watching IN ('watched', 'unwatched')),
    PRIMARY KEY (group_family, group_instance, indicator_name)
) STRICT;
