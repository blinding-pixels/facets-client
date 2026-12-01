UPDATE sync_mls_group_epochs
SET serialized_group_state = unhex(
  '03' || (
    SELECT group_concat(printf('%02x', snapshot.value), '' ORDER BY snapshot.key)
    FROM json_each(CAST(sync_mls_group_epochs.serialized_group_state AS TEXT), '$.storage_snapshot') AS snapshot
  )
)
WHERE json_valid(CAST(serialized_group_state AS TEXT))
  AND json_extract(CAST(serialized_group_state AS TEXT), '$.version') = 2;

UPDATE space_membership_reconciliation_candidates
SET serialized_group_state = unhex(
  '03' || (
    SELECT group_concat(printf('%02x', snapshot.value), '' ORDER BY snapshot.key)
    FROM json_each(CAST(space_membership_reconciliation_candidates.serialized_group_state AS TEXT), '$.storage_snapshot') AS snapshot
  )
)
WHERE json_valid(CAST(serialized_group_state AS TEXT))
  AND json_extract(CAST(serialized_group_state AS TEXT), '$.version') = 2;
