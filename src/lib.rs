//! A zero-dependency Rust library for reading, writing, and composing Standard MIDI Files (SMF 0/1/2).
//!
//! # Quick Start
//!
//! ## Reading and inspecting a MIDI file
//!
//! ```no_run
//! use midi_oxide::MidiFile;
//!
//! let midi = MidiFile::from_file("tests/fixtures/bach-sinfonia-bwv801.mid")?;
//! println!(
//!     "Format: {:?}, tracks: {}, duration: {:.2}s",
//!     midi.header.format,
//!     midi.num_tracks(),
//!     midi.duration_seconds()
//! );
//! let notes = midi.tracks[0].extract_notes();
//! println!("Extracted {} notes", notes.len());
//! # Ok::<(), midi_oxide::MidiError>(())
//! ```
//!
//! ## Composing and writing a MIDI file
//!
//! ```
//! use midi_oxide::{
//!     gm, pitch, BeatGrid, Chord, Format, MidiFile, TimeDivision, TrackBuilder,
//! };
//!
//! let grid = BeatGrid::new(480);
//! let mut builder = TrackBuilder::new();
//! builder
//!     .name("Piano")
//!     .tempo(120.0)?
//!     .time_signature(4, 4)?
//!     .program(gm::program::ACOUSTIC_GRAND_PIANO)
//!     .note(pitch::parse("C4")?, grid.quarter())
//!     .note(pitch::parse("E4")?, grid.quarter())
//!     .chord(&Chord::Major.notes(pitch::MIDDLE_C), grid.half());
//!
//! let mut midi = MidiFile::new(Format::SingleTrack, TimeDivision::TicksPerQuarterNote(480));
//! midi.add_track(builder.build());
//!
//! let bytes = midi.to_bytes()?;
//! let reparsed = MidiFile::from_bytes(&bytes)?;
//! assert_eq!(reparsed, midi);
//! # Ok::<(), midi_oxide::MidiError>(())
//! ```

#![warn(missing_docs)]

pub mod builder;
pub mod error;
pub mod gm;
pub mod note;
pub mod pitch;
pub mod reader;
pub mod timing;
pub mod transform;
pub mod types;
pub mod vlq;
pub mod writer;

pub use builder::TrackBuilder;
pub use error::{MidiError, Result};
pub use note::{Note, NoteOn};
pub use pitch::{Chord, PitchClass, Scale};
pub use timing::{BeatGrid, TempoChange, TempoMap, DEFAULT_TEMPO_US};
pub use types::{
    Format, KeySignature, MetaEvent, MidiEvent, MidiFile, MidiHeader, MidiMessage, MidiTrack,
    SmpteOffset, TimeDivision, TimeSignature,
};
pub use vlq::MAX_VLQ;
pub use writer::WriteOptions;
