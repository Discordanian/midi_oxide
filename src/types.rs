//! Core Standard MIDI File data structures (`MidiFile`, `MidiTrack`, `MidiEvent`, `MidiMessage`, `MetaEvent`).

use crate::error::{MidiError, Result};

/// A complete Standard MIDI File (SMF), consisting of a header and one or more tracks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiFile {
    /// Header chunk metadata (`MThd`).
    pub header: MidiHeader,
    /// Track chunks (`MTrk`) contained in this file.
    pub tracks: Vec<MidiTrack>,
}

impl MidiFile {
    /// Creates a new empty MIDI file with the given format and time division.
    pub fn new(format: Format, time_division: TimeDivision) -> Self {
        Self {
            header: MidiHeader {
                format,
                time_division,
            },
            tracks: Vec::new(),
        }
    }

    /// Returns the number of tracks currently in this MIDI file.
    pub fn num_tracks(&self) -> usize {
        self.tracks.len()
    }

    /// Appends a track to the MIDI file and returns a mutable reference to it.
    pub fn add_track(&mut self, track: MidiTrack) -> &mut MidiTrack {
        self.tracks.push(track);
        self.tracks.last_mut().expect("track was just pushed")
    }

    /// Returns the first track whose [`MidiTrack::name`] matches `name`, if any.
    pub fn track_by_name(&self, name: &str) -> Option<&MidiTrack> {
        self.tracks.iter().find(|track| track.name() == Some(name))
    }
}

/// Header chunk (`MThd`) metadata for a Standard MIDI File.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiHeader {
    /// SMF file organization format (0, 1, or 2).
    pub format: Format,
    /// Timing resolution for delta times in tracks.
    pub time_division: TimeDivision,
}

/// Standard MIDI File format type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// Format 0: a single track containing all channel and meta events.
    SingleTrack,
    /// Format 1: one or more simultaneous tracks played together.
    MultiTrack,
    /// Format 2: one or more sequentially independent single-track patterns.
    SequentialTracks,
}

impl Format {
    /// Converts the raw SMF 16-bit format code into a [`Format`].
    pub fn from_u16(value: u16) -> Result<Self> {
        match value {
            0 => Ok(Format::SingleTrack),
            1 => Ok(Format::MultiTrack),
            2 => Ok(Format::SequentialTracks),
            other => Err(MidiError::InvalidFormat(format!(
                "unsupported MIDI format: {other}"
            ))),
        }
    }

    /// Converts this [`Format`] into its raw SMF 16-bit code.
    pub fn to_u16(self) -> u16 {
        match self {
            Format::SingleTrack => 0,
            Format::MultiTrack => 1,
            Format::SequentialTracks => 2,
        }
    }
}

/// Timing division encoded in the `MThd` header chunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeDivision {
    /// Metrical time: ticks per quarter note (PPQN), valid range `1..=32767`.
    TicksPerQuarterNote(u16),
    /// SMPTE timecode: frames per second (typically 24, 25, 29, or 30) and ticks per frame.
    Smpte {
        /// SMPTE frame rate (typically `24`, `25`, `29` for 29.97 drop-frame, or `30`).
        frames_per_second: u8,
        /// Sub-frame tick resolution per SMPTE frame.
        ticks_per_frame: u8,
    },
}

impl TimeDivision {
    /// Decodes the raw 16-bit SMF header division field.
    pub fn from_raw(raw: u16) -> Result<Self> {
        if raw & 0x8000 == 0 {
            if raw == 0 {
                return Err(MidiError::InvalidFormat(
                    "ticks per quarter note cannot be 0".to_string(),
                ));
            }
            Ok(TimeDivision::TicksPerQuarterNote(raw))
        } else {
            let neg_fps = (raw >> 8) as i8;
            if neg_fps >= 0 || neg_fps == i8::MIN {
                return Err(MidiError::InvalidFormat(format!(
                    "invalid SMPTE frames-per-second byte: 0x{:02X}",
                    raw >> 8
                )));
            }
            let frames_per_second = neg_fps.unsigned_abs();
            let ticks_per_frame = (raw & 0x00FF) as u8;
            Ok(TimeDivision::Smpte {
                frames_per_second,
                ticks_per_frame,
            })
        }
    }

