//! Standard MIDI File binary reader (parser).

use std::fs::File;
use std::io::{self, BufReader, Cursor, Read};
use std::path::Path;

use crate::error::{MidiError, Result};
use crate::types::{
    Format, KeySignature, MetaEvent, MidiEvent, MidiFile, MidiHeader, MidiMessage, MidiTrack,
    SmpteOffset, TimeDivision, TimeSignature,
};
use crate::vlq::read_vlq;

impl MidiFile {
    /// Opens and parses a Standard MIDI File from the given filesystem path.
    pub fn from_file<P: AsRef<Path>>(path: P) -> Result<Self> {
        let file = File::open(path)?;
        Self::read(BufReader::new(file))
    }

    /// Parses a Standard MIDI File from an in-memory byte slice.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        Self::read(Cursor::new(bytes))
    }

    /// Reads and parses a Standard MIDI File from any [`Read`] stream.
    pub fn read<R: Read>(mut reader: R) -> Result<Self> {
        let (chunk_id, header_length) = read_chunk_header(&mut reader, "MThd header")?;
        if &chunk_id != b"MThd" {
            return Err(MidiError::InvalidFormat(format!(
                "expected 'MThd' header chunk, found {:?}",
                String::from_utf8_lossy(&chunk_id)
            )));
        }

        if header_length < 6 {
            return Err(MidiError::InvalidFormat(format!(
                "MThd header length must be at least 6 bytes, got {header_length}"
            )));
        }

        let format_raw = read_be_u16(&mut reader, "MThd format")?;
        let num_tracks = read_be_u16(&mut reader, "MThd track count")?;
        let division_raw = read_be_u16(&mut reader, "MThd time division")?;

        // Per SMF 1.0, ignore any extra header bytes beyond the standard 6.
        if header_length > 6 {
            skip_exact(&mut reader, u64::from(header_length - 6), "MThd extension")?;
        }

        let header = MidiHeader {
            format: Format::from_u16(format_raw)?,
            time_division: TimeDivision::from_raw(division_raw)?,
        };

        let mut tracks = Vec::with_capacity(usize::from(num_tracks));
        while tracks.len() < usize::from(num_tracks) {
            let (id, length) = read_chunk_header(&mut reader, "chunk header")?;
            if &id == b"MTrk" {
                let mut track_reader = (&mut reader).take(u64::from(length));
                let track = parse_track(&mut track_reader)?;
                let remaining = track_reader.limit();
                if remaining > 0 {
                    skip_exact(&mut track_reader, remaining, "MTrk trailing bytes")?;
                }
                tracks.push(track);
            } else {
                // Per SMF 1.0, skip unrecognized chunks gracefully.
                skip_exact(&mut reader, u64::from(length), "unknown chunk payload")?;
            }
        }

        Ok(MidiFile { header, tracks })
    }
}

fn read_chunk_header<R: Read>(reader: &mut R, context: &'static str) -> Result<([u8; 4], u32)> {
    let mut id = [0u8; 4];
    read_exact_ctx(reader, &mut id, context)?;
    let length = read_be_u32(reader, context)?;
    Ok((id, length))
}

fn parse_track<R: Read>(reader: &mut io::Take<R>) -> Result<MidiTrack> {
    let mut events = Vec::new();
    let mut running_status: Option<u8> = None;

    while reader.limit() > 0 {
        let delta_time = read_vlq(reader)?;
        let byte = read_u8(reader, "event status byte")?;

        let (status, first_data) = if byte < 0x80 {
            let Some(rs) = running_status else {
                return Err(MidiError::InvalidFormat(format!(
                    "unexpected data byte 0x{byte:02X} with no active running status"
                )));
            };
            (rs, Some(byte))
        } else {
            if byte < 0xF0 {
                running_status = Some(byte);
            } else {
                // SMF 1.0: SysEx (0xF0, 0xF7) and Meta (0xFF) events cancel running status.
                running_status = None;
            }
            (byte, None)
        };

        let message = parse_message(reader, status, first_data)?;
        let is_eot = matches!(message, MidiMessage::Meta(MetaEvent::EndOfTrack));
        events.push(MidiEvent::new(delta_time, message));

        if is_eot {
            break;
        }
    }

    Ok(MidiTrack { events })
}

