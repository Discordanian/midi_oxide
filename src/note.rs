//! High-level [`Note`] representation with bidirectional conversion to and from [`MidiTrack`].

use std::collections::{HashMap, VecDeque};

use crate::types::{MetaEvent, MidiEvent, MidiMessage, MidiTrack};

/// A high-level musical note with an explicit start tick and duration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Note {
    /// MIDI channel (`0..=15`).
    pub channel: u8,
    /// MIDI note number (`0..=127`, where `60` is middle C / `C4`).
    pub note: u8,
    /// Note-on velocity (`1..=127`).
    pub velocity: u8,
    /// Note-off release velocity (`0..=127`).
    pub release_velocity: u8,
    /// Absolute start position in ticks.
    pub start_tick: u64,
    /// Duration of the note in ticks.
    pub duration_ticks: u64,
}

impl Note {
    /// Creates a new [`Note`] with a default `release_velocity` of `0`.
    pub const fn new(
        channel: u8,
        note: u8,
        velocity: u8,
        start_tick: u64,
        duration_ticks: u64,
    ) -> Self {
        Self {
            channel,
            note,
            velocity,
            release_velocity: 0,
            start_tick,
            duration_ticks,
        }
    }

    /// Returns the absolute tick at which this note ends (`start_tick + duration_ticks`).
    pub const fn end_tick(&self) -> u64 {
        self.start_tick.saturating_add(self.duration_ticks)
    }
}

/// A lightweight active note-on event (`velocity > 0`) paired with its absolute tick position.
///
/// Yielded by [`MidiTrack::note_ons`] without the `HashMap` pairing overhead of
/// [`MidiTrack::extract_notes`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteOn {
    /// Absolute tick position of this note-on event.
    pub tick: u64,
    /// MIDI channel (`0..=15`).
    pub channel: u8,
    /// MIDI note number (`0..=127`).
    pub note: u8,
    /// Attack velocity (`1..=127`).
    pub velocity: u8,
}

