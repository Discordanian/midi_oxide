use std::fs;
use std::path::PathBuf;

use midi_oxide::{
    Format, KeySignature, MetaEvent, MidiError, MidiEvent, MidiFile, MidiMessage, MidiTrack,
    SmpteOffset, TimeDivision, TimeSignature, WriteOptions,
};

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
}

fn fixture_path(name: &str) -> PathBuf {
    fixtures_dir().join(name)
}

#[test]
fn parse_and_roundtrip_all_cc0_and_public_domain_fixtures() {
    let mut midi_paths: Vec<PathBuf> = fs::read_dir(fixtures_dir())
        .expect("tests/fixtures directory should exist")
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.extension().and_then(|s| s.to_str()) == Some("mid"))
        .collect();
    midi_paths.sort();

    assert!(
        midi_paths.len() >= 8,
        "expected at least 8 verified CC0/PD fixture files, found {}",
        midi_paths.len()
    );

    for path in midi_paths {
        let label = path.file_name().unwrap().to_string_lossy().into_owned();
        let original =
            MidiFile::from_file(&path).unwrap_or_else(|e| panic!("failed to parse {label}: {e}"));

        assert!(original.num_tracks() > 0, "{label} should have tracks");
        for (i, track) in original.tracks.iter().enumerate() {
            assert!(
                track.has_end_of_track(),
                "{label} track {i} should end with EndOfTrack"
            );
        }

        // Round-trip without running status.
        let bytes = original
            .to_bytes()
            .unwrap_or_else(|e| panic!("failed to serialize {label}: {e}"));
        let reparsed = MidiFile::from_bytes(&bytes)
            .unwrap_or_else(|e| panic!("failed to reparse {label}: {e}"));
        assert_eq!(reparsed, original, "round-trip mismatch for {label}");

        // Round-trip with running status enabled.
        let compact = original
            .to_bytes_with_options(WriteOptions::new().running_status(true))
            .unwrap_or_else(|e| panic!("failed to compact-serialize {label}: {e}"));
        assert!(
            compact.len() <= bytes.len(),
            "{label}: running status output ({}) should not exceed explicit status ({})",
            compact.len(),
            bytes.len()
        );
        let reparsed_compact = MidiFile::from_bytes(&compact)
            .unwrap_or_else(|e| panic!("failed to reparse compact {label}: {e}"));
        assert_eq!(
            reparsed_compact, original,
            "compact round-trip mismatch for {label}"
        );
    }
}

#[test]
fn verify_specific_fixture_headers() {
    let sinfonia = MidiFile::from_file(fixture_path("bach-sinfonia-bwv801.mid"))
        .expect("should parse bach-sinfonia-bwv801.mid");
    assert_eq!(sinfonia.header.format, Format::MultiTrack);
    assert_eq!(sinfonia.num_tracks(), 3);
    assert_eq!(
        sinfonia.header.time_division,
        TimeDivision::TicksPerQuarterNote(384)
    );

    let prelude = MidiFile::from_file(fixture_path("bach-wtc1-prelude1-opening.mid"))
        .expect("should parse bach-wtc1-prelude1-opening.mid");
    assert_eq!(prelude.header.format, Format::MultiTrack);
    assert_eq!(prelude.num_tracks(), 2);
    assert_eq!(
        prelude.header.time_division,
        TimeDivision::TicksPerQuarterNote(256)
    );

    let sitar =
        MidiFile::from_file(fixture_path("sitar-jam.mid")).expect("should parse sitar-jam.mid");
    assert_eq!(sitar.header.format, Format::MultiTrack);
    assert_eq!(sitar.num_tracks(), 8);
    assert_eq!(
        sitar.header.time_division,
        TimeDivision::TicksPerQuarterNote(960)
    );
}

