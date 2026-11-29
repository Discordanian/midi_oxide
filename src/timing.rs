//! Musical beat duration helpers, absolute tick utilities, and tempo-map time conversion.

use std::time::Duration;

use crate::error::Result;
use crate::types::{MetaEvent, MidiEvent, MidiFile, MidiMessage, MidiTrack, TimeDivision};

/// Default SMF 1.0 tempo: `500_000` microseconds per quarter note (`120.0` BPM).
pub const DEFAULT_TEMPO_US: u32 = 500_000;

/// Helper for computing musical note durations in ticks from a ticks-per-quarter-note (PPQN) resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BeatGrid {
    ppqn: u16,
}

impl BeatGrid {
    /// Creates a [`BeatGrid`] for the given ticks-per-quarter-note resolution (e.g. `480`).
    pub const fn new(ppqn: u16) -> Self {
        Self { ppqn }
    }

    /// Returns the underlying ticks per quarter note (PPQN).
    pub const fn ppqn(self) -> u16 {
        self.ppqn
    }

    /// Ticks in a whole note (4 quarter notes).
    pub const fn whole(self) -> u64 {
        (self.ppqn as u64) * 4
    }

    /// Ticks in a half note (2 quarter notes).
    pub const fn half(self) -> u64 {
        (self.ppqn as u64) * 2
    }

    /// Ticks in a quarter note (1 beat).
    pub const fn quarter(self) -> u64 {
        self.ppqn as u64
    }

    /// Ticks in an eighth note (`ppqn / 2`).
    pub const fn eighth(self) -> u64 {
        (self.ppqn as u64) / 2
    }

    /// Ticks in a sixteenth note (`ppqn / 4`).
    pub const fn sixteenth(self) -> u64 {
        (self.ppqn as u64) / 4
    }

    /// Ticks in a thirty-second note (`ppqn / 8`).
    pub const fn thirty_second(self) -> u64 {
        (self.ppqn as u64) / 8
    }

    /// Converts a fractional number of quarter-note beats into ticks, rounded to the nearest tick.
    pub fn beats(self, quarter_notes: f64) -> u64 {
        if !quarter_notes.is_finite() || quarter_notes <= 0.0 {
            return 0;
        }
        (quarter_notes * f64::from(self.ppqn)).round() as u64
    }

    /// Returns the dotted duration (`1.5x`) of `ticks`.
    pub const fn dotted(ticks: u64) -> u64 {
        ticks + ticks / 2
    }

    /// Returns the triplet duration (`2/3x`) of `ticks`.
    pub const fn triplet(ticks: u64) -> u64 {
        (ticks * 2) / 3
    }
}

impl TimeDivision {
    /// Returns a [`BeatGrid`] if this time division is [`TimeDivision::TicksPerQuarterNote`].
    pub const fn beat_grid(self) -> Option<BeatGrid> {
        match self {
            TimeDivision::TicksPerQuarterNote(ppqn) => Some(BeatGrid::new(ppqn)),
            TimeDivision::Smpte { .. } => None,
        }
    }
}

/// A tempo change at an absolute tick position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TempoChange {
    /// Absolute tick position where this tempo takes effect.
    pub tick: u64,
    /// Tempo in microseconds per quarter note.
    pub microseconds_per_quarter: u32,
}

impl TempoChange {
    /// Returns this tempo in beats per minute (quarter notes per minute).
    pub fn bpm(self) -> f64 {
        MetaEvent::bpm_from_tempo(self.microseconds_per_quarter)
    }
}

#[derive(Debug, Clone)]
struct TempoSegment {
    tick: u64,
    start_seconds: f64,
    microseconds_per_quarter: u32,
}

/// Maps between MIDI ticks and wall-clock time (seconds / [`Duration`]), accounting for
/// tempo changes across a MIDI file.
#[derive(Debug, Clone)]
pub struct TempoMap {
    division: TimeDivision,
    changes: Vec<TempoChange>,
    segments: Vec<TempoSegment>,
}

