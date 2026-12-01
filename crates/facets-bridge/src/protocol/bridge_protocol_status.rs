use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProtocolStatus {
    Ok,
    Blocked,
    Denied,
    InvalidRequest,
    Unavailable,
    SessionExpired,
    HostNotRunning,
    InternalError,
}

pub fn exit_code_for_status(status: ProtocolStatus) -> u8 {
    match status {
        ProtocolStatus::Ok => 0,
        ProtocolStatus::InvalidRequest => 2,
        ProtocolStatus::Denied => 3,
        ProtocolStatus::Blocked => 4,
        ProtocolStatus::SessionExpired => 5,
        ProtocolStatus::Unavailable | ProtocolStatus::HostNotRunning => 7,
        ProtocolStatus::InternalError => 70,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_code_mapping_covers_all_statuses() {
        let cases = [
            (ProtocolStatus::Ok, 0),
            (ProtocolStatus::Blocked, 4),
            (ProtocolStatus::Denied, 3),
            (ProtocolStatus::InvalidRequest, 2),
            (ProtocolStatus::Unavailable, 7),
            (ProtocolStatus::SessionExpired, 5),
            (ProtocolStatus::HostNotRunning, 7),
            (ProtocolStatus::InternalError, 70),
        ];
        for (status, code) in cases {
            assert_eq!(exit_code_for_status(status), code);
        }
    }
}
