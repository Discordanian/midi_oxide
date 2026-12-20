use std::path::PathBuf;
use std::time::Duration;

use midi_oxide::{
    gm, pitch, BeatGrid, Chord, Format, MetaEvent, MidiError, MidiFile, MidiMessage, MidiTrack,
    Note, NoteOn, PitchClass, Scale, TempoMap, TimeDivision, TrackBuilder,
};

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

#[test]
fn pitch_parsing_formatting_and_frequencies() {
    assert_eq!(pitch::parse("C-1").unwrap(), 0);
    assert_eq!(pitch::parse("C4").unwrap(), 60);
    assert_eq!(pitch::parse("A4").unwrap(), 69);
    assert_eq!(pitch::parse("G9").unwrap(), 127);
    assert_eq!(pitch::parse("c#4").unwrap(), 61);
    assert_eq!(pitch::parse("Db4").unwrap(), 61);
    assert_eq!(pitch::parse("C♯4").unwrap(), 61);
    assert_eq!(pitch::parse("B♭3").unwrap(), 58);

    assert_eq!(PitchClass::C.in_octave(4).unwrap(), 60);
    assert_eq!(PitchClass::A.in_octave(4).unwrap(), 69);
    assert!(PitchClass::Gs.in_octave(9).is_err());

    assert_eq!(pitch::to_name(60).unwrap(), "C4");
    assert_eq!(pitch::to_name(61).unwrap(), "C#4");
    assert_eq!(pitch::to_flat_name(61).unwrap(), "Db4");
    assert_eq!(pitch::to_name(0).unwrap(), "C-1");
    assert_eq!(pitch::to_name(127).unwrap(), "G9");
    assert!(pitch::to_name(128).is_err());

    assert!((pitch::to_freq_hz(69).unwrap() - 440.0).abs() < 1e-9);
    assert!((pitch::to_freq_hz(57).unwrap() - 220.0).abs() < 1e-9);
    assert_eq!(pitch::from_freq_hz(440.0).unwrap(), 69);
    assert_eq!(pitch::from_freq_hz(261.63).unwrap(), 60);
    assert!(matches!(
        pitch::from_freq_hz(-10.0),
        Err(MidiError::InvalidFormat(_))
    ));
}

#[test]
fn scales_and_chords() {
    assert_eq!(
        Scale::Major.notes(pitch::MIDDLE_C, 1),
        vec![60, 62, 64, 65, 67, 69, 71, 72]
    );
    assert_eq!(
        Scale::PentatonicMinor.notes(69, 1),
        vec![69, 72, 74, 76, 79, 81]
    );
    // Clamps cleanly at MIDI max note 127.
    assert_eq!(Scale::Major.notes(120, 2), vec![120, 122, 124, 125, 127]);

    assert_eq!(Chord::Major.notes(60), vec![60, 64, 67]);
    assert_eq!(Chord::Minor7.notes(60), vec![60, 63, 67, 70]);
    assert_eq!(Chord::Major.inversion(60, 1), vec![64, 67, 72]);
    assert_eq!(Chord::Major.inversion(60, 2), vec![67, 72, 76]);
}

#[test]
fn general_midi_constants_and_lookup() {
    assert_eq!(gm::DRUM_CHANNEL, 9);
    assert_eq!(
        gm::program::name(gm::program::ACOUSTIC_GRAND_PIANO),
        Some("Acoustic Grand Piano")
    );
    assert_eq!(gm::program::name(gm::program::GUNSHOT), Some("Gunshot"));
    assert_eq!(gm::program::name(128), None);

    assert_eq!(gm::cc::SUSTAIN, 64);
    assert_eq!(gm::cc::VOLUME, 7);

    assert_eq!(
        gm::drum::name(gm::drum::ACOUSTIC_SNARE),
        Some("Acoustic Snare")
    );
    assert_eq!(gm::drum::name(34), None);
    assert_eq!(gm::drum::name(82), None);
}