#[test]
fn roundtrip_all_message_and_meta_variants() {
    let mut midi = MidiFile::new(
        Format::SequentialTracks,
        TimeDivision::Smpte {
            frames_per_second: 25,
            ticks_per_frame: 40,
        },
    );

    let mut track = MidiTrack::new();
    track.push(0, MidiMessage::Meta(MetaEvent::SequenceNumber(None)));
    track.push(0, MidiMessage::Meta(MetaEvent::SequenceNumber(Some(42))));
    track.push(0, MidiMessage::Meta(MetaEvent::Text("hello".into())));
    track.push(0, MidiMessage::Meta(MetaEvent::Copyright("2026".into())));
    track.push(0, MidiMessage::Meta(MetaEvent::TrackName("All".into())));
    track.push(
        0,
        MidiMessage::Meta(MetaEvent::InstrumentName("Synth".into())),
    );
    track.push(0, MidiMessage::Meta(MetaEvent::Lyrics("la".into())));
    track.push(0, MidiMessage::Meta(MetaEvent::Marker("Chorus".into())));
    track.push(0, MidiMessage::Meta(MetaEvent::CuePoint("Drop".into())));
    track.push(
        0,
        MidiMessage::Meta(MetaEvent::ProgramName("Grand Piano".into())),
    );
    track.push(0, MidiMessage::Meta(MetaEvent::DeviceName("Port A".into())));
    track.push(0, MidiMessage::Meta(MetaEvent::ChannelPrefix(3)));
    track.push(0, MidiMessage::Meta(MetaEvent::MidiPort(1)));
    track.push(
        0,
        MidiMessage::Meta(MetaEvent::tempo_from_bpm(125.0).unwrap()),
    );
    track.push(
        0,
        MidiMessage::Meta(MetaEvent::SmpteOffset(SmpteOffset {
            hours: 0x21,
            minutes: 2,
            seconds: 3,
            frames: 4,
            fractional_frames: 5,
        })),
    );
    track.push(
        0,
        MidiMessage::Meta(MetaEvent::TimeSignature(TimeSignature::new(6, 8).unwrap())),
    );
    track.push(
        0,
        MidiMessage::Meta(MetaEvent::KeySignature(KeySignature {
            sharps_flats: -3,
            is_minor: true,
        })),
    );
    track.push(
        0,
        MidiMessage::Meta(MetaEvent::SequencerSpecific(vec![0x01, 0x02, 0x03])),
    );
    track.push(
        0,
        MidiMessage::Meta(MetaEvent::Unknown {
            meta_type: 0x60,
            data: vec![0xDE, 0xAD],
        }),
    );

    // Channel voice messages across channels & boundary values.
    track.push(
        10,
        MidiMessage::NoteOn {
            channel: 0,
            note: 60,
            velocity: 100,
        },
    );
    track.push(
        20,
        MidiMessage::NoteOn {
            channel: 0,
            note: 64,
            velocity: 0,
        },
    );
    track.push(
        30,
        MidiMessage::NoteOff {
            channel: 15,
            note: 127,
            velocity: 64,
        },
    );
    track.push(
        40,
        MidiMessage::PolyphonicKeyPressure {
            channel: 2,
            note: 60,
            pressure: 80,
        },
    );
    track.push(
        50,
        MidiMessage::ControlChange {
            channel: 4,
            controller: 64,
            value: 127,
        },
    );
    track.push(
        60,
        MidiMessage::ProgramChange {
            channel: 5,
            program: 12,
        },
    );
    track.push(
        70,
        MidiMessage::ChannelPressure {
            channel: 6,
            pressure: 90,
        },
    );
    track.push(
        80,
        MidiMessage::PitchBend {
            channel: 7,
            value: -8192,
        },
    );
    track.push(
        90,
        MidiMessage::PitchBend {
            channel: 7,
            value: 0,
        },
    );
    track.push(
        100,
        MidiMessage::PitchBend {
            channel: 7,
            value: 8191,
        },
    );

    // SysEx & Escape events.
    track.push(110, MidiMessage::SysEx(vec![0x7E, 0x7F, 0x09, 0x01, 0xF7]));
    track.push(120, MidiMessage::Escape(vec![0x01, 0x02, 0xF7]));
    track.push(240, MidiMessage::Meta(MetaEvent::EndOfTrack));

    midi.add_track(track);

    for running_status in [false, true] {
        let bytes = midi
            .to_bytes_with_options(WriteOptions::new().running_status(running_status))
            .expect("serialization should succeed");
        let parsed = MidiFile::from_bytes(&bytes).expect("deserialization should succeed");
        assert_eq!(
            parsed, midi,
            "mismatch with running_status={running_status}"
        );
    }
}

#[test]
fn auto_appends_end_of_track_by_default() {
    let mut midi = MidiFile::new(Format::SingleTrack, TimeDivision::TicksPerQuarterNote(480));
    let mut track = MidiTrack::new();
    track.push(
        0,
        MidiMessage::NoteOn {
            channel: 0,
            note: 60,
            velocity: 100,
        },
    );
    midi.add_track(track);

    let bytes = midi.to_bytes().unwrap();
    let parsed = MidiFile::from_bytes(&bytes).unwrap();
    assert_eq!(parsed.tracks[0].events.len(), 2);
    assert_eq!(
        parsed.tracks[0].events[1],
        MidiEvent::new(0, MidiMessage::Meta(MetaEvent::EndOfTrack))
    );
}

