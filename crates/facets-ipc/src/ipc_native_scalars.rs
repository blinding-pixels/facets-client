use facets_sync::SpaceId;
use serde_json::Value;

uniffi::custom_type!(SpaceId, String, {
    remote,
    lower: |space_id| space_id.to_string(),
    try_lift: |space_id| Ok(space_id.into()),
});

uniffi::custom_type!(Value, String, {
    remote,
    lower: |value| value.to_string(),
    try_lift: |text| Ok(serde_json::from_str(&text)?),
});

uniffi::custom_type!(usize, u64, {
    remote,
    lower: |count| count as u64,
    try_lift: |count| Ok(usize::try_from(count)?),
});