#[test]
fn beat_grid_and_tempo_map_conversions() {
    let grid = TimeDivision::TicksPerQuarterNote(480)
        .beat_grid()
        .expect("PPQN should produce BeatGrid");
    assert_eq!(grid.whole(), 1920);
    assert_eq!(grid.half(), 960);
    assert_eq!(grid.quarter(), 480);
    assert_eq!(grid.eighth(), 240);
    assert_eq!(grid.sixteenth(), 120);
    assert_eq!(grid.thirty_second(), 60);
    assert_eq!(BeatGrid::dotted(grid.quarter()), 720);
    assert_eq!(BeatGrid::triplet(grid.quarter()), 320);
    assert_eq!(grid.beats(2.5), 1200);

    // Tempo change mid-piece: 120 BPM for 2 beats (1.0s), then 60 BPM for 2 beats (2.0s) = 3.0s total.
    let mut builder = TrackBuilder::new();
    builder
        .tempo(120.0)
        .unwrap()
        .note(60, grid.half()) // 0..960 = 1.0s
        .tempo(60.0)
        .unwrap()
        .note(62, grid.half()); // 960..1920 = +2.0s

    let mut midi = MidiFile::new(Format::SingleTrack, TimeDivision::TicksPerQuarterNote(480));
    midi.add_track(builder.build());

    let map = midi.tempo_map();
    assert_eq!(map.changes().len(), 2);
    assert!((map.bpm_at(0) - 120.0).abs() < 1e-6);
    assert!((map.bpm_at(960) - 60.0).abs() < 1e-6);
    assert!((map.tick_to_seconds(480) - 0.5).abs() < 1e-9);
    assert!((map.tick_to_seconds(960) - 1.0).abs() < 1e-9);
    assert!((map.tick_to_seconds(1440) - 2.0).abs() < 1e-9);
    assert!((map.tick_to_seconds(1920) - 3.0).abs() < 1e-9);
    assert_eq!(map.tick_to_duration(960), Duration::from_secs(1));
    assert_eq!(map.seconds_to_tick(0.5), 480);
    assert_eq!(map.seconds_to_tick(1.0), 960);
    assert_eq!(map.seconds_to_tick(2.0), 1440);
    assert_eq!(map.seconds_to_tick(3.0), 1920);
    assert!((midi.duration_seconds() - 3.0).abs() < 1e-9);

    let constant = TempoMap::constant_bpm(480, 120.0).unwrap();
    assert!((constant.tick_to_seconds(960) - 1.0).abs() < 1e-9);
}

#[test]
fn track_builder_and_note_extraction_roundtrip() {
    let grid = BeatGrid::new(480);
    let mut builder = TrackBuilder::new();
    builder
        .name("Lead")
        .tempo(120.0)
        .unwrap()
        .time_signature(4, 4)
        .unwrap()
        .key_signature(0, false)
        .program(gm::program::ELECTRIC_PIANO_1)
        .velocity(90)
        .note(60, grid.quarter())
        .note(60, grid.quarter()) // repeated pitch tests NoteOff-before-NoteOn ordering
        .rest(grid.quarter())
        .chord(&Chord::Major.notes(60), grid.quarter());

    // Add a bass note overlapping everything via absolute placement.
    builder.channel(1).note_at(0, 36, 110, grid.whole());

    let track = builder.build();
    assert!(track.has_end_of_track());

    let notes = track.extract_notes();
    assert_eq!(notes.len(), 6);
    assert_eq!(notes[0], Note::new(0, 60, 90, 0, 480));
    assert_eq!(notes[1], Note::new(1, 36, 110, 0, 1920));
    assert_eq!(notes[2], Note::new(0, 60, 90, 480, 480));
    assert_eq!(notes[3], Note::new(0, 60, 90, 1440, 480));
    assert_eq!(notes[4], Note::new(0, 64, 90, 1440, 480));
    assert_eq!(notes[5], Note::new(0, 67, 90, 1440, 480));

    // Rebuilding from extracted notes should yield identical notes.
    let rebuilt = MidiTrack::from_notes(&notes);
    assert_eq!(rebuilt.extract_notes(), notes);

    // Serialize -> parse round-trip preserves everything.
    let mut midi = MidiFile::new(Format::SingleTrack, TimeDivision::TicksPerQuarterNote(480));
    midi.add_track(track);
    let bytes = midi.to_bytes().unwrap();
    let reparsed = MidiFile::from_bytes(&bytes).unwrap();
    assert_eq!(reparsed, midi);
}