#[test]
fn skips_unknown_chunks_and_extended_header() {
    let mut raw = Vec::new();
    // MThd with length 8 (2 extra bytes beyond standard 6).
    raw.extend_from_slice(b"MThd");
    raw.extend_from_slice(&8u32.to_be_bytes());
    raw.extend_from_slice(&1u16.to_be_bytes()); // format 1
    raw.extend_from_slice(&1u16.to_be_bytes()); // 1 track
    raw.extend_from_slice(&480u16.to_be_bytes()); // 480 TPQN
    raw.extend_from_slice(&[0xAA, 0xBB]); // extra header bytes

    // Unknown chunk before the track.
    raw.extend_from_slice(b"JUNK");
    raw.extend_from_slice(&4u32.to_be_bytes());
    raw.extend_from_slice(&[1, 2, 3, 4]);

    // Valid MTrk chunk.
    raw.extend_from_slice(b"MTrk");
    raw.extend_from_slice(&4u32.to_be_bytes());
    raw.extend_from_slice(&[0x00, 0xFF, 0x2F, 0x00]);

    let parsed = MidiFile::from_bytes(&raw).expect("should skip extended header and unknown chunk");
    assert_eq!(parsed.header.format, Format::MultiTrack);
    assert_eq!(parsed.num_tracks(), 1);
    assert!(parsed.tracks[0].has_end_of_track());
}

#[test]
fn meta_event_cancels_running_status() {
    let mut raw = Vec::new();
    raw.extend_from_slice(b"MThd");
    raw.extend_from_slice(&6u32.to_be_bytes());
    raw.extend_from_slice(&0u16.to_be_bytes());
    raw.extend_from_slice(&1u16.to_be_bytes());
    raw.extend_from_slice(&96u16.to_be_bytes());

    // Track: NoteOn (sets running status 0x90), then Meta Text (cancels it), then bare data byte.
    let track_payload: &[u8] = &[
        0x00, 0x90, 0x3C, 0x40, // NoteOn ch 0
        0x00, 0xFF, 0x01, 0x01, b'x', // Meta Text
        0x00, 0x3C, 0x00, // Invalid: running status was cancelled by meta event
    ];
    raw.extend_from_slice(b"MTrk");
    raw.extend_from_slice(&(track_payload.len() as u32).to_be_bytes());
    raw.extend_from_slice(track_payload);

    assert!(matches!(
        MidiFile::from_bytes(&raw),
        Err(MidiError::InvalidFormat(_))
    ));
}

#[test]
fn writer_validates_field_ranges_and_format_constraints() {
    // Format 0 with 2 tracks should be rejected.
    let mut fmt0 = MidiFile::new(Format::SingleTrack, TimeDivision::TicksPerQuarterNote(480));
    fmt0.add_track(MidiTrack::new());
    fmt0.add_track(MidiTrack::new());
    assert!(matches!(fmt0.to_bytes(), Err(MidiError::InvalidFormat(_))));

    // Channel > 15.
    let mut bad_ch = MidiFile::new(Format::SingleTrack, TimeDivision::TicksPerQuarterNote(480));
    let mut t = MidiTrack::new();
    t.push(
        0,
        MidiMessage::NoteOn {
            channel: 16,
            note: 60,
            velocity: 100,
        },
    );
    bad_ch.add_track(t);
    assert!(matches!(
        bad_ch.to_bytes(),
        Err(MidiError::ValueOutOfRange {
            field: "channel",
            ..
        })
    ));

    // Note > 127.
    let mut bad_note = MidiFile::new(Format::SingleTrack, TimeDivision::TicksPerQuarterNote(480));
    let mut t = MidiTrack::new();
    t.push(
        0,
        MidiMessage::NoteOn {
            channel: 0,
            note: 128,
            velocity: 100,
        },
    );
    bad_note.add_track(t);
    assert!(matches!(
        bad_note.to_bytes(),
        Err(MidiError::ValueOutOfRange { field: "note", .. })
    ));

    // PitchBend out of range.
    let mut bad_bend = MidiFile::new(Format::SingleTrack, TimeDivision::TicksPerQuarterNote(480));
    let mut t = MidiTrack::new();
    t.push(
        0,
        MidiMessage::PitchBend {
            channel: 0,
            value: 8192,
        },
    );
    bad_bend.add_track(t);
    assert!(matches!(
        bad_bend.to_bytes(),
        Err(MidiError::ValueOutOfRange {
            field: "pitch_bend",
            ..
        })
    ));
}

