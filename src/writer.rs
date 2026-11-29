//! Standard MIDI File binary writer (serializer) and [`WriteOptions`].

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use crate::error::{MidiError, Result};
use crate::types::{Format, MetaEvent, MidiFile, MidiMessage, MidiTrack};
use crate::vlq::{write_vlq, MAX_VLQ};

/// Options controlling how a [`MidiFile`] is serialized to Standard MIDI File bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WriteOptions {
    /// Emit running status bytes when consecutive channel voice messages share a status byte.
    /// Defaults to `false`.
    pub running_status: bool,
    /// Automatically append a delta-0 [`MetaEvent::EndOfTrack`] if a track does not end with one.
    /// Defaults to `true` so serialized files always conform to SMF 1.0.
    pub auto_end_of_track: bool,
}

impl Default for WriteOptions {
    fn default() -> Self {
        Self {
            running_status: false,
            auto_end_of_track: true,
        }
    }
}

impl WriteOptions {
    /// Creates a new [`WriteOptions`] with default settings.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets whether running status compression is enabled.
    pub fn running_status(mut self, enabled: bool) -> Self {
        self.running_status = enabled;
        self
    }

    /// Sets whether missing `EndOfTrack` meta events are appended automatically.
    pub fn auto_end_of_track(mut self, enabled: bool) -> Self {
        self.auto_end_of_track = enabled;
        self
    }
}

impl MidiFile {
    /// Serializes this MIDI file and writes it to the given filesystem path.
    pub fn to_file<P: AsRef<Path>>(&self, path: P) -> Result<()> {
        let file = File::create(path)?;
        let mut writer = BufWriter::new(file);
        self.write(&mut writer)?;
        writer.flush()?;
        Ok(())
    }

    /// Serializes this MIDI file into a `Vec<u8>` using default [`WriteOptions`].
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        self.to_bytes_with_options(WriteOptions::default())
    }

    /// Serializes this MIDI file into a `Vec<u8>` using custom [`WriteOptions`].
    pub fn to_bytes_with_options(&self, options: WriteOptions) -> Result<Vec<u8>> {
        let mut buf = Vec::new();
        self.write_with_options(&mut buf, options)?;
        Ok(buf)
    }

    /// Writes this MIDI file to any [`Write`] stream using default [`WriteOptions`].
    pub fn write<W: Write>(&self, writer: W) -> Result<()> {
        self.write_with_options(writer, WriteOptions::default())
    }

    /// Writes this MIDI file to any [`Write`] stream using custom [`WriteOptions`].
    pub fn write_with_options<W: Write>(&self, mut writer: W, options: WriteOptions) -> Result<()> {
        if self.header.format == Format::SingleTrack && self.tracks.len() > 1 {
            return Err(MidiError::InvalidFormat(format!(
                "SMF Format 0 (SingleTrack) supports at most 1 track, got {}",
                self.tracks.len()
            )));
        }

        let num_tracks =
            u16::try_from(self.tracks.len()).map_err(|_| MidiError::ValueOutOfRange {
                field: "num_tracks",
                value: self.tracks.len() as i64,
                min: 0,
                max: i64::from(u16::MAX),
            })?;

        let division_raw = self.header.time_division.to_raw()?;

        // Write MThd chunk.
        writer.write_all(b"MThd")?;
        writer.write_all(&6u32.to_be_bytes())?;
        writer.write_all(&self.header.format.to_u16().to_be_bytes())?;
        writer.write_all(&num_tracks.to_be_bytes())?;
        writer.write_all(&division_raw.to_be_bytes())?;

        // Write each MTrk chunk.
        for track in &self.tracks {
            let track_bytes = encode_track(track, options)?;
            let track_len =
                u32::try_from(track_bytes.len()).map_err(|_| MidiError::ValueOutOfRange {
                    field: "MTrk length",
                    value: track_bytes.len() as i64,
                    min: 0,
                    max: i64::from(u32::MAX),
                })?;

            writer.write_all(b"MTrk")?;
            writer.write_all(&track_len.to_be_bytes())?;
            writer.write_all(&track_bytes)?;
        }

        Ok(())
    }
}

