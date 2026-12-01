DROP INDEX shell_mutation_ledger_ack_idx;
DROP TABLE shell_mutation_ledger;

CREATE TABLE shell_mutation_ledger (
  workspace_id TEXT NOT NULL CHECK (length(trim(workspace_id)) > 0),
  client_mutation_id TEXT NOT NULL CHECK (length(trim(client_mutation_id)) > 0),
  mutation_kind TEXT NOT NULL CHECK (length(trim(mutation_kind)) > 0),
  request_sha256 TEXT NOT NULL CHECK (length(request_sha256) = 64),
  shell_state_generation INTEGER NOT NULL CHECK (shell_state_generation > 0),
  response_envelope_json TEXT NOT NULL CHECK (json_valid(response_envelope_json)),
  committed_at_unix_ms INTEGER NOT NULL CHECK (committed_at_unix_ms > 0),
  PRIMARY KEY (workspace_id, client_mutation_id)
);
