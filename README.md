# midi_oxide

A zero-dependency Rust library for reading, writing, transforming, and composing Standard MIDI Files (SMF Format 0, 1, and 2).

## Why `midi_oxide`?

Most other MIDI libraries focus either on low-level, zero-copy wire parsing (leaving you to manage lifetimes against raw byte buffers and manually compute delta times, pair note-on/note-off events, and track tempo changes) or on basic file I/O without higher-level musical tooling.

If you need a crate with:

- **Owned, easy-to-mutate data structures** you can inspect, edit, and serialize without lifetime gymnastics,
- **Two-way musical tooling out of the box** — extracting paired `Note`s with start/duration from existing files, transforming tracks (`transpose`, `quantize`, Format 0 ↔ 1 conversion), and composing new music with `TrackBuilder`, `BeatGrid`, `TempoMap`, scales, chords, and General MIDI constants, and
- **Zero external dependencies** for fast builds and a minimal footprint,

then `midi_oxide` is built for those needs.

## Features

- **Zero dependencies** — built purely on the Rust standard library (`std`).
- **Full SMF 1.0 read & write** — Format 0 (`SingleTrack`), Format 1 (`MultiTrack`), and Format 2 (`SequentialTracks`), PPQN and SMPTE time divisions, running status decoding and optional running status compression, SysEx / escaped SysEx, and all standard meta events (preserving unknown meta events losslessly).
- **Composition & music theory helpers** — pitch parsing (`"C4"` ↔ `60`), Hz frequency conversion, scales, chords & inversions, and General MIDI Level 1 constants (all 128 programs, common CC numbers, and drum map).
- **High-level note & track tooling** — ergonomic `TrackBuilder` (sequential cursor + absolute tick placement), bidirectional `Note` extraction/encoding, `BeatGrid`, multi-tempo `TempoMap` (ticks ↔ seconds), `transpose`, `quantize`, and Format 0 ↔ Format 1 conversions.

## Installation

Add `midi_oxide` to your `Cargo.toml`:

```toml
[dependencies]
midi_oxide = "0.1"
```

## Quick Start

### Reading and inspecting a MIDI file

```rust
use midi_oxide::MidiFile;

fn main() -> midi_oxide::Result<()> {
    let midi = MidiFile::from_file("song.mid")?;
    println!(
        "Format: {:?}, tracks: {}, duration: {:.2}s",
        midi.header.format,
        midi.num_tracks(),
        midi.duration_seconds()
    );

    for (i, track) in midi.tracks.iter().enumerate() {
        let notes = track.extract_notes();
        println!("Track {i}: {} events, {} notes", track.events.len(), notes.len());
    }
    Ok(())
}
```

### Composing and writing a MIDI file

```rust
use midi_oxide::{
    gm, pitch, BeatGrid, Chord, Format, MidiFile, Scale, TimeDivision, TrackBuilder,
};

fn main() -> midi_oxide::Result<()> {
    let ppqn = 480;
    let grid = BeatGrid::new(ppqn);

    let mut melody = TrackBuilder::new();
    melody
        .name("Piano")
        .tempo(120.0)?
        .time_signature(4, 4)?
        .program(gm::program::ACOUSTIC_GRAND_PIANO)
        .velocity(96);

    // Walk up a C major scale in eighth notes
    for note in Scale::Major.notes(pitch::parse("C4")?, 1) {
        melody.note(note, grid.eighth());
    }

    // Finish on a C major chord
    melody.chord(&Chord::Major.notes(pitch::MIDDLE_C), grid.half());

    let mut midi = MidiFile::new(Format::SingleTrack, TimeDivision::TicksPerQuarterNote(ppqn));
    midi.add_track(melody.build());
    midi.to_file("scale.mid")?;
    Ok(())
}
```

### Transforming MIDI files

```rust
use midi_oxide::MidiFile;

fn main() -> midi_oxide::Result<()> {
    let mut midi = MidiFile::from_file("input.mid")?;

    // Transpose up 2 semitones (automatically skips General MIDI drum channel 9)
    midi.transpose(2);

    // Quantize to a 16th-note grid if metrical time division
    if let Some(grid) = midi.header.time_division.beat_grid() {
        midi.quantize(grid.sixteenth());
    }

    // Convert multi-track Format 1 -> single-track Format 0
    let merged = midi.to_format_0();
    merged.to_file("output.mid")?;
    Ok(())
}
```

## License

Licensed under either of:

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or <http://opensource.org/licenses/MIT>)

at your option.
