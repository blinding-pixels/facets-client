use serde::Serialize;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

pub const BRIDGE_MAX_ENVELOPE_BYTES: usize = 1024 * 1024;
pub const BRIDGE_MAX_REPLY_ENVELOPE_BYTES: usize = u32::MAX as usize;
pub const BRIDGE_MAX_REQUEST_BODY_BYTES: usize = facets_runtime::DOCUMENT_UPDATE_MAX_BYTES;
pub const BRIDGE_MAX_REPLY_BODY_BYTES: usize = u32::MAX as usize;
const _: () = assert!(BRIDGE_MAX_REQUEST_BODY_BYTES < BRIDGE_MAX_REPLY_BODY_BYTES);
const _: () = assert!(BRIDGE_MAX_ENVELOPE_BYTES <= BRIDGE_MAX_REPLY_ENVELOPE_BYTES);

#[derive(Debug)]
pub enum FrameError {
    Io {
        step: &'static str,
        error: std::io::Error,
        diagnostic: facets_runtime::RuntimeDiagnosticErrorClass,
    },
    Oversized {
        section: &'static str,
        size: usize,
        max: usize,
    },
    Json {
        step: &'static str,
        error: serde_json::Error,
        diagnostic: facets_runtime::RuntimeDiagnosticErrorClass,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameHeader {
    pub envelope_bytes: usize,
    pub body_bytes: usize,
}

impl FrameHeader {
    fn checked(
        envelope_bytes: usize,
        body_bytes: usize,
        max_body_bytes: usize,
        envelope_limit: &'static str,
        body_limit: &'static str,
    ) -> Result<Self, FrameError> {
        let max_envelope_bytes = if max_body_bytes == BRIDGE_MAX_REPLY_BODY_BYTES {
            BRIDGE_MAX_REPLY_ENVELOPE_BYTES
        } else {
            BRIDGE_MAX_ENVELOPE_BYTES
        };
        if envelope_bytes > max_envelope_bytes {
            return Err(FrameError::Oversized {
                section: envelope_limit,
                size: envelope_bytes,
                max: max_envelope_bytes,
            });
        }
        if body_bytes > max_body_bytes {
            return Err(FrameError::Oversized {
                section: body_limit,
                size: body_bytes,
                max: max_body_bytes,
            });
        }
        Ok(Self {
            envelope_bytes,
            body_bytes,
        })
    }
}

#[derive(Debug)]
pub struct BridgeFrame {
    pub envelope: serde_json::Value,
    pub body: Vec<u8>,
}

pub async fn read_frame_header<R>(
    reader: &mut R,
    max_body_bytes: usize,
) -> Result<FrameHeader, FrameError>
where
    R: AsyncRead + Unpin,
{
    let mut prefix = [0_u8; 8];
    reader
        .read_exact(&mut prefix)
        .await
        .map_err(|error| FrameError::Io {
            step: "bridge-frame-prefix-read",
            diagnostic: facets_runtime::IoFailureSite::BridgeFramePrefixReadIo.class(error.kind()),
            error,
        })?;
    let [e0, e1, e2, e3, b0, b1, b2, b3] = prefix;
    FrameHeader::checked(
        u32::from_be_bytes([e0, e1, e2, e3]) as usize,
        u32::from_be_bytes([b0, b1, b2, b3]) as usize,
        max_body_bytes,
        "bridge-frame-incoming-envelope-limit",
        "bridge-frame-incoming-body-limit",
    )
}

pub async fn read_frame_contents<R>(
    reader: &mut R,
    header: FrameHeader,
) -> Result<BridgeFrame, FrameError>
where
    R: AsyncRead + Unpin,
{
    let envelope = read_exact_bytes(
        reader,
        header.envelope_bytes,
        "bridge-frame-envelope-read",
        "bridge-frame-envelope-short-read",
        facets_runtime::IoFailureSite::BridgeFrameEnvelopeReadIo,
        facets_runtime::RuntimeDiagnosticErrorClass::BRIDGE_FRAME_ENVELOPE_SHORT_READ,
    )
    .await?;
    let body = read_exact_bytes(
        reader,
        header.body_bytes,
        "bridge-frame-body-read",
        "bridge-frame-body-short-read",
        facets_runtime::IoFailureSite::BridgeFrameBodyReadIo,
        facets_runtime::RuntimeDiagnosticErrorClass::BRIDGE_FRAME_BODY_SHORT_READ,
    )
    .await?;
    Ok(BridgeFrame {
        envelope: serde_json::from_slice(&envelope).map_err(|error| FrameError::Json {
            step: "bridge-frame-envelope-decode",
            diagnostic: facets_runtime::JsonFailureSite::BridgeFrameEnvelopeDecodeJson
                .class(error.classify()),
            error,
        })?,
        body,
    })
}

pub async fn read_frame<R>(reader: &mut R, max_body_bytes: usize) -> Result<BridgeFrame, FrameError>
where
    R: AsyncRead + Unpin,
{
    let header = read_frame_header(reader, max_body_bytes).await?;
    read_frame_contents(reader, header).await
}

async fn read_exact_bytes<R>(
    reader: &mut R,
    length: usize,
    step: &'static str,
    short_step: &'static str,
    site: facets_runtime::IoFailureSite,
    short_diagnostic: facets_runtime::RuntimeDiagnosticErrorClass,
) -> Result<Vec<u8>, FrameError>
where
    R: AsyncRead + Unpin,
{
    let mut bytes = Vec::new();
    (&mut *reader)
        .take(length as u64)
        .read_to_end(&mut bytes)
        .await
        .map_err(|error| FrameError::Io {
            step,
            diagnostic: site.class(error.kind()),
            error,
        })?;
    if bytes.len() != length {
        return Err(FrameError::Io {
            step: short_step,
            diagnostic: short_diagnostic,
            error: std::io::ErrorKind::UnexpectedEof.into(),
        });
    }
    Ok(bytes)
}

pub async fn write_frame<W, E>(
    writer: &mut W,
    envelope: &E,
    body: &[u8],
    max_body_bytes: usize,
) -> Result<(), FrameError>
where
    W: AsyncWrite + Unpin,
    E: Serialize,
{
    let envelope = serde_json::to_vec(envelope).map_err(|error| FrameError::Json {
        step: "bridge-frame-envelope-encode",
        diagnostic: facets_runtime::JsonFailureSite::BridgeFrameEnvelopeEncodeJson
            .class(error.classify()),
        error,
    })?;
    let header = FrameHeader::checked(
        envelope.len(),
        body.len(),
        max_body_bytes,
        "bridge-frame-outgoing-envelope-limit",
        "bridge-frame-outgoing-body-limit",
    )?;
    writer
        .write_all(&(header.envelope_bytes as u32).to_be_bytes())
        .await
        .map_err(|error| FrameError::Io {
            step: "bridge-frame-envelope-length-write",
            diagnostic: facets_runtime::IoFailureSite::BridgeFrameEnvelopeLengthWriteIo
                .class(error.kind()),
            error,
        })?;
    writer
        .write_all(&(header.body_bytes as u32).to_be_bytes())
        .await
        .map_err(|error| FrameError::Io {
            step: "bridge-frame-body-length-write",
            diagnostic: facets_runtime::IoFailureSite::BridgeFrameBodyLengthWriteIo
                .class(error.kind()),
            error,
        })?;
    writer
        .write_all(&envelope)
        .await
        .map_err(|error| FrameError::Io {
            step: "bridge-frame-envelope-write",
            diagnostic: facets_runtime::IoFailureSite::BridgeFrameEnvelopeWriteIo
                .class(error.kind()),
            error,
        })?;
    writer
        .write_all(body)
        .await
        .map_err(|error| FrameError::Io {
            step: "bridge-frame-body-write",
            diagnostic: facets_runtime::IoFailureSite::BridgeFrameBodyWriteIo.class(error.kind()),
            error,
        })?;
    writer.flush().await.map_err(|error| FrameError::Io {
        step: "bridge-frame-flush",
        diagnostic: facets_runtime::IoFailureSite::BridgeFrameFlushIo.class(error.kind()),
        error,
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use tokio::io::AsyncWriteExt;

    use super::*;

    #[tokio::test]
    async fn frame_round_trip_carries_the_body_outside_the_json_envelope() {
        let (mut left, mut right) = tokio::io::duplex(1024 * 1024);
        let envelope = json!({ "command": "facets_documents_get_project_document" });
        let body = (0..=255_u8).cycle().take(300_000).collect::<Vec<_>>();
        let writer = tokio::spawn(async move {
            write_frame(&mut left, &envelope, &body, BRIDGE_MAX_REPLY_BODY_BYTES)
                .await
                .unwrap();
            (envelope, body)
        });
        let frame = read_frame(&mut right, BRIDGE_MAX_REPLY_BODY_BYTES)
            .await
            .unwrap();
        let (envelope, body) = writer.await.unwrap();
        assert_eq!(frame.envelope, envelope);
        assert_eq!(frame.body, body);
    }

    #[tokio::test]
    async fn an_oversized_frame_writes_nothing_so_the_stream_stays_usable() {
        let (mut left, mut right) = tokio::io::duplex(64);
        let oversized = vec![0_u8; BRIDGE_MAX_REQUEST_BODY_BYTES + 1];
        assert!(matches!(
            write_frame(
                &mut left,
                &json!({}),
                &oversized,
                BRIDGE_MAX_REQUEST_BODY_BYTES
            )
            .await,
            Err(FrameError::Oversized { .. })
        ));
        write_frame(
            &mut left,
            &json!({ "after": true }),
            b"ok",
            BRIDGE_MAX_REQUEST_BODY_BYTES,
        )
        .await
        .unwrap();
        let frame = read_frame(&mut right, BRIDGE_MAX_REQUEST_BODY_BYTES)
            .await
            .unwrap();
        assert_eq!(frame.envelope, json!({ "after": true }));
        assert_eq!(frame.body, b"ok");
    }

    #[tokio::test]
    async fn reply_envelopes_may_exceed_one_mebibyte_while_request_envelopes_stay_capped() {
        let large_text = "x".repeat(BRIDGE_MAX_ENVELOPE_BYTES + 64);
        let large_envelope = json!({ "payload": large_text });
        let (mut left, mut right) = tokio::io::duplex(256 * 1024);
        assert!(matches!(
            write_frame(
                &mut left,
                &large_envelope,
                &[],
                BRIDGE_MAX_REQUEST_BODY_BYTES
            )
            .await,
            Err(FrameError::Oversized { .. })
        ));
        let expected = large_envelope.clone();
        let writer = tokio::spawn(async move {
            write_frame(&mut left, &large_envelope, &[], BRIDGE_MAX_REPLY_BODY_BYTES)
                .await
                .unwrap();
        });
        let frame = read_frame(&mut right, BRIDGE_MAX_REPLY_BODY_BYTES)
            .await
            .unwrap();
        writer.await.unwrap();
        assert_eq!(frame.envelope, expected);
    }
}
