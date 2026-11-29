//! A zero-dependency Rust library for reading and writing Standard MIDI Files (SMF 1.0).
//!
//! # Quick Start
//!
//! ## Reading a MIDI file
//!
//! ```no_run
//! use midi_oxidizer::MidiFile;
//!
//! let midi = MidiFile::from_file("samples/bachinv1.mid")?;
//! println!("Format: {:?}, tracks: {}", midi.header.format, midi.num_tracks());
//! # Ok::<(), midi_oxidizer::MidiError>(())
//! ```
//!
//! ## Creating and writing a MIDI file
//!
//! ```
//! use midi_oxidizer::{
//!     Format, MetaEvent, MidiFile, MidiMessage, MidiTrack, TimeDivision, TimeSignature,
//! };
//!
//! let mut midi = MidiFile::new(Format::SingleTrack, TimeDivision::TicksPerQuarterNote(480));
//! let mut track = MidiTrack::new();
//! track.push(0, MidiMessage::Meta(MetaEvent::TrackName("Lead".into())));
//! track.push(0, MidiMessage::Meta(MetaEvent::tempo_from_bpm(120.0)?));
//! track.push(0, MidiMessage::Meta(MetaEvent::TimeSignature(TimeSignature::new(4, 4)?)));
//! track.push(0, MidiMessage::NoteOn { channel: 0, note: 60, velocity: 100 });
//! track.push(480, MidiMessage::NoteOff { channel: 0, note: 60, velocity: 64 });
//! midi.add_track(track);
//!
//! let bytes = midi.to_bytes()?;
//! let reparsed = MidiFile::from_bytes(&bytes)?;
//! assert_eq!(reparsed.header, midi.header);
//! # Ok::<(), midi_oxidizer::MidiError>(())
//! ```

pub mod error;
pub mod reader;
pub mod types;
pub mod vlq;
pub mod writer;

pub use error::{MidiError, Result};
pub use types::{
    Format, KeySignature, MetaEvent, MidiEvent, MidiFile, MidiHeader, MidiMessage, MidiTrack,
    SmpteOffset, TimeDivision, TimeSignature,
};
pub use writer::WriteOptions;
