#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemovedDeviceRowLine {
    AuthorNotRemoved,
    WithinRemovalFrozenHead,
    AboveRemovalFrozenHead,
    AtOrAfterRemoval,
}

impl RemovedDeviceRowLine {
    pub fn refuses_row(self) -> bool {
        self == Self::AboveRemovalFrozenHead
    }
}