    /// Encodes this [`TimeDivision`] into its raw 16-bit SMF header representation.
    pub fn to_raw(self) -> Result<u16> {
        match self {
            TimeDivision::TicksPerQuarterNote(tpqn) => {
                if tpqn == 0 || tpqn > 0x7FFF {
                    return Err(MidiError::ValueOutOfRange {
                        field: "ticks_per_quarter_note",
                        value: i64::from(tpqn),
                        min: 1,
                        max: 0x7FFF,
                    });
                }
                Ok(tpqn)
            }
            TimeDivision::Smpte {
                frames_per_second,
                ticks_per_frame,
            } => {
                if frames_per_second == 0 || frames_per_second > 127 {
                    return Err(MidiError::ValueOutOfRange {
                        field: "frames_per_second",
                        value: i64::from(frames_per_second),
                        min: 1,
                        max: 127,
                    });
                }
                let neg_fps = (-(frames_per_second as i8)) as u8;
                Ok((u16::from(neg_fps) << 8) | u16::from(ticks_per_frame))
            }
        }
    }
}

/// A single MIDI track (`MTrk`) containing an ordered sequence of timed events.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MidiTrack {
    /// Ordered sequence of delta-timed events in this track.
    pub events: Vec<MidiEvent>,
}

impl MidiTrack {
    /// Creates an empty MIDI track.
    pub fn new() -> Self {
        Self { events: Vec::new() }
    }

    /// Creates an empty MIDI track with pre-allocated capacity for at least `capacity` events.
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            events: Vec::with_capacity(capacity),
        }
    }

    /// Appends a timed event to the end of the track.
    pub fn push(&mut self, delta_time: u32, message: MidiMessage) {
        self.events.push(MidiEvent::new(delta_time, message));
    }

    /// Returns an iterator over all [`MetaEvent`]s in this track in event order.
    pub fn meta_events(&self) -> impl Iterator<Item = &MetaEvent> {
        self.events.iter().filter_map(|event| match &event.message {
            MidiMessage::Meta(meta) => Some(meta),
            _ => None,
        })
    }

    /// Returns the name of this track from its first [`MetaEvent::TrackName`] event, if present.
    pub fn name(&self) -> Option<&str> {
        self.meta_events().find_map(|meta| match meta {
            MetaEvent::TrackName(name) => Some(name.as_str()),
            _ => None,
        })
    }

    /// Returns `true` if the track's final event is [`MetaEvent::EndOfTrack`].
    pub fn has_end_of_track(&self) -> bool {
        matches!(
            self.events.last().map(|e| &e.message),
            Some(MidiMessage::Meta(MetaEvent::EndOfTrack))
        )
    }
}

/// A single event inside a [`MidiTrack`], positioned relative to the preceding event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiEvent {
    /// Elapsed ticks since the previous event in the track (0..=0x0FFF_FFFF).
    pub delta_time: u32,
    /// The MIDI message payload.
    pub message: MidiMessage,
}

impl MidiEvent {
    /// Creates a new [`MidiEvent`].
    pub fn new(delta_time: u32, message: MidiMessage) -> Self {
        Self {
            delta_time,
            message,
        }
    }
}

