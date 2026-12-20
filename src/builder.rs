//! Ergonomic [`TrackBuilder`] for composing MIDI tracks with sequential cursors or absolute ticks.

use crate::error::Result;
use crate::note::{message_priority, scheduled_to_track, Note};
use crate::types::{KeySignature, MetaEvent, MidiMessage, MidiTrack, TimeSignature};

/// Builder for composing a [`MidiTrack`] using sequential cursor methods (`.note()`, `.chord()`,
/// `.rest()`) and/or absolute-tick placement (`.note_at()`, `.chord_at()`, `.event_at()`).
///
/// # Example
///
/// ```
/// use midi_oxide::{gm, pitch, BeatGrid, Chord, TrackBuilder};
///
/// let grid = BeatGrid::new(480);
/// let mut builder = TrackBuilder::new();
/// builder
///     .name("Piano")
///     .tempo(120.0)?
///     .program(gm::program::ACOUSTIC_GRAND_PIANO)
///     .note(pitch::parse("C4")?, grid.quarter())
///     .note(pitch::parse("E4")?, grid.quarter())
///     .chord(&Chord::Major.notes(pitch::MIDDLE_C), grid.half());
///
/// let track = builder.build();
/// assert!(track.has_end_of_track());
/// # Ok::<(), midi_oxide::MidiError>(())
/// ```
#[derive(Debug, Clone)]
pub struct TrackBuilder {
    cursor: u64,
    channel: u8,
    velocity: u8,
    release_velocity: u8,
    next_order: usize,
    scheduled: Vec<(u64, u8, usize, MidiMessage)>,
}

impl Default for TrackBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl TrackBuilder {
    /// Creates a new [`TrackBuilder`] starting at tick `0`, channel `0`, velocity `100`.
    pub fn new() -> Self {
        Self::with_capacity(0)
    }

