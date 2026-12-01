use crate::runtime_foundation::command_status::LocalRuntimeState;

pub fn data_open(state: LocalRuntimeState) -> bool {
    !matches!(state, LocalRuntimeState::Locked | LocalRuntimeState::Error)
}