impl TempoMap {
    /// Builds a [`TempoMap`] by scanning all [`MetaEvent::SetTempo`] events in `midi`.
    ///
    /// Per SMF 1.0, if no tempo event occurs at tick `0`, the map begins at `120.0` BPM
    /// (`500_000` microseconds per quarter note).
    pub fn from_midi(midi: &MidiFile) -> Self {
        let mut raw_changes: Vec<(u64, usize, u32)> = Vec::new();
        let mut order = 0usize;

        for track in &midi.tracks {
            let mut tick = 0u64;
            for event in &track.events {
                tick = tick.saturating_add(u64::from(event.delta_time));
                if let MidiMessage::Meta(MetaEvent::SetTempo(us)) = event.message {
                    if us > 0 {
                        raw_changes.push((tick, order, us));
                        order += 1;
                    }
                }
            }
        }

        // Sort by tick, keeping the latest event if multiple tempo changes share a tick.
        raw_changes.sort_by_key(|&(tick, ord, _)| (tick, ord));

        let mut changes: Vec<TempoChange> = Vec::new();
        for (tick, _, us) in raw_changes {
            if let Some(last) = changes.last_mut() {
                if last.tick == tick {
                    last.microseconds_per_quarter = us;
                    continue;
                }
            }
            changes.push(TempoChange {
                tick,
                microseconds_per_quarter: us,
            });
        }

        if changes.first().map(|c| c.tick) != Some(0) {
            changes.insert(
                0,
                TempoChange {
                    tick: 0,
                    microseconds_per_quarter: DEFAULT_TEMPO_US,
                },
            );
        }

        Self::from_changes(midi.header.time_division, changes)
    }

    /// Creates a constant-tempo [`TempoMap`] for the given PPQN and BPM.
    pub fn constant_bpm(ppqn: u16, bpm: f64) -> Result<Self> {
        let MetaEvent::SetTempo(us) = MetaEvent::tempo_from_bpm(bpm)? else {
            unreachable!()
        };
        Ok(Self::from_changes(
            TimeDivision::TicksPerQuarterNote(ppqn),
            vec![TempoChange {
                tick: 0,
                microseconds_per_quarter: us,
            }],
        ))
    }

    fn from_changes(division: TimeDivision, changes: Vec<TempoChange>) -> Self {
        let mut segments = Vec::with_capacity(changes.len());
        let mut current_seconds = 0.0;

        for (i, change) in changes.iter().enumerate() {
            if i > 0 {
                let prev = &changes[i - 1];
                let delta_ticks = change.tick - prev.tick;
                current_seconds += ticks_to_seconds_in_segment(
                    division,
                    prev.microseconds_per_quarter,
                    delta_ticks,
                );
            }
            segments.push(TempoSegment {
                tick: change.tick,
                start_seconds: current_seconds,
                microseconds_per_quarter: change.microseconds_per_quarter,
            });
        }

        Self {
            division,
            changes,
            segments,
        }
    }

    /// Returns the sorted list of tempo changes in this map (always starting at tick `0`).
    pub fn changes(&self) -> &[TempoChange] {
        &self.changes
    }

    /// Returns the active tempo in microseconds per quarter note at `tick`.
    pub fn tempo_at(&self, tick: u64) -> u32 {
        let idx = self.segment_index_for_tick(tick);
        self.segments[idx].microseconds_per_quarter
    }

    /// Returns the active tempo in beats per minute at `tick`.
    pub fn bpm_at(&self, tick: u64) -> f64 {
        MetaEvent::bpm_from_tempo(self.tempo_at(tick))
    }

    /// Converts an absolute MIDI tick position into elapsed seconds.
    pub fn tick_to_seconds(&self, tick: u64) -> f64 {
        let idx = self.segment_index_for_tick(tick);
        let seg = &self.segments[idx];
        let delta_ticks = tick - seg.tick;
        seg.start_seconds
            + ticks_to_seconds_in_segment(self.division, seg.microseconds_per_quarter, delta_ticks)
    }

