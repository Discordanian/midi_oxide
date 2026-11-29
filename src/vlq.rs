//! Standard MIDI File variable-length quantity (VLQ) encoding and decoding.

use std::io::{Read, Write};

use crate::error::{MidiError, Result};

/// Maximum value representable by a Standard MIDI File variable-length quantity (28 bits).
pub const MAX_VLQ: u32 = 0x0FFF_FFFF;

/// Reads a Standard MIDI File variable-length quantity (1 to 4 bytes).
pub fn read_vlq<R: Read>(reader: &mut R) -> Result<u32> {
    let mut value: u32 = 0;
    let mut buf = [0u8; 1];

    for i in 0..4 {
        match reader.read_exact(&mut buf) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                return Err(MidiError::UnexpectedEof("variable-length quantity"));
            }
            Err(e) => return Err(MidiError::Io(e)),
        }

        let byte = buf[0];
        value = (value << 7) | u32::from(byte & 0x7F);

        if byte & 0x80 == 0 {
            return Ok(value);
        }

        if i == 3 {
            return Err(MidiError::InvalidVlq);
        }
    }

    Err(MidiError::InvalidVlq)
}

/// Writes a Standard MIDI File variable-length quantity (1 to 4 bytes).
pub fn write_vlq<W: Write>(writer: &mut W, value: u32) -> Result<usize> {
    if value > MAX_VLQ {
        return Err(MidiError::ValueOutOfRange {
            field: "variable-length quantity",
            value: i64::from(value),
            min: 0,
            max: i64::from(MAX_VLQ),
        });
    }

    let mut bytes = [0u8; 4];
    let mut count = 0;

    let mut v = value;
    bytes[0] = (v & 0x7F) as u8;
    count += 1;
    v >>= 7;

    while v > 0 {
        bytes[count] = ((v & 0x7F) as u8) | 0x80;
        count += 1;
        v >>= 7;
    }

    // Emit most-significant 7-bit group first.
    let mut out = [0u8; 4];
    for i in 0..count {
        out[i] = bytes[count - 1 - i];
    }

    writer.write_all(&out[..count])?;
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn vlq_spec_vectors() {
        // Official SMF 1.0 specification test vectors.
        let cases: &[(u32, &[u8])] = &[
            (0x0000_0000, &[0x00]),
            (0x0000_0040, &[0x40]),
            (0x0000_007F, &[0x7F]),
            (0x0000_0080, &[0x81, 0x00]),
            (0x0000_2000, &[0xC0, 0x00]),
            (0x0000_3FFF, &[0xFF, 0x7F]),
            (0x0000_4000, &[0x81, 0x80, 0x00]),
            (0x0010_0000, &[0xC0, 0x80, 0x00]),
            (0x001F_FFFF, &[0xFF, 0xFF, 0x7F]),
            (0x0020_0000, &[0x81, 0x80, 0x80, 0x00]),
            (0x0800_0000, &[0xC0, 0x80, 0x80, 0x00]),
            (0x0FFF_FFFF, &[0xFF, 0xFF, 0xFF, 0x7F]),
        ];

        for &(val, expected) in cases {
            let mut buf = Vec::new();
            let written = write_vlq(&mut buf, val).unwrap();
            assert_eq!(written, expected.len());
            assert_eq!(buf.as_slice(), expected, "encoding {val:#x}");

            let mut cursor = Cursor::new(expected);
            let decoded = read_vlq(&mut cursor).unwrap();
            assert_eq!(decoded, val, "decoding {expected:02x?}");
        }
    }

    #[test]
    fn vlq_rejects_overflow() {
        let too_long = [0x81, 0x80, 0x80, 0x80, 0x00];
        let mut cursor = Cursor::new(&too_long);
        assert!(matches!(read_vlq(&mut cursor), Err(MidiError::InvalidVlq)));

        let mut buf = Vec::new();
        assert!(matches!(
            write_vlq(&mut buf, MAX_VLQ + 1),
            Err(MidiError::ValueOutOfRange { .. })
        ));
    }
}
