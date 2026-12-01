ALTER TABLE vault_workspace_grants ADD COLUMN local_device_id TEXT NOT NULL DEFAULT '';
UPDATE vault_workspace_grants SET local_device_id = device_id;
