DROP TABLE rate_limit_backoffs;
CREATE TABLE rate_limit_waits (
    api_source TEXT PRIMARY KEY NOT NULL,
    retry_at_unix_seconds INTEGER NOT NULL,
    http_status INTEGER NOT NULL CHECK (http_status >= 0),
    status_message TEXT NOT NULL
) STRICT;
