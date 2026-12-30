ALTER TABLE shell_settings
    ADD COLUMN window_download_lines_shown INTEGER NOT NULL DEFAULT 0
    CHECK (window_download_lines_shown IN (0, 1));