fn read_data_byte<R: Read>(reader: &mut R) -> Result<u8> {
    let b = read_u8(reader, "channel message data byte")?;
    if b > 0x7F {
        return Err(MidiError::InvalidFormat(format!(
            "channel message data byte 0x{b:02X} has high bit set"
        )));
    }
    Ok(b)
}

fn read_first_data<R: Read>(first_data: Option<u8>, reader: &mut R) -> Result<u8> {
    match first_data {
        Some(b) => Ok(b),
        None => read_data_byte(reader),
    }
}

fn parse_message<R: Read>(
    reader: &mut R,
    status: u8,
    first_data: Option<u8>,
) -> Result<MidiMessage> {
    match status {
        0x80..=0x8F => {
            let channel = status & 0x0F;
            let note = read_first_data(first_data, reader)?;
            let velocity = read_data_byte(reader)?;
            Ok(MidiMessage::NoteOff {
                channel,
                note,
                velocity,
            })
        }
        0x90..=0x9F => {
            let channel = status & 0x0F;
            let note = read_first_data(first_data, reader)?;
            let velocity = read_data_byte(reader)?;
            Ok(MidiMessage::NoteOn {
                channel,
                note,
                velocity,
            })
        }
        0xA0..=0xAF => {
            let channel = status & 0x0F;
            let note = read_first_data(first_data, reader)?;
            let pressure = read_data_byte(reader)?;
            Ok(MidiMessage::PolyphonicKeyPressure {
                channel,
                note,
                pressure,
            })
        }
        0xB0..=0xBF => {
            let channel = status & 0x0F;
            let controller = read_first_data(first_data, reader)?;
            let value = read_data_byte(reader)?;
            Ok(MidiMessage::ControlChange {
                channel,
                controller,
                value,
            })
        }
        0xC0..=0xCF => {
            let channel = status & 0x0F;
            let program = read_first_data(first_data, reader)?;
            Ok(MidiMessage::ProgramChange { channel, program })
        }
        0xD0..=0xDF => {
            let channel = status & 0x0F;
            let pressure = read_first_data(first_data, reader)?;
            Ok(MidiMessage::ChannelPressure { channel, pressure })
        }
        0xE0..=0xEF => {
            let channel = status & 0x0F;
            let lsb = read_first_data(first_data, reader)?;
            let msb = read_data_byte(reader)?;
            let raw = (u16::from(msb) << 7) | u16::from(lsb);
            let value = raw as i16 - 8192;
            Ok(MidiMessage::PitchBend { channel, value })
        }
        0xF0 => {
            let length = read_vlq(reader)? as usize;
            let data = read_vec_exact(reader, length, "SysEx event payload")?;
            Ok(MidiMessage::SysEx(data))
        }
        0xF7 => {
            let length = read_vlq(reader)? as usize;
            let data = read_vec_exact(reader, length, "escaped SysEx payload")?;
            Ok(MidiMessage::Escape(data))
        }
        0xFF => {
            let meta_type = read_u8(reader, "meta event type")?;
            let length = read_vlq(reader)? as usize;
            let data = read_vec_exact(reader, length, "meta event payload")?;
            parse_meta_event(meta_type, data).map(MidiMessage::Meta)
        }
        _ => Err(MidiError::InvalidFormat(format!(
            "unsupported status byte 0x{status:02X} in SMF track"
        ))),
    }
}