#[test]
fn helper_methods_and_file_io_roundtrip() {
    let note_on = MidiMessage::NoteOn {
        channel: 2,
        note: 60,
        velocity: 90,
    };
    let note_on_zero = MidiMessage::NoteOn {
        channel: 2,
        note: 60,
        velocity: 0,
    };
    let note_off = MidiMessage::NoteOff {
        channel: 2,
        note: 60,
        velocity: 64,
    };

    assert_eq!(note_on.channel(), Some(2));
    assert!(note_on.is_note_on());
    assert!(!note_on.is_note_off());

    assert!(!note_on_zero.is_note_on());
    assert!(note_on_zero.is_note_off());

    assert!(!note_off.is_note_on());
    assert!(note_off.is_note_off());

    let ts = TimeSignature::new(3, 4).unwrap();
    assert_eq!(ts.denominator(), Some(4));
    assert!(TimeSignature::new(3, 3).is_err());

    let tempo = MetaEvent::tempo_from_bpm(120.0).unwrap();
    assert_eq!(tempo, MetaEvent::SetTempo(500_000));
    assert!((MetaEvent::bpm_from_tempo(500_000) - 120.0).abs() < 1e-9);

    // File I/O round-trip.
    let mut midi = MidiFile::new(Format::SingleTrack, TimeDivision::TicksPerQuarterNote(480));
    let mut track = MidiTrack::new();
    track.push(0, note_on);
    track.push(480, note_off);
    track.push(0, MidiMessage::Meta(MetaEvent::EndOfTrack));
    midi.add_track(track);

    let tmp_path = std::env::temp_dir().join("midi_oxide_roundtrip_test.mid");
    midi.to_file(&tmp_path).expect("should write MIDI file");
    let loaded = MidiFile::from_file(&tmp_path).expect("should read written MIDI file");
    let _ = std::fs::remove_file(&tmp_path);

    assert_eq!(loaded, midi);
}

#[test]
fn truncated_input_returns_unexpected_eof() {
    let truncated = b"MThd\x00\x00\x00\x06\x00\x00";
    assert!(matches!(
        MidiFile::from_bytes(truncated),
        Err(MidiError::UnexpectedEof(_))
    ));
}

#[test]
fn note_off_as_note_on_zero_and_running_status_compression() {
    let mut midi = MidiFile::new(Format::SingleTrack, TimeDivision::TicksPerQuarterNote(480));
    let mut track = MidiTrack::with_capacity(10);
    assert!(track.events.capacity() >= 10);

    // Three zero-velocity NoteOff notes + one non-zero release velocity NoteOff.
    for note in [60, 62, 64] {
        track.push(
            0,
            MidiMessage::NoteOn {
                channel: 0,
                note,
                velocity: 100,
            },
        );
        track.push(
            240,
            MidiMessage::NoteOff {
                channel: 0,
                note,
                velocity: 0,
            },
        );
    }
    track.push(
        0,
        MidiMessage::NoteOn {
            channel: 0,
            note: 67,
            velocity: 100,
        },
    );
    track.push(
        240,
        MidiMessage::NoteOff {
            channel: 0,
            note: 67,
            velocity: 64,
        },
    );
    track.push(0, MidiMessage::Meta(MetaEvent::EndOfTrack));
    midi.add_track(track);

    // running_status alone remains strictly lossless (keeps NoteOff { velocity: 0 }).
    let rs_only = midi
        .to_bytes_with_options(WriteOptions::new().running_status(true))
        .unwrap();
    assert_eq!(MidiFile::from_bytes(&rs_only).unwrap(), midi);

    // Enabling note_off_as_note_on_zero rewrites only velocity-0 NoteOffs as NoteOn(0),
    // unlocking full running-status compression while preserving non-zero release velocity.
    let rs_plus_rewrite = midi
        .to_bytes_with_options(
            WriteOptions::new()
                .running_status(true)
                .note_off_as_note_on_zero(true),
        )
        .unwrap();
    assert!(
        rs_plus_rewrite.len() < rs_only.len(),
        "expected smaller output with note_off_as_note_on_zero ({}) < running_status only ({})",
        rs_plus_rewrite.len(),
        rs_only.len()
    );

    let reparsed = MidiFile::from_bytes(&rs_plus_rewrite).unwrap();
    let events = &reparsed.tracks[0].events;
    // The first three note-offs became NoteOn { velocity: 0 }.
    assert!(matches!(
        events[1].message,
        MidiMessage::NoteOn {
            channel: 0,
            note: 60,
            velocity: 0
        }
    ));
    assert!(matches!(
        events[3].message,
        MidiMessage::NoteOn {
            channel: 0,
            note: 62,
            velocity: 0
        }
    ));
    assert!(matches!(
        events[5].message,
        MidiMessage::NoteOn {
            channel: 0,
            note: 64,
            velocity: 0
        }
    ));
    // Non-zero release velocity NoteOff is preserved losslessly as NoteOff.
    assert!(matches!(
        events[7].message,
        MidiMessage::NoteOff {
            channel: 0,
            note: 67,
            velocity: 64
        }
    ));
    // Musical note extraction is completely identical.
    assert_eq!(
        reparsed.tracks[0].extract_notes(),
        midi.tracks[0].extract_notes()
    );
}

