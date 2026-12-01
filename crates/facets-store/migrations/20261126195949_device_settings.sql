CREATE TABLE device_settings (
  singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
  lock_after_seconds INTEGER NOT NULL CHECK (lock_after_seconds IN (0, 60, 300, 900, 3600)),
  notification_show TEXT NOT NULL CHECK (notification_show IN ('content', 'name-only', 'nothing'))
) STRICT;