impl MidiTrack {
    /// Returns a zero-allocation iterator over all active note-on events (`velocity > 0`) in
    /// this track, each paired with its cumulative absolute tick position.
    ///
    /// Unlike [`MidiTrack::extract_notes`], this skips `NoteOff` pairing and avoids any heap
    /// allocation.
    pub fn note_ons(&self) -> impl Iterator<Item = NoteOn> + '_ {
        let mut tick = 0u64;
        self.events.iter().filter_map(move |event| {
            tick = tick.saturating_add(u64::from(event.delta_time));
            match event.message {
                MidiMessage::NoteOn {
                    channel,
                    note,
                    velocity,
                } if velocity > 0 => Some(NoteOn {
                    tick,
                    channel,
                    note,
                    velocity,
                }),
                _ => None,
            }
        })
    }

    /// Extracts paired [`Note`]s from this track's `NoteOn` and `NoteOff` events.
    ///
    /// - Both `MidiMessage::NoteOff` and `MidiMessage::NoteOn { velocity: 0, .. }` terminate
    ///   an active note.
    /// - Overlapping notes on the same `(channel, note)` are paired in FIFO order.
    /// - Unterminated notes are closed at the track's final tick.
    /// - Returned notes are sorted by `(start_tick, channel, note, duration_ticks)`.
    pub fn extract_notes(&self) -> Vec<Note> {
        let mut active: HashMap<(u8, u8), VecDeque<(u64, u8)>> = HashMap::new();
        let mut notes = Vec::new();
        let mut tick = 0u64;

        for event in &self.events {
            tick = tick.saturating_add(u64::from(event.delta_time));

            match event.message {
                MidiMessage::NoteOn {
                    channel,
                    note,
                    velocity,
                } if velocity > 0 => {
                    active
                        .entry((channel, note))
                        .or_default()
                        .push_back((tick, velocity));
                }
                MidiMessage::NoteOn {
                    channel,
                    note,
                    velocity: 0,
                } => {
                    if let Some((start_tick, velocity)) = active
                        .get_mut(&(channel, note))
                        .and_then(VecDeque::pop_front)
                    {
                        notes.push(Note {
                            channel,
                            note,
                            velocity,
                            release_velocity: 0,
                            start_tick,
                            duration_ticks: tick.saturating_sub(start_tick),
                        });
                    }
                }
                MidiMessage::NoteOff {
                    channel,
                    note,
                    velocity: release_velocity,
                } => {
                    if let Some((start_tick, velocity)) = active
                        .get_mut(&(channel, note))
                        .and_then(VecDeque::pop_front)
                    {
                        notes.push(Note {
                            channel,
                            note,
                            velocity,
                            release_velocity,
                            start_tick,
                            duration_ticks: tick.saturating_sub(start_tick),
                        });
                    }
                }
                _ => {}
            }
        }

        // Close any lingering notes at the end of the track.
        for ((channel, note), queue) in active {
            for (start_tick, velocity) in queue {
                notes.push(Note {
                    channel,
                    note,
                    velocity,
                    release_velocity: 0,
                    start_tick,
                    duration_ticks: tick.saturating_sub(start_tick),
                });
            }
        }

        notes.sort_by_key(|n| (n.start_tick, n.channel, n.note, n.duration_ticks));
        notes
    }

    /// Constructs a delta-timed [`MidiTrack`] from a slice of [`Note`]s, terminated with
    /// [`MetaEvent::EndOfTrack`].
    ///
    /// When a `NoteOff` and a `NoteOn` occur on the same tick, `NoteOff` is emitted first so
    /// consecutive identical pitches re-trigger cleanly.
    pub fn from_notes(notes: &[Note]) -> Self {
        let mut scheduled: Vec<(u64, u8, usize, MidiMessage)> = Vec::with_capacity(notes.len() * 2);

        for (idx, n) in notes.iter().enumerate() {
            scheduled.push((
                n.start_tick,
                2,
                idx * 2,
                MidiMessage::NoteOn {
                    channel: n.channel,
                    note: n.note,
                    velocity: n.velocity,
                },
            ));
            scheduled.push((
                n.end_tick(),
                1,
                idx * 2 + 1,
                MidiMessage::NoteOff {
                    channel: n.channel,
                    note: n.note,
                    velocity: n.release_velocity,
                },
            ));
        }

        scheduled_to_track(scheduled, 0)
    }
}

/// Converts `(absolute_tick, priority, order, message)` tuples into a delta-timed [`MidiTrack`]
/// ending with [`MetaEvent::EndOfTrack`] at `max(min_end_tick, last_event_tick)`.
pub(crate) fn scheduled_to_track(
    mut scheduled: Vec<(u64, u8, usize, MidiMessage)>,
    min_end_tick: u64,
) -> MidiTrack {
    scheduled.sort_by_key(|&(tick, prio, ord, _)| (tick, prio, ord));

    let mut events = Vec::with_capacity(scheduled.len() + 1);
    let mut last_tick = 0u64;

    for (tick, _, _, message) in scheduled {
        let delta = tick.saturating_sub(last_tick);
        last_tick = tick;
        events.push(MidiEvent::new(delta as u32, message));
    }

    let has_eot = matches!(
        events.last().map(|e| &e.message),
        Some(MidiMessage::Meta(MetaEvent::EndOfTrack))
    );
    if !has_eot {
        let tail_delta = min_end_tick.saturating_sub(last_tick);
        events.push(MidiEvent::new(
            tail_delta as u32,
            MidiMessage::Meta(MetaEvent::EndOfTrack),
        ));
    }

    MidiTrack { events }
}

/// Returns the deterministic event ordering priority at identical ticks:
/// setup/meta/control (`0`) < `NoteOff` (`1`) < `NoteOn` (`2`) < `EndOfTrack` (`3`).
pub(crate) fn message_priority(message: &MidiMessage) -> u8 {
    match message {
        MidiMessage::Meta(MetaEvent::EndOfTrack) => 3,
        MidiMessage::NoteOn { velocity, .. } if *velocity > 0 => 2,
        MidiMessage::NoteOff { .. } | MidiMessage::NoteOn { velocity: 0, .. } => 1,
        _ => 0,
    }
}
