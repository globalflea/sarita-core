// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Binary framing codec for Write-Ahead Log records.

/// Default magic header for binary WAL files ("WAL1" = `0x57414C31`).
pub const DEFAULT_WAL_BINARY_MAGIC: u32 = 0x5741_4C31;

/// Fixed byte length of the binary WAL frame header:
/// 4 bytes (Magic) + 8 bytes (Seq) + 8 bytes (Timestamp) + 4 bytes (Len) + 8 bytes (CRC) = 32 bytes.
pub const WAL_HEADER_SIZE: usize = 32;

/// Decoded frame header contents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameHeader {
    /// 4-byte stream magic identifier.
    pub magic: u32,
    /// Monotonic sequence number.
    pub sequence_number: u64,
    /// Epoch timestamp in milliseconds.
    pub timestamp_millis: i64,
    /// Byte length of payload immediately following header.
    pub payload_length: u32,
    /// CRC64-IEEE checksum of the payload bytes.
    pub crc64: u64,
}

/// Binary framing codec.
pub struct WALFrame;

impl WALFrame {
    /// Encodes a 32-byte binary frame header into a pre-allocated array.
    #[must_use]
    pub fn encode_header(header: FrameHeader) -> [u8; WAL_HEADER_SIZE] {
        let mut buf = [0u8; WAL_HEADER_SIZE];
        buf[0..4].copy_from_slice(&header.magic.to_be_bytes());
        buf[4..12].copy_from_slice(&header.sequence_number.to_be_bytes());
        buf[12..20].copy_from_slice(&header.timestamp_millis.to_be_bytes());
        buf[20..24].copy_from_slice(&header.payload_length.to_be_bytes());
        buf[24..32].copy_from_slice(&header.crc64.to_be_bytes());
        buf
    }

    /// Decodes a 32-byte binary frame header from a slice.
    #[must_use]
    pub fn decode_header(bytes: &[u8]) -> Option<FrameHeader> {
        if bytes.len() < WAL_HEADER_SIZE {
            return None;
        }

        let magic = u32::from_be_bytes(bytes[0..4].try_into().ok()?);
        let sequence_number = u64::from_be_bytes(bytes[4..12].try_into().ok()?);
        let timestamp_millis = i64::from_be_bytes(bytes[12..20].try_into().ok()?);
        let payload_length = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
        let crc64 = u64::from_be_bytes(bytes[24..32].try_into().ok()?);

        Some(FrameHeader {
            magic,
            sequence_number,
            timestamp_millis,
            payload_length,
            crc64,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_frame_header_roundtrip() {
        let h = FrameHeader {
            magic: DEFAULT_WAL_BINARY_MAGIC,
            sequence_number: 1042,
            timestamp_millis: 1_700_000_000_000,
            payload_length: 512,
            crc64: 0xDEAD_BEEF_CAFE_BABE,
        };
        let bytes = WALFrame::encode_header(h);
        assert_eq!(bytes.len(), WAL_HEADER_SIZE);
        let decoded = WALFrame::decode_header(&bytes).expect("decodes header");
        assert_eq!(decoded, h);
    }
}
