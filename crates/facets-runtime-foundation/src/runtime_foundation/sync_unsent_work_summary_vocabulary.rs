#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RuntimeUnsentWorkCounts {
    pub changes: u64,
    pub invites: u64,
    pub membership_steps: u64,
    pub uploads: u64,
}

impl RuntimeUnsentWorkCounts {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}