fn parse_meta_event(meta_type: u8, data: Vec<u8>) -> Result<MetaEvent> {
    match meta_type {
        0x00 => match data.len() {
            0 => Ok(MetaEvent::SequenceNumber(None)),
            2 => Ok(MetaEvent::SequenceNumber(Some(u16::from_be_bytes([
                data[0], data[1],
            ])))),
            len => Err(MidiError::InvalidFormat(format!(
                "SequenceNumber meta event must be 0 or 2 bytes, got {len}"
            ))),
        },
        0x01 => Ok(MetaEvent::Text(decode_text(data))),
        0x02 => Ok(MetaEvent::Copyright(decode_text(data))),
        0x03 => Ok(MetaEvent::TrackName(decode_text(data))),
        0x04 => Ok(MetaEvent::InstrumentName(decode_text(data))),
        0x05 => Ok(MetaEvent::Lyrics(decode_text(data))),
        0x06 => Ok(MetaEvent::Marker(decode_text(data))),
        0x07 => Ok(MetaEvent::CuePoint(decode_text(data))),
        0x08 => Ok(MetaEvent::ProgramName(decode_text(data))),
        0x09 => Ok(MetaEvent::DeviceName(decode_text(data))),
        0x20 => {
            require_len("ChannelPrefix", &data, 1)?;
            Ok(MetaEvent::ChannelPrefix(data[0]))
        }
        0x21 => {
            require_len("MidiPort", &data, 1)?;
            Ok(MetaEvent::MidiPort(data[0]))
        }
        0x2F => {
            require_len("EndOfTrack", &data, 0)?;
            Ok(MetaEvent::EndOfTrack)
        }
        0x51 => {
            require_len("SetTempo", &data, 3)?;
            let tempo = (u32::from(data[0]) << 16) | (u32::from(data[1]) << 8) | u32::from(data[2]);
            Ok(MetaEvent::SetTempo(tempo))
        }
        0x54 => {
            require_len("SmpteOffset", &data, 5)?;
            Ok(MetaEvent::SmpteOffset(SmpteOffset {
                hours: data[0],
                minutes: data[1],
                seconds: data[2],
                frames: data[3],
                fractional_frames: data[4],
            }))
        }
        0x58 => {
            require_len("TimeSignature", &data, 4)?;
            Ok(MetaEvent::TimeSignature(TimeSignature {
                numerator: data[0],
                denominator_power: data[1],
                clocks_per_metronome: data[2],
                thirty_seconds_per_quarter: data[3],
            }))
        }
        0x59 => {
            require_len("KeySignature", &data, 2)?;
            let is_minor = match data[1] {
                0 => false,
                1 => true,
                other => {
                    return Err(MidiError::InvalidFormat(format!(
                        "KeySignature scale byte must be 0 (major) or 1 (minor), got {other}"
                    )))
                }
            };
            Ok(MetaEvent::KeySignature(KeySignature {
                sharps_flats: data[0] as i8,
                is_minor,
            }))
        }
        0x7F => Ok(MetaEvent::SequencerSpecific(data)),
        _ => Ok(MetaEvent::Unknown { meta_type, data }),
    }
}

fn require_len(name: &str, data: &[u8], expected: usize) -> Result<()> {
    if data.len() != expected {
        return Err(MidiError::InvalidFormat(format!(
            "{name} meta event expected {expected} bytes, got {}",
            data.len()
        )));
    }
    Ok(())
}

fn decode_text(data: Vec<u8>) -> String {
    match String::from_utf8(data) {
        Ok(s) => s,
        Err(err) => String::from_utf8_lossy(err.as_bytes()).into_owned(),
    }
}

fn read_exact_ctx<R: Read>(reader: &mut R, buf: &mut [u8], context: &'static str) -> Result<()> {
    match reader.read_exact(buf) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => {
            Err(MidiError::UnexpectedEof(context))
        }
        Err(e) => Err(MidiError::Io(e)),
    }
}

fn read_u8<R: Read>(reader: &mut R, context: &'static str) -> Result<u8> {
    let mut buf = [0u8; 1];
    read_exact_ctx(reader, &mut buf, context)?;
    Ok(buf[0])
}

fn read_be_u16<R: Read>(reader: &mut R, context: &'static str) -> Result<u16> {
    let mut buf = [0u8; 2];
    read_exact_ctx(reader, &mut buf, context)?;
    Ok(u16::from_be_bytes(buf))
}

fn read_be_u32<R: Read>(reader: &mut R, context: &'static str) -> Result<u32> {
    let mut buf = [0u8; 4];
    read_exact_ctx(reader, &mut buf, context)?;
    Ok(u32::from_be_bytes(buf))
}

fn read_vec_exact<R: Read>(reader: &mut R, len: usize, context: &'static str) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    let read = reader.take(len as u64).read_to_end(&mut buf)?;
    if read != len {
        return Err(MidiError::UnexpectedEof(context));
    }
    Ok(buf)
}

fn skip_exact<R: Read>(reader: &mut R, len: u64, context: &'static str) -> Result<()> {
    let skipped = io::copy(&mut reader.take(len), &mut io::sink())?;
    if skipped != len {
        return Err(MidiError::UnexpectedEof(context));
    }
    Ok(())
}
