//! Musical transformations and SMF format conversions (transpose, quantize, Type 0 <-> Type 1).

use crate::gm::DRUM_CHANNEL;
use crate::note::{message_priority, scheduled_to_track};
use crate::types::{Format, MetaEvent, MidiFile, MidiMessage, MidiTrack};

impl MidiTrack {
    /// Transposes all pitched note events in this track by `semitones`, clamping to `0..=127`.
    ///
    /// Events on the General MIDI percussion channel ([`DRUM_CHANNEL`], channel `9`) are left
    /// untouched. Use [`MidiTrack::transpose_all`] to include channel `9`.
    pub fn transpose(&mut self, semitones: i8) {
        transpose_track_inner(self, semitones, true);
    }

    /// Transposes all pitched note events on **every** channel (including [`DRUM_CHANNEL`])
    /// by `semitones`, clamping to `0..=127`.
    pub fn transpose_all(&mut self, semitones: i8) {
        transpose_track_inner(self, semitones, false);
    }

    /// Quantizes all events in this track by snapping their absolute tick positions to the
    /// nearest multiple of `grid_ticks`.
    ///
    /// Does nothing if `grid_ticks <= 1`.
    pub fn quantize(&mut self, grid_ticks: u64) {
        if grid_ticks <= 1 {
            return;
        }

        let mut scheduled = Vec::with_capacity(self.events.len());
        let mut tick = 0u64;
        let mut max_tick = 0u64;

        for (ord, event) in self.events.drain(..).enumerate() {
            tick = tick.saturating_add(u64::from(event.delta_time));
            let quantized = ((tick.saturating_add(grid_ticks / 2)) / grid_ticks) * grid_ticks;
            max_tick = max_tick.max(quantized);

            if matches!(event.message, MidiMessage::Meta(MetaEvent::EndOfTrack)) {
                continue;
            }
            let prio = message_priority(&event.message);
            scheduled.push((quantized, prio, ord, event.message));
        }

        *self = scheduled_to_track(scheduled, max_tick);
    }
}

impl MidiFile {
    /// Transposes all tracks in this MIDI file by `semitones`, skipping [`DRUM_CHANNEL`] (`9`).
    pub fn transpose(&mut self, semitones: i8) {
        for track in &mut self.tracks {
            track.transpose(semitones);
        }
    }

    /// Quantizes all tracks in this MIDI file to the nearest multiple of `grid_ticks`.
    pub fn quantize(&mut self, grid_ticks: u64) {
        for track in &mut self.tracks {
            track.quantize(grid_ticks);
        }
    }

    /// Merges all tracks into a single-track SMF Format 0 ([`Format::SingleTrack`]) file.
    ///
    /// Preserves exact absolute tick timing across tracks and replaces individual track
    /// `EndOfTrack` markers with a single `EndOfTrack` at the end of the merged track.
    pub fn to_format_0(&self) -> MidiFile {
        let mut scheduled = Vec::new();
        let mut ord = 0usize;
        let mut max_tick = 0u64;

        for track in &self.tracks {
            let mut tick = 0u64;
            for event in &track.events {
                tick = tick.saturating_add(u64::from(event.delta_time));
                max_tick = max_tick.max(tick);
                if matches!(event.message, MidiMessage::Meta(MetaEvent::EndOfTrack)) {
                    continue;
                }
                let prio = message_priority(&event.message);
                scheduled.push((tick, prio, ord, event.message.clone()));
                ord += 1;
            }
        }

        let mut merged = MidiFile::new(Format::SingleTrack, self.header.time_division);
        merged.add_track(scheduled_to_track(scheduled, max_tick));
        merged
    }

    /// Splits events across channels into an SMF Format 1 ([`Format::MultiTrack`]) file.
    ///
    /// - Track `0` contains all non-channel events (`Meta`, `SysEx`, `Escape`), acting as the
    ///   standard tempo/meta map track.
    /// - Each MIDI channel (`0..=15`) that has at least one channel voice event gets its own
    ///   dedicated track, ordered by channel number.
    pub fn to_format_1_by_channel(&self) -> MidiFile {
        let mut meta_events = Vec::new();
        let mut channel_events: [Vec<(u64, u8, usize, MidiMessage)>; 16] =
            std::array::from_fn(|_| Vec::new());
        let mut ord = 0usize;

        for track in &self.tracks {
            let mut tick = 0u64;
            for event in &track.events {
                tick = tick.saturating_add(u64::from(event.delta_time));
                if matches!(event.message, MidiMessage::Meta(MetaEvent::EndOfTrack)) {
                    continue;
                }
                let prio = message_priority(&event.message);
                if let Some(ch) = event.message.channel() {
                    if let Some(bucket) = channel_events.get_mut(usize::from(ch)) {
                        bucket.push((tick, prio, ord, event.message.clone()));
                    }
                } else {
                    meta_events.push((tick, prio, ord, event.message.clone()));
                }
                ord += 1;
            }
        }

        let mut result = MidiFile::new(Format::MultiTrack, self.header.time_division);
        result.add_track(scheduled_to_track(meta_events, 0));

        for bucket in channel_events {
            if !bucket.is_empty() {
                result.add_track(scheduled_to_track(bucket, 0));
            }
        }

        result
    }
}

fn transpose_track_inner(track: &mut MidiTrack, semitones: i8, skip_drums: bool) {
    if semitones == 0 {
        return;
    }

    for event in &mut track.events {
        match &mut event.message {
            MidiMessage::NoteOn { channel, note, .. }
            | MidiMessage::NoteOff { channel, note, .. }
            | MidiMessage::PolyphonicKeyPressure { channel, note, .. } => {
                if skip_drums && *channel == DRUM_CHANNEL {
                    continue;
                }
                *note = (i16::from(*note) + i16::from(semitones)).clamp(0, 127) as u8;
            }
            _ => {}
        }
    }
}