#[test]
fn transpose_skips_drums_and_quantize_snaps_to_grid() {
    let mut builder = TrackBuilder::new();
    builder
        .channel(0)
        .note_at(13, 60, 100, 470) // near 0..480
        .channel(gm::DRUM_CHANNEL)
        .note_at(0, gm::drum::ACOUSTIC_SNARE, 110, 240);

    let mut track = builder.build();

    // Transpose +2 semitones: melodic channel shifts 60 -> 62, drum channel stays 38.
    track.transpose(2);
    let notes = track.extract_notes();
    let melodic = notes.iter().find(|n| n.channel == 0).unwrap();
    let drum = notes
        .iter()
        .find(|n| n.channel == gm::DRUM_CHANNEL)
        .unwrap();
    assert_eq!(melodic.note, 62);
    assert_eq!(drum.note, gm::drum::ACOUSTIC_SNARE);

    // Quantize to 240-tick grid: 13 -> 0, 483 -> 480.
    track.quantize(240);
    let q_notes = track.extract_notes();
    let q_melodic = q_notes.iter().find(|n| n.channel == 0).unwrap();
    assert_eq!(q_melodic.start_tick, 0);
    assert_eq!(q_melodic.duration_ticks, 480);

    // transpose_all also transposes channel 9.
    track.transpose_all(1);
    let all_notes = track.extract_notes();
    let shifted_drum = all_notes
        .iter()
        .find(|n| n.channel == gm::DRUM_CHANNEL)
        .unwrap();
    assert_eq!(shifted_drum.note, gm::drum::ACOUSTIC_SNARE + 1);
}

#[test]
fn format_0_and_format_1_conversions_preserve_musical_content() {
    // Load multi-track CC0 Format 1 file, merge to Format 0, verify serialized bytes parse & notes match.
    let original = MidiFile::from_file(fixture_path("frantic-boss-battle.mid")).unwrap();
    let original_notes: Vec<Note> = {
        let mut all: Vec<Note> = original
            .tracks
            .iter()
            .flat_map(MidiTrack::extract_notes)
            .collect();
        all.sort_by_key(|n| (n.start_tick, n.channel, n.note, n.duration_ticks));
        all
    };
    assert!(!original_notes.is_empty());

    let format0 = original.to_format_0();
    assert_eq!(format0.header.format, Format::SingleTrack);
    assert_eq!(format0.num_tracks(), 1);
    assert!((format0.duration_seconds() - original.duration_seconds()).abs() < 1e-6);

    let bytes = format0.to_bytes().unwrap();
    let reparsed_f0 = MidiFile::from_bytes(&bytes).unwrap();
    assert_eq!(reparsed_f0.tracks[0].extract_notes(), original_notes);

    // Split Format 0 back into Format 1 by channel.
    let format1 = reparsed_f0.to_format_1_by_channel();
    assert_eq!(format1.header.format, Format::MultiTrack);
    assert!(format1.num_tracks() > 2);

    // Track 0 holds only non-channel events.
    assert!(format1.tracks[0]
        .events
        .iter()
        .all(|e| e.message.channel().is_none()));

    // All notes across the split tracks still match the original notes.
    let mut split_notes: Vec<Note> = format1
        .tracks
        .iter()
        .flat_map(MidiTrack::extract_notes)
        .collect();
    split_notes.sort_by_key(|n| (n.start_tick, n.channel, n.note, n.duration_ticks));
    assert_eq!(split_notes, original_notes);
}