fn encode_track(track: &MidiTrack, options: WriteOptions) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    let mut running_status: Option<u8> = None;

    for event in &track.events {
        write_vlq(&mut buf, event.delta_time)?;
        encode_message(
            &mut buf,
            &event.message,
            options.running_status,
            &mut running_status,
        )?;
    }

    if options.auto_end_of_track && !track.has_end_of_track() {
        write_vlq(&mut buf, 0)?;
        buf.extend_from_slice(&[0xFF, 0x2F, 0x00]);
    }

    Ok(buf)
}

fn encode_message(
    buf: &mut Vec<u8>,
    message: &MidiMessage,
    use_running_status: bool,
    running_status: &mut Option<u8>,
) -> Result<()> {
    match message {
        MidiMessage::NoteOff {
            channel,
            note,
            velocity,
        } => {
            validate_channel(*channel)?;
            validate_7bit("note", *note)?;
            validate_7bit("velocity", *velocity)?;
            write_channel_status(buf, 0x80 | *channel, use_running_status, running_status);
            buf.push(*note);
            buf.push(*velocity);
        }
        MidiMessage::NoteOn {
            channel,
            note,
            velocity,
        } => {
            validate_channel(*channel)?;
            validate_7bit("note", *note)?;
            validate_7bit("velocity", *velocity)?;
            write_channel_status(buf, 0x90 | *channel, use_running_status, running_status);
            buf.push(*note);
            buf.push(*velocity);
        }
        MidiMessage::PolyphonicKeyPressure {
            channel,
            note,
            pressure,
        } => {
            validate_channel(*channel)?;
            validate_7bit("note", *note)?;
            validate_7bit("pressure", *pressure)?;
            write_channel_status(buf, 0xA0 | *channel, use_running_status, running_status);
            buf.push(*note);
            buf.push(*pressure);
        }
        MidiMessage::ControlChange {
            channel,
            controller,
            value,
        } => {
            validate_channel(*channel)?;
            validate_7bit("controller", *controller)?;
            validate_7bit("value", *value)?;
            write_channel_status(buf, 0xB0 | *channel, use_running_status, running_status);
            buf.push(*controller);
            buf.push(*value);
        }
        MidiMessage::ProgramChange { channel, program } => {
            validate_channel(*channel)?;
            validate_7bit("program", *program)?;
            write_channel_status(buf, 0xC0 | *channel, use_running_status, running_status);
            buf.push(*program);
        }
        MidiMessage::ChannelPressure { channel, pressure } => {
            validate_channel(*channel)?;
            validate_7bit("pressure", *pressure)?;
            write_channel_status(buf, 0xD0 | *channel, use_running_status, running_status);
            buf.push(*pressure);
        }
        MidiMessage::PitchBend { channel, value } => {
            validate_channel(*channel)?;
            if !(-8192..=8191).contains(value) {
                return Err(MidiError::ValueOutOfRange {
                    field: "pitch_bend",
                    value: i64::from(*value),
                    min: -8192,
                    max: 8191,
                });
            }
            let raw = (*value + 8192) as u16;
            let lsb = (raw & 0x7F) as u8;
            let msb = ((raw >> 7) & 0x7F) as u8;
            write_channel_status(buf, 0xE0 | *channel, use_running_status, running_status);
            buf.push(lsb);
            buf.push(msb);
        }
        MidiMessage::SysEx(data) => {
            *running_status = None;
            buf.push(0xF0);
            write_len_prefixed(buf, "SysEx length", data)?;
        }
        MidiMessage::Escape(data) => {
            *running_status = None;
            buf.push(0xF7);
            write_len_prefixed(buf, "Escape length", data)?;
        }
        MidiMessage::Meta(meta) => {
            *running_status = None;
            encode_meta_event(buf, meta)?;
        }
    }

    Ok(())
}

fn write_channel_status(
    buf: &mut Vec<u8>,
    status: u8,
    use_running_status: bool,
    running_status: &mut Option<u8>,
) {
    if !use_running_status || *running_status != Some(status) {
        buf.push(status);
        *running_status = Some(status);
    }
}

