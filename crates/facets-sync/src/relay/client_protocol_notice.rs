use std::sync::atomic::{AtomicU64, Ordering};

use crate::{
    RELAY_CLIENT_PROTOCOL, RELAY_MINIMUM_CLIENT_PROTOCOL_FROM_HEADER,
    RELAY_MINIMUM_CLIENT_PROTOCOL_HEADER,
};

static STOPS_SYNCING_AT_UNIX_SECONDS: AtomicU64 = AtomicU64::new(0);

pub fn relay_client_protocol_deadline_unix_seconds() -> Option<u64> {
    match STOPS_SYNCING_AT_UNIX_SECONDS.load(Ordering::Acquire) {
        0 => None,
        seconds => Some(seconds),
    }
}

pub(crate) fn observe_reqwest_answer(
    status: reqwest::StatusCode,
    headers: &reqwest::header::HeaderMap,
) {
    observe(
        status.is_success(),
        headers
            .get(RELAY_MINIMUM_CLIENT_PROTOCOL_HEADER)
            .map(reqwest::header::HeaderValue::as_bytes),
        headers
            .get(RELAY_MINIMUM_CLIENT_PROTOCOL_FROM_HEADER)
            .map(reqwest::header::HeaderValue::as_bytes),
    );
}

pub(crate) fn observe_websocket_answer(
    status: tokio_tungstenite::tungstenite::http::StatusCode,
    headers: &tokio_tungstenite::tungstenite::http::HeaderMap,
) {
    observe(
        status.is_success() || status.is_informational(),
        headers
            .get(RELAY_MINIMUM_CLIENT_PROTOCOL_HEADER)
            .map(tokio_tungstenite::tungstenite::http::HeaderValue::as_bytes),
        headers
            .get(RELAY_MINIMUM_CLIENT_PROTOCOL_FROM_HEADER)
            .map(tokio_tungstenite::tungstenite::http::HeaderValue::as_bytes),
    );
}

fn observe(answered: bool, minimum: Option<&[u8]>, from: Option<&[u8]>) {
    match (parse(minimum), parse(from)) {
        (Some(minimum), Some(from)) if minimum > u64::from(RELAY_CLIENT_PROTOCOL) && from > 0 => {
            STOPS_SYNCING_AT_UNIX_SECONDS.store(from, Ordering::Release);
        }
        _ if answered => STOPS_SYNCING_AT_UNIX_SECONDS.store(0, Ordering::Release),
        _ => {}
    }
}

fn parse(value: Option<&[u8]>) -> Option<u64> {
    let text = match std::str::from_utf8(value?) {
        Ok(text) => text,
        Err(std::str::Utf8Error { .. }) => return None,
    };
    match text.parse::<u64>() {
        Ok(number) => Some(number),
        Err(std::num::ParseIntError { .. }) => None,
    }
}
