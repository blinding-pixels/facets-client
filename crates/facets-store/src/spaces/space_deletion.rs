#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpaceDeletionReport {
    pub invite_rows_deleted: usize,
    pub device_admission_rows_deleted: usize,
    pub local_file_rows_deleted: usize,
}
