//! Standard MIDI File binary writer (serializer) and [`WriteOptions`].

use std::fs::File;
use std::io::{self, BufWriter, Write};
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
    /// Rewrite [`MidiMessage::NoteOff`] events with `velocity == 0` as
    /// [`MidiMessage::NoteOn`] with `velocity == 0` on the wire.
    ///
    /// Defaults to `false` so [`MidiFile`] round-tripping remains strictly lossless. When combined
    /// with [`running_status`](Self::running_status), this allows alternating note-on and
    /// zero-velocity note-off events on the same channel to share a single `0x9n` running status
    /// byte. `NoteOff` events with non-zero release velocity are always written as `0x8n`.
    pub note_off_as_note_on_zero: bool,
}

impl Default for WriteOptions {
    fn default() -> Self {
        Self {
            running_status: false,
            auto_end_of_track: true,
            note_off_as_note_on_zero: false,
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

    /// Sets whether zero-velocity [`MidiMessage::NoteOff`] events are serialized as
    /// zero-velocity [`MidiMessage::NoteOn`] events.
    pub fn note_off_as_note_on_zero(mut self, enabled: bool) -> Self {
        self.note_off_as_note_on_zero = enabled;
        self
    }
}

struct PreparedHeader {
    format_raw: u16,
    num_tracks: u16,
    division_raw: u16,
    track_lengths: Vec<u32>,
}

impl PreparedHeader {
    fn total_byte_len_u64(&self) -> u64 {
        let mut total = 14u64; // MThd (4) + len (4) + body (6)
        for &track_len in &self.track_lengths {
            total = total.saturating_add(8 + u64::from(track_len)); // MTrk (4) + len (4) + payload
        }
        total
    }

    fn total_byte_len(&self) -> Option<usize> {
        usize::try_from(self.total_byte_len_u64()).ok()
    }
}

impl MidiFile {
    /// Serializes this MIDI file and writes it to the given filesystem path using default
    /// [`WriteOptions`].
    pub fn to_file<P: AsRef<Path>>(&self, path: P) -> Result<()> {
        self.to_file_with_options(path, WriteOptions::default())
    }

    /// Serializes this MIDI file and writes it to the given filesystem path using custom
    /// [`WriteOptions`].
    ///
    /// Validates the MIDI file before creating or truncating the destination file.
    pub fn to_file_with_options<P: AsRef<Path>>(
        &self,
        path: P,
        options: WriteOptions,
    ) -> Result<()> {
        let prepared = self.prepare_write(options)?;
        let file = File::create(path)?;
        let mut writer = BufWriter::new(file);
        self.write_prepared(&mut writer, &prepared, options)?;
        writer.flush()?;
        Ok(())
    }

    /// Computes the exact serialized byte length of this MIDI file for the given
    /// [`WriteOptions`] without allocating or writing output.
    pub fn serialized_len(&self, options: WriteOptions) -> Result<u64> {
        Ok(self.prepare_write(options)?.total_byte_len_u64())
    }

    /// Serializes this MIDI file into a `Vec<u8>` using default [`WriteOptions`].
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        self.to_bytes_with_options(WriteOptions::default())
    }

    /// Serializes this MIDI file into a `Vec<u8>` using custom [`WriteOptions`].
    pub fn to_bytes_with_options(&self, options: WriteOptions) -> Result<Vec<u8>> {
        let prepared = self.prepare_write(options)?;
        let mut buf = match prepared.total_byte_len() {
            Some(total) => Vec::with_capacity(total),
            None => Vec::new(),
        };
        self.write_prepared(&mut buf, &prepared, options)?;
        Ok(buf)
    }

    /// Writes this MIDI file to any [`Write`] stream using default [`WriteOptions`].
    pub fn write<W: Write>(&self, writer: W) -> Result<()> {
        self.write_with_options(writer, WriteOptions::default())
    }

    /// Writes this MIDI file to any [`Write`] stream using custom [`WriteOptions`].
    ///
    /// Performs a zero-allocation validation and length-measurement pass before streaming
    /// directly to `writer`, avoiding intermediate per-track byte buffers.
    pub fn write_with_options<W: Write>(&self, mut writer: W, options: WriteOptions) -> Result<()> {
        let prepared = self.prepare_write(options)?;
        self.write_prepared(&mut writer, &prepared, options)
    }

    fn prepare_write(&self, options: WriteOptions) -> Result<PreparedHeader> {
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

        let mut track_lengths = Vec::with_capacity(self.tracks.len());
        for track in &self.tracks {
            track_lengths.push(measure_track(track, options)?);
        }

        Ok(PreparedHeader {
            format_raw: self.header.format.to_u16(),
            num_tracks,
            division_raw,
            track_lengths,
        })
    }

    fn write_prepared<W: Write>(
        &self,
        writer: &mut W,
        prepared: &PreparedHeader,
        options: WriteOptions,
    ) -> Result<()> {
        // Write MThd chunk in a single call.
        let mut header_bytes = [0u8; 14];
        header_bytes[0..4].copy_from_slice(b"MThd");
        header_bytes[4..8].copy_from_slice(&6u32.to_be_bytes());
        header_bytes[8..10].copy_from_slice(&prepared.format_raw.to_be_bytes());
        header_bytes[10..12].copy_from_slice(&prepared.num_tracks.to_be_bytes());
        header_bytes[12..14].copy_from_slice(&prepared.division_raw.to_be_bytes());
        writer.write_all(&header_bytes)?;

        // Stream each MTrk chunk directly to `writer`.
        for (track, &track_len) in self.tracks.iter().zip(&prepared.track_lengths) {
            let mut chunk_header = [0u8; 8];
            chunk_header[0..4].copy_from_slice(b"MTrk");
            chunk_header[4..8].copy_from_slice(&track_len.to_be_bytes());
            writer.write_all(&chunk_header)?;
            encode_track(writer, track, options)?;
        }

        Ok(())
    }
}

/// Zero-allocation [`Write`] sink that counts exact serialized byte length in `O(1)` per slice.
struct ByteCounter {
    count: u64,
}

impl Write for ByteCounter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.count = self.count.saturating_add(buf.len() as u64);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn measure_track(track: &MidiTrack, options: WriteOptions) -> Result<u32> {
    let mut counter = ByteCounter { count: 0 };
    encode_track(&mut counter, track, options)?;
    u32::try_from(counter.count).map_err(|_| MidiError::ValueOutOfRange {
        field: "MTrk length",
        value: i64::try_from(counter.count).unwrap_or(i64::MAX),
        min: 0,
        max: i64::from(u32::MAX),
    })
}

fn encode_track<W: Write>(writer: &mut W, track: &MidiTrack, options: WriteOptions) -> Result<()> {
    let mut running_status: Option<u8> = None;

    for event in &track.events {
        write_vlq(writer, event.delta_time)?;
        encode_message(writer, &event.message, options, &mut running_status)?;
    }

    if options.auto_end_of_track && !track.has_end_of_track() {
        writer.write_all(&[0x00, 0xFF, 0x2F, 0x00])?;
    }

    Ok(())
}

fn encode_message<W: Write>(
    writer: &mut W,
    message: &MidiMessage,
    options: WriteOptions,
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
            let status = if options.note_off_as_note_on_zero && *velocity == 0 {
                0x90 | *channel
            } else {
                0x80 | *channel
            };
            write_channel_2(
                writer,
                status,
                *note,
                *velocity,
                options.running_status,
                running_status,
            )?;
        }
        MidiMessage::NoteOn {
            channel,
            note,
            velocity,
        } => {
            validate_channel(*channel)?;
            validate_7bit("note", *note)?;
            validate_7bit("velocity", *velocity)?;
            write_channel_2(
                writer,
                0x90 | *channel,
                *note,
                *velocity,
                options.running_status,
                running_status,
            )?;
        }
        MidiMessage::PolyphonicKeyPressure {
            channel,
            note,
            pressure,
        } => {
            validate_channel(*channel)?;
            validate_7bit("note", *note)?;
            validate_7bit("pressure", *pressure)?;
            write_channel_2(
                writer,
                0xA0 | *channel,
                *note,
                *pressure,
                options.running_status,
                running_status,
            )?;
        }
        MidiMessage::ControlChange {
            channel,
            controller,
            value,
        } => {
            validate_channel(*channel)?;
            validate_7bit("controller", *controller)?;
            validate_7bit("value", *value)?;
            write_channel_2(
                writer,
                0xB0 | *channel,
                *controller,
                *value,
                options.running_status,
                running_status,
            )?;
        }
        MidiMessage::ProgramChange { channel, program } => {
            validate_channel(*channel)?;
            validate_7bit("program", *program)?;
            write_channel_1(
                writer,
                0xC0 | *channel,
                *program,
                options.running_status,
                running_status,
            )?;
        }
        MidiMessage::ChannelPressure { channel, pressure } => {
            validate_channel(*channel)?;
            validate_7bit("pressure", *pressure)?;
            write_channel_1(
                writer,
                0xD0 | *channel,
                *pressure,
                options.running_status,
                running_status,
            )?;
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
            write_channel_2(
                writer,
                0xE0 | *channel,
                lsb,
                msb,
                options.running_status,
                running_status,
            )?;
        }
        MidiMessage::SysEx(data) => {
            *running_status = None;
            writer.write_all(&[0xF0])?;
            write_len_prefixed(writer, "SysEx length", data)?;
        }
        MidiMessage::Escape(data) => {
            *running_status = None;
            writer.write_all(&[0xF7])?;
            write_len_prefixed(writer, "Escape length", data)?;
        }
        MidiMessage::Meta(meta) => {
            *running_status = None;
            encode_meta_event(writer, meta)?;
        }
    }

    Ok(())
}