    /// Converts an absolute MIDI tick position into a [`Duration`].
    pub fn tick_to_duration(&self, tick: u64) -> Duration {
        let secs = self.tick_to_seconds(tick);
        if secs <= 0.0 || !secs.is_finite() {
            Duration::ZERO
        } else {
            Duration::from_secs_f64(secs)
        }
    }

    /// Converts an elapsed time in seconds to the nearest absolute MIDI tick.
    pub fn seconds_to_tick(&self, seconds: f64) -> u64 {
        if !seconds.is_finite() || seconds <= 0.0 {
            return 0;
        }
        let idx = match self
            .segments
            .binary_search_by(|seg| seg.start_seconds.total_cmp(&seconds))
        {
            Ok(i) => i,
            Err(i) => i.saturating_sub(1),
        };
        let seg = &self.segments[idx];
        let remaining_secs = (seconds - seg.start_seconds).max(0.0);
        let ticks_per_sec = ticks_per_second(self.division, seg.microseconds_per_quarter);
        seg.tick + (remaining_secs * ticks_per_sec).round() as u64
    }

    /// Computes the total playback duration of `midi` in seconds.
    pub fn duration_seconds(&self, midi: &MidiFile) -> f64 {
        self.tick_to_seconds(midi.duration_ticks())
    }

    fn segment_index_for_tick(&self, tick: u64) -> usize {
        match self.segments.binary_search_by_key(&tick, |seg| seg.tick) {
            Ok(i) => i,
            Err(i) => i.saturating_sub(1),
        }
    }
}

fn ticks_per_second(division: TimeDivision, microseconds_per_quarter: u32) -> f64 {
    match division {
        TimeDivision::TicksPerQuarterNote(ppqn) => {
            f64::from(ppqn) * 1_000_000.0 / f64::from(microseconds_per_quarter)
        }
        TimeDivision::Smpte {
            frames_per_second,
            ticks_per_frame,
        } => {
            let fps = if frames_per_second == 29 {
                29.97
            } else {
                f64::from(frames_per_second)
            };
            fps * f64::from(ticks_per_frame)
        }
    }
}

fn ticks_to_seconds_in_segment(
    division: TimeDivision,
    microseconds_per_quarter: u32,
    delta_ticks: u64,
) -> f64 {
    if delta_ticks == 0 {
        return 0.0;
    }
    let tps = ticks_per_second(division, microseconds_per_quarter);
    if tps <= 0.0 {
        0.0
    } else {
        (delta_ticks as f64) / tps
    }
}

impl MidiTrack {
    /// Returns all events paired with their cumulative absolute tick position.
    pub fn absolute_events(&self) -> Vec<(u64, &MidiEvent)> {
        let mut tick = 0u64;
        let mut out = Vec::with_capacity(self.events.len());
        for event in &self.events {
            tick = tick.saturating_add(u64::from(event.delta_time));
            out.push((tick, event));
        }
        out
    }

    /// Returns the total length of this track in ticks (the absolute tick of its final event).
    pub fn duration_ticks(&self) -> u64 {
        self.events
            .iter()
            .fold(0u64, |acc, e| acc.saturating_add(u64::from(e.delta_time)))
    }
}

impl MidiFile {
    /// Returns the maximum duration in ticks across all tracks in this file.
    pub fn duration_ticks(&self) -> u64 {
        self.tracks
            .iter()
            .map(MidiTrack::duration_ticks)
            .max()
            .unwrap_or(0)
    }

    /// Builds a [`TempoMap`] from this MIDI file's tempo events.
    pub fn tempo_map(&self) -> TempoMap {
        TempoMap::from_midi(self)
    }

    /// Computes the total playback duration of this MIDI file in seconds.
    pub fn duration_seconds(&self) -> f64 {
        self.tempo_map().duration_seconds(self)
    }
}