#[test]
fn streaming_writer_validates_before_output_and_preallocates_large_payloads() {
    // 1. Validation happens during the dry pass before writing any bytes.
    let mut invalid = MidiFile::new(Format::MultiTrack, TimeDivision::TicksPerQuarterNote(480));
    let mut ok_track = MidiTrack::new();
    ok_track.push(0, MidiMessage::Meta(MetaEvent::EndOfTrack));
    invalid.add_track(ok_track);

    let mut bad_track = MidiTrack::new();
    bad_track.push(
        0,
        MidiMessage::NoteOn {
            channel: 16,
            note: 60,
            velocity: 100,
        },
    );
    invalid.add_track(bad_track);

    let mut out = Vec::new();
    assert!(matches!(
        invalid.write(&mut out),
        Err(MidiError::ValueOutOfRange {
            field: "channel",
            ..
        })
    ));
    assert!(
        out.is_empty(),
        "writer should emit 0 bytes when validation fails in dry pass"
    );

    // 2. Large SequencerSpecific payload round-trips with exact single-allocation Vec capacity.
    assert_eq!(midi_oxide::MAX_VLQ, 0x0FFF_FFFF);
    let payload: Vec<u8> = (0..262_144u32).map(|i| (i & 0xFF) as u8).collect();
    let mut big = MidiFile::new(Format::SingleTrack, TimeDivision::TicksPerQuarterNote(480));
    let mut track = MidiTrack::with_capacity(2);
    track.push(
        0,
        MidiMessage::Meta(MetaEvent::SequencerSpecific(payload.clone())),
    );
    track.push(0, MidiMessage::Meta(MetaEvent::EndOfTrack));
    big.add_track(track);

    let bytes = big.to_bytes().unwrap();
    assert_eq!(bytes.capacity(), bytes.len());
    let reparsed = MidiFile::from_bytes(&bytes).unwrap();
    assert_eq!(reparsed, big);
}