fn write_channel_1<W: Write>(
    writer: &mut W,
    status: u8,
    data1: u8,
    use_running_status: bool,
    running_status: &mut Option<u8>,
) -> Result<()> {
    if !use_running_status || *running_status != Some(status) {
        *running_status = Some(status);
        writer.write_all(&[status, data1])?;
    } else {
        writer.write_all(&[data1])?;
    }
    Ok(())
}

fn write_channel_2<W: Write>(
    writer: &mut W,
    status: u8,
    data1: u8,
    data2: u8,
    use_running_status: bool,
    running_status: &mut Option<u8>,
) -> Result<()> {
    if !use_running_status || *running_status != Some(status) {
        *running_status = Some(status);
        writer.write_all(&[status, data1, data2])?;
    } else {
        writer.write_all(&[data1, data2])?;
    }
    Ok(())
}

fn encode_meta_event<W: Write>(writer: &mut W, meta: &MetaEvent) -> Result<()> {
    match meta {
        MetaEvent::SequenceNumber(None) => {
            writer.write_all(&[0xFF, 0x00, 0x00])?;
        }
        MetaEvent::SequenceNumber(Some(num)) => {
            let [hi, lo] = num.to_be_bytes();
            writer.write_all(&[0xFF, 0x00, 0x02, hi, lo])?;
        }
        MetaEvent::Text(s) => write_meta_bytes(writer, 0x01, s.as_bytes())?,
        MetaEvent::Copyright(s) => write_meta_bytes(writer, 0x02, s.as_bytes())?,
        MetaEvent::TrackName(s) => write_meta_bytes(writer, 0x03, s.as_bytes())?,
        MetaEvent::InstrumentName(s) => write_meta_bytes(writer, 0x04, s.as_bytes())?,
        MetaEvent::Lyrics(s) => write_meta_bytes(writer, 0x05, s.as_bytes())?,
        MetaEvent::Marker(s) => write_meta_bytes(writer, 0x06, s.as_bytes())?,
        MetaEvent::CuePoint(s) => write_meta_bytes(writer, 0x07, s.as_bytes())?,
        MetaEvent::ProgramName(s) => write_meta_bytes(writer, 0x08, s.as_bytes())?,
        MetaEvent::DeviceName(s) => write_meta_bytes(writer, 0x09, s.as_bytes())?,
        MetaEvent::ChannelPrefix(ch) => {
            validate_channel(*ch)?;
            writer.write_all(&[0xFF, 0x20, 0x01, *ch])?;
        }
        MetaEvent::MidiPort(port) => {
            validate_7bit("midi_port", *port)?;
            writer.write_all(&[0xFF, 0x21, 0x01, *port])?;
        }
        MetaEvent::EndOfTrack => {
            writer.write_all(&[0xFF, 0x2F, 0x00])?;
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
            writer.write_all(&[
                0xFF,
                0x51,
                0x03,
                ((tempo >> 16) & 0xFF) as u8,
                ((tempo >> 8) & 0xFF) as u8,
                (tempo & 0xFF) as u8,
            ])?;
        }
        MetaEvent::SmpteOffset(offset) => {
            writer.write_all(&[
                0xFF,
                0x54,
                0x05,
                offset.hours,
                offset.minutes,
                offset.seconds,
                offset.frames,
                offset.fractional_frames,
            ])?;
        }
        MetaEvent::TimeSignature(ts) => {
            writer.write_all(&[
                0xFF,
                0x58,
                0x04,
                ts.numerator,
                ts.denominator_power,
                ts.clocks_per_metronome,
                ts.thirty_seconds_per_quarter,
            ])?;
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
            writer.write_all(&[
                0xFF,
                0x59,
                0x02,
                ks.sharps_flats as u8,
                u8::from(ks.is_minor),
            ])?;
        }
        MetaEvent::SequencerSpecific(data) => write_meta_bytes(writer, 0x7F, data)?,
        MetaEvent::Unknown { meta_type, data } => write_meta_bytes(writer, *meta_type, data)?,
    }

    Ok(())
}

fn write_meta_bytes<W: Write>(writer: &mut W, meta_type: u8, data: &[u8]) -> Result<()> {
    writer.write_all(&[0xFF, meta_type])?;
    write_len_prefixed(writer, "meta event length", data)
}

fn write_len_prefixed<W: Write>(writer: &mut W, field: &'static str, data: &[u8]) -> Result<()> {
    if data.len() > MAX_VLQ as usize {
        return Err(MidiError::ValueOutOfRange {
            field,
            value: i64::try_from(data.len()).unwrap_or(i64::MAX),
            min: 0,
            max: i64::from(MAX_VLQ),
        });
    }
    write_vlq(writer, data.len() as u32)?;
    writer.write_all(data)?;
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
