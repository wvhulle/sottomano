DROP TABLE rate_limit_waits;
CREATE TABLE rate_limit_backoffs (
    api_source TEXT PRIMARY KEY NOT NULL,
    retry_at_unix_seconds INTEGER NOT NULL,
    failed_attempts INTEGER NOT NULL CHECK (failed_attempts >= 0),
    http_status INTEGER NOT NULL CHECK (http_status >= 0),
    status_message TEXT NOT NULL
) STRICT;