#[test]
fn streaming_reader_drains_trailing_bytes_and_rejects_truncated_tracks() {
    // Track 0 has EndOfTrack + 4 trailing padding bytes; Track 1 follows immediately.
    let mut raw = Vec::new();
    raw.extend_from_slice(b"MThd");
    raw.extend_from_slice(&6u32.to_be_bytes());
    raw.extend_from_slice(&1u16.to_be_bytes()); // Format 1
    raw.extend_from_slice(&2u16.to_be_bytes()); // 2 tracks
    raw.extend_from_slice(&480u16.to_be_bytes());

    let track0_payload: &[u8] = &[
        0x00, 0x90, 0x3C, 0x64, // NoteOn C4
        0x00, 0xFF, 0x2F, 0x00, // EndOfTrack
        0xDE, 0xAD, 0xBE, 0xEF, // 4 trailing bytes after EndOfTrack
    ];
    raw.extend_from_slice(b"MTrk");
    raw.extend_from_slice(&(track0_payload.len() as u32).to_be_bytes());
    raw.extend_from_slice(track0_payload);

    let track1_payload: &[u8] = &[
        0x00, 0x91, 0x40, 0x50, // NoteOn E4 ch 1
        0x00, 0xFF, 0x2F, 0x00, // EndOfTrack
    ];
    raw.extend_from_slice(b"MTrk");
    raw.extend_from_slice(&(track1_payload.len() as u32).to_be_bytes());
    raw.extend_from_slice(track1_payload);

    let parsed = MidiFile::from_bytes(&raw).expect("should drain trailing bytes and parse track 1");
    assert_eq!(parsed.num_tracks(), 2);
    assert_eq!(parsed.tracks[0].events.len(), 2);
    assert_eq!(parsed.tracks[1].events.len(), 2);
    assert!(matches!(
        parsed.tracks[1].events[0].message,
        MidiMessage::NoteOn {
            channel: 1,
            note: 0x40,
            velocity: 0x50
        }
    ));

    // Truncated trailing bytes should fail with UnexpectedEof.
    let truncated_trailing = &raw[..14 + 8 + 10]; // stops 2 bytes into trailing padding
    assert!(matches!(
        MidiFile::from_bytes(truncated_trailing),
        Err(MidiError::UnexpectedEof("MTrk trailing bytes"))
    ));

    // Malformed huge MTrk length on tiny input fails immediately without OOM.
    let mut huge_len = Vec::new();
    huge_len.extend_from_slice(b"MThd");
    huge_len.extend_from_slice(&6u32.to_be_bytes());
    huge_len.extend_from_slice(&0u16.to_be_bytes());
    huge_len.extend_from_slice(&1u16.to_be_bytes());
    huge_len.extend_from_slice(&480u16.to_be_bytes());
    huge_len.extend_from_slice(b"MTrk");
    huge_len.extend_from_slice(&u32::MAX.to_be_bytes());
    huge_len.extend_from_slice(&[0x00, 0x90, 0x3C, 0x64]); // truncated stream
    assert!(matches!(
        MidiFile::from_bytes(&huge_len),
        Err(MidiError::UnexpectedEof(_))
    ));
}

#[test]
fn to_file_with_options_and_serialized_len() {
    let mut midi = MidiFile::new(Format::SingleTrack, TimeDivision::TicksPerQuarterNote(480));
    let mut track = MidiTrack::new();
    for note in [60, 64, 67] {
        track.push(
            0,
            MidiMessage::NoteOn {
                channel: 0,
                note,
                velocity: 100,
            },
        );
        track.push(
            240,
            MidiMessage::NoteOff {
                channel: 0,
                note,
                velocity: 0,
            },
        );
    }
    midi.add_track(track);

    let option_sets = [
        WriteOptions::default(),
        WriteOptions::new().running_status(true),
        WriteOptions::new()
            .running_status(true)
            .note_off_as_note_on_zero(true),
        WriteOptions::new().auto_end_of_track(false),
    ];

    for opts in option_sets {
        let expected_len = midi.serialized_len(opts).unwrap();
        let bytes = midi.to_bytes_with_options(opts).unwrap();
        assert_eq!(expected_len, bytes.len() as u64);
    }

    let compact_opts = WriteOptions::new()
        .running_status(true)
        .note_off_as_note_on_zero(true);
    let tmp_path = std::env::temp_dir().join("midi_oxide_options_test.mid");
    midi.to_file_with_options(&tmp_path, compact_opts)
        .expect("to_file_with_options should succeed");

    let file_len = fs::metadata(&tmp_path).unwrap().len();
    assert_eq!(file_len, midi.serialized_len(compact_opts).unwrap());

    let loaded = MidiFile::from_file(&tmp_path).unwrap();
    let _ = fs::remove_file(&tmp_path);
    assert_eq!(
        loaded.tracks[0].extract_notes(),
        midi.tracks[0].extract_notes()
    );

    // Invalid MidiFile fails validation before creating/touching the output file.
    let mut invalid = MidiFile::new(Format::SingleTrack, TimeDivision::TicksPerQuarterNote(480));
    let mut bad_track = MidiTrack::new();
    bad_track.push(
        0,
        MidiMessage::NoteOn {
            channel: 16,
            note: 60,
            velocity: 100,
        },
    );
    invalid.add_track(bad_track);

    let never_created = std::env::temp_dir().join("midi_oxide_should_not_exist.mid");
    let _ = fs::remove_file(&never_created);
    assert!(invalid
        .to_file_with_options(&never_created, WriteOptions::default())
        .is_err());
    assert!(!never_created.exists());
}
