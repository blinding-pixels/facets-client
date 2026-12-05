ALTER TABLE local_account_bootstrap
  ADD COLUMN first_run_step TEXT
    CHECK (first_run_step IS NULL OR first_run_step IN ('notifications', 'first-space'));