    /// Creates a new [`TrackBuilder`] with pre-allocated capacity for at least `capacity`
    /// scheduled events (note that each note schedules 2 events: `NoteOn` and `NoteOff`).
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            cursor: 0,
            channel: 0,
            velocity: 100,
            release_velocity: 0,
            next_order: 0,
            scheduled: Vec::with_capacity(capacity),
        }
    }

    /// Sets the active MIDI channel (`0..=15`) for subsequent channel events.
    pub fn channel(&mut self, channel: u8) -> &mut Self {
        self.channel = channel;
        self
    }

    /// Sets the default note-on velocity (`1..=127`) for subsequent `.note()` / `.chord()` calls.
    pub fn velocity(&mut self, velocity: u8) -> &mut Self {
        self.velocity = velocity;
        self
    }

    /// Sets the default note-off release velocity (`0..=127`).
    pub fn release_velocity(&mut self, velocity: u8) -> &mut Self {
        self.release_velocity = velocity;
        self
    }

    /// Returns the current cursor position in absolute ticks.
    pub fn cursor(&self) -> u64 {
        self.cursor
    }

    /// Moves the cursor to an absolute tick position.
    pub fn seek(&mut self, tick: u64) -> &mut Self {
        self.cursor = tick;
        self
    }

    /// Advances the cursor forward by `duration_ticks` without emitting any events.
    pub fn rest(&mut self, duration_ticks: u64) -> &mut Self {
        self.cursor = self.cursor.saturating_add(duration_ticks);
        self
    }

    /// Inserts a [`MetaEvent::TrackName`] at the current cursor position.
    pub fn name(&mut self, name: impl Into<String>) -> &mut Self {
        self.push_scheduled(
            self.cursor,
            MidiMessage::Meta(MetaEvent::TrackName(name.into())),
        );
        self
    }

    /// Inserts a [`MetaEvent::InstrumentName`] at the current cursor position.
    pub fn instrument_name(&mut self, name: impl Into<String>) -> &mut Self {
        self.push_scheduled(
            self.cursor,
            MidiMessage::Meta(MetaEvent::InstrumentName(name.into())),
        );
        self
    }

    /// Inserts a [`MetaEvent::SetTempo`] from BPM at the current cursor position.
    pub fn tempo(&mut self, bpm: f64) -> Result<&mut Self> {
        let meta = MetaEvent::tempo_from_bpm(bpm)?;
        self.push_scheduled(self.cursor, MidiMessage::Meta(meta));
        Ok(self)
    }

    /// Inserts a [`MetaEvent::TimeSignature`] at the current cursor position.
    pub fn time_signature(&mut self, numerator: u8, denominator: u16) -> Result<&mut Self> {
        let ts = TimeSignature::new(numerator, denominator)?;
        self.push_scheduled(self.cursor, MidiMessage::Meta(MetaEvent::TimeSignature(ts)));
        Ok(self)
    }

    /// Inserts a [`MetaEvent::KeySignature`] at the current cursor position.
    pub fn key_signature(&mut self, sharps_flats: i8, is_minor: bool) -> &mut Self {
        self.meta(MetaEvent::KeySignature(KeySignature {
            sharps_flats,
            is_minor,
        }))
    }

    /// Inserts an arbitrary [`MetaEvent`] at the current cursor position.
    pub fn meta(&mut self, meta: MetaEvent) -> &mut Self {
        self.push_scheduled(self.cursor, MidiMessage::Meta(meta));
        self
    }

    /// Inserts a [`MetaEvent::SequencerSpecific`] event at the current cursor position.
    pub fn sequencer_specific(&mut self, data: impl Into<Vec<u8>>) -> &mut Self {
        self.meta(MetaEvent::SequencerSpecific(data.into()))
    }

    /// Inserts a [`MidiMessage::ProgramChange`] on the active channel at the current cursor.
    pub fn program(&mut self, program: u8) -> &mut Self {
        self.push_scheduled(
            self.cursor,
            MidiMessage::ProgramChange {
                channel: self.channel,
                program,
            },
        );
        self
    }

    /// Inserts a [`MidiMessage::ControlChange`] on the active channel at the current cursor.
    pub fn control_change(&mut self, controller: u8, value: u8) -> &mut Self {
        self.push_scheduled(
            self.cursor,
            MidiMessage::ControlChange {
                channel: self.channel,
                controller,
                value,
            },
        );
        self
    }

    /// Inserts a [`MidiMessage::PitchBend`] on the active channel at the current cursor.
    pub fn pitch_bend(&mut self, value: i16) -> &mut Self {
        self.push_scheduled(
            self.cursor,
            MidiMessage::PitchBend {
                channel: self.channel,
                value,
            },
        );
        self
    }

    /// Adds a single note at the current cursor using the active channel and default velocity,
    /// then advances the cursor by `duration_ticks`.
    pub fn note(&mut self, note: u8, duration_ticks: u64) -> &mut Self {
        let velocity = self.velocity;
        self.note_vel(note, velocity, duration_ticks)
    }

    /// Adds a single note at the current cursor with an explicit `velocity`, then advances the
    /// cursor by `duration_ticks`.
    pub fn note_vel(&mut self, note: u8, velocity: u8, duration_ticks: u64) -> &mut Self {
        let start = self.cursor;
        self.note_at(start, note, velocity, duration_ticks);
        self.cursor = start.saturating_add(duration_ticks);
        self
    }

    /// Places a note at an explicit `start_tick` on the active channel without moving the cursor.
    pub fn note_at(
        &mut self,
        start_tick: u64,
        note: u8,
        velocity: u8,
        duration_ticks: u64,
    ) -> &mut Self {
        let channel = self.channel;
        let release_velocity = self.release_velocity;
        self.add_note(Note {
            channel,
            note,
            velocity,
            release_velocity,
            start_tick,
            duration_ticks,
        })
    }

    /// Adds a chord (multiple simultaneous notes) at the current cursor using the default
    /// velocity, then advances the cursor by `duration_ticks`.
    pub fn chord(&mut self, notes: &[u8], duration_ticks: u64) -> &mut Self {
        let velocity = self.velocity;
        self.chord_vel(notes, velocity, duration_ticks)
    }

    /// Adds a chord at the current cursor with an explicit `velocity`, then advances the cursor
    /// by `duration_ticks`.
    pub fn chord_vel(&mut self, notes: &[u8], velocity: u8, duration_ticks: u64) -> &mut Self {
        let start = self.cursor;
        self.chord_at(start, notes, velocity, duration_ticks);
        self.cursor = start.saturating_add(duration_ticks);
        self
    }

    /// Places a chord at an explicit `start_tick` on the active channel without moving the cursor.
    pub fn chord_at(
        &mut self,
        start_tick: u64,
        notes: &[u8],
        velocity: u8,
        duration_ticks: u64,
    ) -> &mut Self {
        for &n in notes {
            self.note_at(start_tick, n, velocity, duration_ticks);
        }
        self
    }

    /// Schedules a [`Note`] struct at its own channel and tick range without moving the cursor.
    pub fn add_note(&mut self, note: Note) -> &mut Self {
        self.push_scheduled(
            note.start_tick,
            MidiMessage::NoteOn {
                channel: note.channel,
                note: note.note,
                velocity: note.velocity,
            },
        );
        self.push_scheduled(
            note.end_tick(),
            MidiMessage::NoteOff {
                channel: note.channel,
                note: note.note,
                velocity: note.release_velocity,
            },
        );
        self
    }

    /// Schedules an arbitrary [`MidiMessage`] at an explicit absolute tick without moving the cursor.
    pub fn event_at(&mut self, tick: u64, message: MidiMessage) -> &mut Self {
        self.push_scheduled(tick, message);
        self
    }

    /// Finalizes the track, sorting all scheduled events by tick and converting to delta times.
    ///
    /// Always ends with [`MetaEvent::EndOfTrack`] at or after the current cursor position.
    pub fn build(self) -> MidiTrack {
        scheduled_to_track(self.scheduled, self.cursor)
    }

    fn push_scheduled(&mut self, tick: u64, message: MidiMessage) {
        let prio = message_priority(&message);
        let ord = self.next_order;
        self.next_order += 1;
        self.scheduled.push((tick, prio, ord, message));
    }
}
