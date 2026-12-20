# Changelog

This project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.1] - 2026-12-19

### Added
- `MidiFile::to_file_with_options(path, options)` to serialize directly to a file with custom `WriteOptions`, validating before creating or truncating the output file.
- `MidiFile::serialized_len(options)` returning the exact serialized byte count (`u64`) without allocating or writing output.
- `TrackBuilder::with_capacity(usize)` for pre-allocating scheduled event storage.
- `NoteOn` struct (re-exported at the crate root) and `MidiTrack::note_ons(&self)` zero-allocation iterator yielding active note-on events (`velocity > 0`) paired with cumulative absolute ticks.

### Changed
- `MidiFile::read` now streams `MTrk` chunks directly through a bounded `Read::take` adapter (draining any trailing bytes after `EndOfTrack`), eliminating intermediate full-track byte buffering and halving peak memory when reading tracks with large payloads.
- Included `CHANGELOG.md` in the published `.crate` archive.

## [0.2.0] - 2026-12-19

### Added
- `WriteOptions::note_off_as_note_on_zero` (default `false`) to optionally serialize zero-velocity `MidiMessage::NoteOff` events as zero-velocity `MidiMessage::NoteOn` (`0x9n`) for better running-status compression while preserving non-zero release velocities as `0x8n`.
- `MidiTrack::with_capacity(usize)` for pre-allocating track event storage.
- `MidiTrack::meta_events(&self)` iterator over all `MetaEvent` items in a track.
- `MidiTrack::name(&self)` returning the first `MetaEvent::TrackName` in a track.
- `MidiFile::track_by_name(&self, name: &str)` to look up a track by name.
- `TrackBuilder::meta(MetaEvent)` and `TrackBuilder::sequencer_specific(impl Into<Vec<u8>>)` cursor methods.
- Crate-root re-export of `MAX_VLQ` (`0x0FFF_FFFF`) alongside payload-limit documentation on `MidiMessage::SysEx`, `MidiMessage::Escape`, `MetaEvent::SequencerSpecific`, and `MetaEvent::Unknown`.

### Changed
- **Breaking:** Added public field `note_off_as_note_on_zero: bool` to `WriteOptions` (affects struct-literal construction; `WriteOptions::new()` builder usage is unchanged).
- `MidiFile::write_with_options` now performs a zero-allocation validation and length-measurement pass before streaming each `MTrk` chunk directly to `W: Write`, eliminating intermediate per-track `Vec<u8>` buffers and ensuring no partial output is written on validation errors.
- `MidiFile::to_bytes` and `MidiFile::to_bytes_with_options` now pre-allocate the exact final buffer size in a single allocation.

## [0.1.1] - 2026-11-29

### Added
- Bundled 8 verified CC0 1.0 / Public Domain MIDI test fixtures in `tests/fixtures/` with provenance documentation in `tests/fixtures/README.md`.
- Directory-sweeping corpus round-trip test validating all fixtures with and without running status.

### Changed
- Updated `Cargo.toml` `include` list to ship `tests/` and verified `tests/fixtures/` in the published `.crate` archive so `cargo test` runs self-contained with zero packaging warnings.
- Removed legacy `samples/` directory from the repository.

## [0.1.0] - 2026-11-29

### Added
- Initial zero-dependency release of `midi_oxide` (dual-licensed `MIT OR Apache-2.0`).
- Full Standard MIDI File (SMF 1.0) Format 0 (`SingleTrack`), Format 1 (`MultiTrack`), and Format 2 (`SequentialTracks`) reader and writer with PPQN and SMPTE time divisions, running status, VLQ codec, SysEx/Escape events, and standard + unknown meta events.
- Pitch & music theory helpers (`pitch`: `PitchClass`, note name parsing/formatting, Hz conversion, `Scale`, `Chord` and inversions).
- General MIDI Level 1 constants (`gm`: all 128 programs, common CC numbers, and drum map).
- Timing utilities (`BeatGrid`, multi-tempo `TempoMap`, ticks ↔ seconds/duration conversion).
- High-level `Note` extraction/encoding and ergonomic `TrackBuilder` (sequential cursor and absolute-tick placement).
- Track and file transforms (`transpose`, `transpose_all`, `quantize`, `to_format_0`, `to_format_1_by_channel`).

[Unreleased]: https://github.com/Discordanian/midi_oxide/compare/v0.2.1...HEAD
[0.2.1]: https://github.com/Discordanian/midi_oxide/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/Discordanian/midi_oxide/compare/v0.1.1...v0.2.0
[0.1.1]: https://github.com/Discordanian/midi_oxide/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/Discordanian/midi_oxide/releases/tag/v0.1.0