/// A MIDI channel voice, system exclusive, or meta message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiMessage {
    /// Note Off (`0x8n`): releases a note on `channel` (`0..=15`).
    NoteOff {
        /// MIDI channel (`0..=15`).
        channel: u8,
        /// MIDI note number (`0..=127`).
        note: u8,
        /// Release velocity (`0..=127`).
        velocity: u8,
    },
    /// Note On (`0x9n`): starts a note on `channel` (`0..=15`).
    ///
    /// Note that per the MIDI specification, a `NoteOn` with `velocity == 0` is
    /// semantically equivalent to `NoteOff`. This representation preserves the
    /// original wire event for lossless round-tripping; use [`MidiMessage::is_note_on`]
    /// and [`MidiMessage::is_note_off`] for musical semantics.
    NoteOn {
        /// MIDI channel (`0..=15`).
        channel: u8,
        /// MIDI note number (`0..=127`).
        note: u8,
        /// Attack velocity (`0..=127`; `0` means note-off).
        velocity: u8,
    },
    /// Polyphonic Key Pressure / Aftertouch (`0xAn`).
    PolyphonicKeyPressure {
        /// MIDI channel (`0..=15`).
        channel: u8,
        /// MIDI note number (`0..=127`).
        note: u8,
        /// Pressure amount (`0..=127`).
        pressure: u8,
    },
    /// Control Change (`0xBn`).
    ControlChange {
        /// MIDI channel (`0..=15`).
        channel: u8,
        /// Controller number (`0..=127`; see [`crate::gm::cc`]).
        controller: u8,
        /// Controller value (`0..=127`).
        value: u8,
    },
    /// Program Change (`0xCn`).
    ProgramChange {
        /// MIDI channel (`0..=15`).
        channel: u8,
        /// Program / patch number (`0..=127`; see [`crate::gm::program`]).
        program: u8,
    },
    /// Channel Pressure / Aftertouch (`0xDn`).
    ChannelPressure {
        /// MIDI channel (`0..=15`).
        channel: u8,
        /// Channel-wide pressure amount (`0..=127`).
        pressure: u8,
    },
    /// Pitch Bend Change (`0xEn`), centered at `0` with valid range `-8192..=8191`.
    PitchBend {
        /// MIDI channel (`0..=15`).
        channel: u8,
        /// Signed 14-bit pitch bend value (`-8192..=8191`, center `0`).
        value: i16,
    },
    /// System Exclusive event (`0xF0 <len> <data>`).
    ///
    /// The payload excludes the leading `0xF0` status byte and typically ends with `0xF7`.
    /// Payload length must not exceed [`crate::MAX_VLQ`] (`0x0FFF_FFFF` bytes).
    SysEx(Vec<u8>),
    /// Escaped or continuation System Exclusive event (`0xF7 <len> <data>`).
    ///
    /// Payload length must not exceed [`crate::MAX_VLQ`] (`0x0FFF_FFFF` bytes).
    Escape(Vec<u8>),
    /// Standard MIDI File Meta Event (`0xFF <type> <len> <data>`).
    Meta(MetaEvent),
}

impl MidiMessage {
    /// Returns the MIDI channel (`0..=15`) if this is a channel voice message.
    pub fn channel(&self) -> Option<u8> {
        match *self {
            MidiMessage::NoteOff { channel, .. }
            | MidiMessage::NoteOn { channel, .. }
            | MidiMessage::PolyphonicKeyPressure { channel, .. }
            | MidiMessage::ControlChange { channel, .. }
            | MidiMessage::ProgramChange { channel, .. }
            | MidiMessage::ChannelPressure { channel, .. }
            | MidiMessage::PitchBend { channel, .. } => Some(channel),
            MidiMessage::SysEx(_) | MidiMessage::Escape(_) | MidiMessage::Meta(_) => None,
        }
    }

    /// Returns `true` if this message starts a note (`NoteOn` with non-zero velocity).
    pub fn is_note_on(&self) -> bool {
        matches!(self, MidiMessage::NoteOn { velocity, .. } if *velocity > 0)
    }

    /// Returns `true` if this message stops a note (`NoteOff`, or `NoteOn` with velocity 0).
    pub fn is_note_off(&self) -> bool {
        matches!(
            self,
            MidiMessage::NoteOff { .. } | MidiMessage::NoteOn { velocity: 0, .. }
        )
    }
}

/// Time signature meta event (`0xFF 0x58`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    /// Numerator of the time signature (e.g. `4` in 4/4).
    pub numerator: u8,
    /// Denominator stored as a power of two (e.g. `2` represents `2^2 = 4`, `3` represents `8`).
    pub denominator_power: u8,
    /// MIDI clocks per metronome click (typically `24` for a quarter note).
    pub clocks_per_metronome: u8,
    /// Number of notated 32nd notes per MIDI quarter note (typically `8`).
    pub thirty_seconds_per_quarter: u8,
}

impl TimeSignature {
    /// Constructs a [`TimeSignature`] from a human-readable numerator and power-of-two denominator
    /// (e.g. `TimeSignature::new(3, 4)` for 3/4 time), using standard metronome defaults.
    pub fn new(numerator: u8, denominator: u16) -> Result<Self> {
        if denominator == 0 || !denominator.is_power_of_two() {
            return Err(MidiError::InvalidFormat(format!(
                "time signature denominator must be a power of two, got {denominator}"
            )));
        }
        let denominator_power = denominator.trailing_zeros() as u8;
        Ok(Self {
            numerator,
            denominator_power,
            clocks_per_metronome: 24,
            thirty_seconds_per_quarter: 8,
        })
    }

