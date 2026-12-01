use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DispatchCommandTransport {
    Tauri,
    LocalBridge,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transport_serde_round_trip() {
        let value = serde_json::to_value(DispatchCommandTransport::LocalBridge).unwrap();
        assert_eq!(value, serde_json::json!("local-bridge"));
        assert_eq!(
            serde_json::from_value::<DispatchCommandTransport>(value).unwrap(),
            DispatchCommandTransport::LocalBridge
        );
    }
}