#[test]
fn public_domain_bach_timing_and_notes() {
    let bach = MidiFile::from_file(fixture_path("bach-sinfonia-bwv801.mid")).unwrap();
    let notes: Vec<Note> = bach
        .tracks
        .iter()
        .flat_map(MidiTrack::extract_notes)
        .collect();
    assert!(!notes.is_empty());
    assert!(bach.duration_seconds() > 10.0);
    assert!(bach.tracks.iter().all(|t| t
        .events
        .iter()
        .any(|e| matches!(e.message, MidiMessage::Meta(MetaEvent::EndOfTrack)))));
}

#[test]
fn track_inspection_and_builder_meta_helpers() {
    let mut lead_builder = TrackBuilder::new();
    lead_builder
        .name("Lead")
        .meta(MetaEvent::TrackName("Ignored Secondary Name".into()))
        .meta(MetaEvent::Marker("Intro".into()))
        .sequencer_specific(vec![0xDE, 0xAD, 0xBE, 0xEF])
        .note(60, 480)
        .meta(MetaEvent::Lyrics("la".into()));
    let lead = lead_builder.build();

    // name() returns the first MetaEvent::TrackName.
    assert_eq!(lead.name(), Some("Lead"));

    // meta_events() yields only MetaEvent payloads in order (excluding NoteOn/NoteOff).
    let metas: Vec<&MetaEvent> = lead.meta_events().collect();
    assert_eq!(
        metas,
        vec![
            &MetaEvent::TrackName("Lead".into()),
            &MetaEvent::TrackName("Ignored Secondary Name".into()),
            &MetaEvent::Marker("Intro".into()),
            &MetaEvent::SequencerSpecific(vec![0xDE, 0xAD, 0xBE, 0xEF]),
            &MetaEvent::Lyrics("la".into()),
            &MetaEvent::EndOfTrack,
        ]
    );

    let unnamed = TrackBuilder::new().build();
    assert_eq!(unnamed.name(), None);

    let mut midi = MidiFile::new(Format::MultiTrack, TimeDivision::TicksPerQuarterNote(480));
    midi.add_track(unnamed);
    midi.add_track(lead);

    assert!(midi.track_by_name("Lead").is_some());
    assert_eq!(midi.track_by_name("Lead").unwrap().name(), Some("Lead"));
    assert!(midi.track_by_name("Drums").is_none());
}

#[test]
fn track_builder_with_capacity_and_note_ons_iterator() {
    let mut builder = TrackBuilder::with_capacity(16);
    builder
        .name("Synth")
        .velocity(90)
        .note(60, 240)
        .rest(120)
        .channel(2)
        .note_vel(64, 110, 480)
        // Explicit velocity-0 NoteOn should NOT be yielded by note_ons().
        .event_at(
            840,
            MidiMessage::NoteOn {
                channel: 2,
                note: 64,
                velocity: 0,
            },
        );

    let track = builder.build();
    let note_ons: Vec<NoteOn> = track.note_ons().collect();
    assert_eq!(
        note_ons,
        vec![
            NoteOn {
                tick: 0,
                channel: 0,
                note: 60,
                velocity: 90,
            },
            NoteOn {
                tick: 360,
                channel: 2,
                note: 64,
                velocity: 110,
            },
        ]
    );

    // Cross-check against a real multi-track fixture: note_ons() should match extract_notes() count & starts.
    let bach = MidiFile::from_file(fixture_path("bach-sinfonia-bwv801.mid")).unwrap();
    for t in &bach.tracks {
        let mut from_note_ons: Vec<(u64, u8, u8, u8)> = t
            .note_ons()
            .map(|n| (n.tick, n.channel, n.note, n.velocity))
            .collect();
        from_note_ons.sort();

        let mut from_extract: Vec<(u64, u8, u8, u8)> = t
            .extract_notes()
            .into_iter()
            .map(|n| (n.start_tick, n.channel, n.note, n.velocity))
            .collect();
        from_extract.sort();

        assert_eq!(from_note_ons, from_extract);
    }
}