fn encode_meta_event(buf: &mut Vec<u8>, meta: &MetaEvent) -> Result<()> {
    buf.push(0xFF);

    match meta {
        MetaEvent::SequenceNumber(None) => {
            buf.extend_from_slice(&[0x00, 0x00]);
        }
        MetaEvent::SequenceNumber(Some(num)) => {
            buf.extend_from_slice(&[0x00, 0x02]);
            buf.extend_from_slice(&num.to_be_bytes());
        }
        MetaEvent::Text(s) => write_meta_bytes(buf, 0x01, s.as_bytes())?,
        MetaEvent::Copyright(s) => write_meta_bytes(buf, 0x02, s.as_bytes())?,
        MetaEvent::TrackName(s) => write_meta_bytes(buf, 0x03, s.as_bytes())?,
        MetaEvent::InstrumentName(s) => write_meta_bytes(buf, 0x04, s.as_bytes())?,
        MetaEvent::Lyrics(s) => write_meta_bytes(buf, 0x05, s.as_bytes())?,
        MetaEvent::Marker(s) => write_meta_bytes(buf, 0x06, s.as_bytes())?,
        MetaEvent::CuePoint(s) => write_meta_bytes(buf, 0x07, s.as_bytes())?,
        MetaEvent::ProgramName(s) => write_meta_bytes(buf, 0x08, s.as_bytes())?,
        MetaEvent::DeviceName(s) => write_meta_bytes(buf, 0x09, s.as_bytes())?,
        MetaEvent::ChannelPrefix(ch) => {
            validate_channel(*ch)?;
            buf.extend_from_slice(&[0x20, 0x01, *ch]);
        }
        MetaEvent::MidiPort(port) => {
            validate_7bit("midi_port", *port)?;
            buf.extend_from_slice(&[0x21, 0x01, *port]);
        }
        MetaEvent::EndOfTrack => {
            buf.extend_from_slice(&[0x2F, 0x00]);
        }
        MetaEvent::SetTempo(tempo) => {
            if *tempo > 0x00FF_FFFF {
                return Err(MidiError::ValueOutOfRange {
                    field: "tempo",
                    value: i64::from(*tempo),
                    min: 0,
                    max: 0x00FF_FFFF,
                });
            }
            buf.extend_from_slice(&[
                0x51,
                0x03,
                ((tempo >> 16) & 0xFF) as u8,
                ((tempo >> 8) & 0xFF) as u8,
                (tempo & 0xFF) as u8,
            ]);
        }
        MetaEvent::SmpteOffset(offset) => {
            buf.extend_from_slice(&[
                0x54,
                0x05,
                offset.hours,
                offset.minutes,
                offset.seconds,
                offset.frames,
                offset.fractional_frames,
            ]);
        }
        MetaEvent::TimeSignature(ts) => {
            buf.extend_from_slice(&[
                0x58,
                0x04,
                ts.numerator,
                ts.denominator_power,
                ts.clocks_per_metronome,
                ts.thirty_seconds_per_quarter,
            ]);
        }
        MetaEvent::KeySignature(ks) => {
            if !(-7..=7).contains(&ks.sharps_flats) {
                return Err(MidiError::ValueOutOfRange {
                    field: "key_signature.sharps_flats",
                    value: i64::from(ks.sharps_flats),
                    min: -7,
                    max: 7,
                });
            }
            buf.extend_from_slice(&[0x59, 0x02, ks.sharps_flats as u8, u8::from(ks.is_minor)]);
        }
        MetaEvent::SequencerSpecific(data) => write_meta_bytes(buf, 0x7F, data)?,
        MetaEvent::Unknown { meta_type, data } => write_meta_bytes(buf, *meta_type, data)?,
    }

    Ok(())
}

fn write_meta_bytes(buf: &mut Vec<u8>, meta_type: u8, data: &[u8]) -> Result<()> {
    buf.push(meta_type);
    write_len_prefixed(buf, "meta event length", data)
}

fn write_len_prefixed(buf: &mut Vec<u8>, field: &'static str, data: &[u8]) -> Result<()> {
    let len = u32::try_from(data.len()).map_err(|_| MidiError::ValueOutOfRange {
        field,
        value: data.len() as i64,
        min: 0,
        max: i64::from(MAX_VLQ),
    })?;
    write_vlq(buf, len)?;
    buf.extend_from_slice(data);
    Ok(())
}

fn validate_channel(channel: u8) -> Result<()> {
    if channel > 15 {
        return Err(MidiError::ValueOutOfRange {
            field: "channel",
            value: i64::from(channel),
            min: 0,
            max: 15,
        });
    }
    Ok(())
}

fn validate_7bit(field: &'static str, value: u8) -> Result<()> {
    if value > 127 {
        return Err(MidiError::ValueOutOfRange {
            field,
            value: i64::from(value),
            min: 0,
            max: 127,
        });
    }
    Ok(())
}