    /// Returns the expanded denominator value (`2 ^ denominator_power`), or `None` if it overflows `u32`.
    pub fn denominator(&self) -> Option<u32> {
        1u32.checked_shl(u32::from(self.denominator_power))
    }
}

/// SMPTE offset meta event (`0xFF 0x54`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmpteOffset {
    /// Encoded frame rate (top 2 bits) and hour (low 5 bits) byte.
    pub hours: u8,
    /// Minutes (`0..=59`).
    pub minutes: u8,
    /// Seconds (`0..=59`).
    pub seconds: u8,
    /// Frames within the second.
    pub frames: u8,
    /// Sub-frame hundredths (`0..=99`).
    pub fractional_frames: u8,
}

/// Key signature meta event (`0xFF 0x59`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeySignature {
    /// Number of sharps (`1..=7`), flats (`-7..=-1`), or C major / A minor (`0`).
    pub sharps_flats: i8,
    /// `false` for major, `true` for minor.
    pub is_minor: bool,
}

/// Standard MIDI File Meta Event (`0xFF <type> <len> <data>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetaEvent {
    /// Sequence Number (`0x00`). `None` indicates a 0-length event (implicit track number).
    SequenceNumber(Option<u16>),
    /// Arbitrary text event (`0x01`).
    Text(String),
    /// Copyright notice (`0x02`).
    Copyright(String),
    /// Sequence or track name (`0x03`).
    TrackName(String),
    /// Instrument name (`0x04`).
    InstrumentName(String),
    /// Lyric syllable or line (`0x05`).
    Lyrics(String),
    /// Marker text (`0x06`).
    Marker(String),
    /// Cue point description (`0x07`).
    CuePoint(String),
    /// Program (patch) name (`0x08`, RP-019).
    ProgramName(String),
    /// Device (port) name (`0x09`, RP-019).
    DeviceName(String),
    /// MIDI Channel Prefix (`0x20`).
    ChannelPrefix(u8),
    /// MIDI Port (`0x21`).
    MidiPort(u8),
    /// End of Track marker (`0x2F`).
    EndOfTrack,
    /// Set Tempo (`0x51`) in microseconds per quarter note (valid range `0..=0xFF_FFFF`).
    SetTempo(u32),
    /// SMPTE Offset (`0x54`).
    SmpteOffset(SmpteOffset),
    /// Time Signature (`0x58`).
    TimeSignature(TimeSignature),
    /// Key Signature (`0x59`).
    KeySignature(KeySignature),
    /// Sequencer-Specific metadata (`0x7F`).
    ///
    /// Payload length must not exceed [`crate::MAX_VLQ`] (`0x0FFF_FFFF` bytes).
    SequencerSpecific(Vec<u8>),
    /// Any non-standard or unrecognized meta event preserved losslessly.
    ///
    /// Payload length must not exceed [`crate::MAX_VLQ`] (`0x0FFF_FFFF` bytes).
    Unknown {
        /// Raw meta event type byte (`0x00..=0x7F`).
        meta_type: u8,
        /// Raw meta event payload bytes.
        data: Vec<u8>,
    },
}

impl MetaEvent {
    /// Creates a [`MetaEvent::SetTempo`] from beats per minute (quarter notes per minute).
    pub fn tempo_from_bpm(bpm: f64) -> Result<Self> {
        if !bpm.is_finite() || bpm <= 0.0 {
            return Err(MidiError::InvalidFormat(format!(
                "BPM must be finite and positive, got {bpm}"
            )));
        }
        let us_per_quarter = (60_000_000.0 / bpm).round();
        if us_per_quarter < 1.0 || us_per_quarter > f64::from(0x00FF_FFFFu32) {
            return Err(MidiError::ValueOutOfRange {
                field: "tempo (microseconds per quarter note)",
                value: us_per_quarter as i64,
                min: 1,
                max: 0x00FF_FFFF,
            });
        }
        Ok(MetaEvent::SetTempo(us_per_quarter as u32))
    }

    /// Converts a tempo value in microseconds per quarter note into beats per minute.
    pub fn bpm_from_tempo(microseconds_per_quarter: u32) -> f64 {
        60_000_000.0 / f64::from(microseconds_per_quarter)
    }
}
