//! The wire protocol between the core and a native addon process
//! (docs/native/NATIVE-PLAN.md section 2). Shared by both sides.
//!
//! A frame is a 4-byte little-endian length, then that many bytes of UTF-8
//! JSON, an object whose `type` field names the message. The core writes to
//! the addon's stdin and reads its stdout. Stderr is the addon's log.

use std::io::{self, Read, Write};

/// Version of the frame format and message set. Checked in the handshake.
pub const PROTOCOL: u64 = 1;

/// The value of `binaries[].entry` for this contract.
pub const ENTRY: &str = "pandore-process-1";

/// The host API version this SDK is built for (W4: `0.1.0` until a release).
pub const API: &str = "0.1.0";

/// Reads one frame. `Ok(None)` at a clean end of input before a frame.
pub fn read_frame(r: &mut impl Read, max: usize) -> io::Result<Option<Vec<u8>>> {
    let mut len = [0u8; 4];
    let mut got = 0;
    while got < 4 {
        match r.read(&mut len[got..])? {
            0 if got == 0 => return Ok(None),
            0 => return Err(io::ErrorKind::UnexpectedEof.into()),
            n => got += n,
        }
    }
    let len = u32::from_le_bytes(len) as usize;
    if len > max {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("frame of {len} bytes over the {max} limit"),
        ));
    }
    let mut buf = vec![0; len];
    r.read_exact(&mut buf)?;
    Ok(Some(buf))
}

/// Writes one frame and flushes.
pub fn write_frame(w: &mut impl Write, json: &[u8]) -> io::Result<()> {
    let len = u32::try_from(json.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "frame too large"))?;
    w.write_all(&len.to_le_bytes())?;
    w.write_all(json)?;
    w.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_round_trip() {
        let mut buf = Vec::new();
        write_frame(&mut buf, br#"{"type":"done"}"#).unwrap();
        write_frame(&mut buf, b"{}").unwrap();
        let mut r = &buf[..];
        assert_eq!(
            read_frame(&mut r, 64).unwrap().unwrap(),
            br#"{"type":"done"}"#
        );
        assert_eq!(read_frame(&mut r, 64).unwrap().unwrap(), b"{}");
        assert_eq!(read_frame(&mut r, 64).unwrap(), None);
    }

    #[test]
    fn a_frame_over_the_limit_is_refused() {
        let mut buf = Vec::new();
        write_frame(&mut buf, &[b' '; 65]).unwrap();
        let err = read_frame(&mut &buf[..], 64).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn a_cut_frame_is_an_error() {
        let mut buf = Vec::new();
        write_frame(&mut buf, b"{}").unwrap();
        buf.pop();
        assert!(read_frame(&mut &buf[..], 64).is_err());
        assert!(read_frame(&mut &buf[..2], 64).is_err());
    }
}
