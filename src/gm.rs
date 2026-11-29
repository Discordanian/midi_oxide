//! General MIDI Level 1 (GM1) constants: instrument programs, control changes, and drum map.

/// Standard General MIDI percussion channel (`9`, zero-indexed — "Channel 10" in 1-based DAW UI).
pub const DRUM_CHANNEL: u8 = 9;

/// General MIDI Level 1 instrument program numbers (`0..=127`).
#[allow(missing_docs)]
pub mod program {
    // Piano (0..=7)
    pub const ACOUSTIC_GRAND_PIANO: u8 = 0;
    pub const BRIGHT_ACOUSTIC_PIANO: u8 = 1;
    pub const ELECTRIC_GRAND_PIANO: u8 = 2;
    pub const HONKY_TONK_PIANO: u8 = 3;
    pub const ELECTRIC_PIANO_1: u8 = 4;
    pub const ELECTRIC_PIANO_2: u8 = 5;
    pub const HARPSICHORD: u8 = 6;
    pub const CLAVI: u8 = 7;

    // Chromatic Percussion (8..=15)
    pub const CELESTA: u8 = 8;
    pub const GLOCKENSPIEL: u8 = 9;
    pub const MUSIC_BOX: u8 = 10;
    pub const VIBRAPHONE: u8 = 11;
    pub const MARIMBA: u8 = 12;
    pub const XYLOPHONE: u8 = 13;
    pub const TUBULAR_BELLS: u8 = 14;
    pub const DULCIMER: u8 = 15;

    // Organ (16..=23)
    pub const DRAWBAR_ORGAN: u8 = 16;
    pub const PERCUSSIVE_ORGAN: u8 = 17;
    pub const ROCK_ORGAN: u8 = 18;
    pub const CHURCH_ORGAN: u8 = 19;
    pub const REED_ORGAN: u8 = 20;
    pub const ACCORDION: u8 = 21;
    pub const HARMONICA: u8 = 22;
    pub const TANGO_ACCORDION: u8 = 23;

    // Guitar (24..=31)
    pub const ACOUSTIC_GUITAR_NYLON: u8 = 24;
    pub const ACOUSTIC_GUITAR_STEEL: u8 = 25;
    pub const ELECTRIC_GUITAR_JAZZ: u8 = 26;
    pub const ELECTRIC_GUITAR_CLEAN: u8 = 27;
    pub const ELECTRIC_GUITAR_MUTED: u8 = 28;
    pub const OVERDRIVEN_GUITAR: u8 = 29;
    pub const DISTORTION_GUITAR: u8 = 30;
    pub const GUITAR_HARMONICS: u8 = 31;

    // Bass (32..=39)
    pub const ACOUSTIC_BASS: u8 = 32;
    pub const ELECTRIC_BASS_FINGER: u8 = 33;
    pub const ELECTRIC_BASS_PICK: u8 = 34;
    pub const FRETLESS_BASS: u8 = 35;
    pub const SLAP_BASS_1: u8 = 36;
    pub const SLAP_BASS_2: u8 = 37;
    pub const SYNTH_BASS_1: u8 = 38;
    pub const SYNTH_BASS_2: u8 = 39;

    // Strings (40..=47)
    pub const VIOLIN: u8 = 40;
    pub const VIOLA: u8 = 41;
    pub const CELLO: u8 = 42;
    pub const CONTRABASS: u8 = 43;
    pub const TREMOLO_STRINGS: u8 = 44;
    pub const PIZZICATO_STRINGS: u8 = 45;
    pub const ORCHESTRAL_HARP: u8 = 46;
    pub const TIMPANI: u8 = 47;

    // Ensemble (48..=55)
    pub const STRING_ENSEMBLE_1: u8 = 48;
    pub const STRING_ENSEMBLE_2: u8 = 49;
    pub const SYNTH_STRINGS_1: u8 = 50;
    pub const SYNTH_STRINGS_2: u8 = 51;
    pub const CHOIR_AAHS: u8 = 52;
    pub const VOICE_OOHS: u8 = 53;
    pub const SYNTH_VOICE: u8 = 54;
    pub const ORCHESTRA_HIT: u8 = 55;

    // Brass (56..=63)
    pub const TRUMPET: u8 = 56;
    pub const TROMBONE: u8 = 57;
    pub const TUBA: u8 = 58;
    pub const MUTED_TRUMPET: u8 = 59;
    pub const FRENCH_HORN: u8 = 60;
    pub const BRASS_SECTION: u8 = 61;
    pub const SYNTH_BRASS_1: u8 = 62;
    pub const SYNTH_BRASS_2: u8 = 63;

    // Reed (64..=71)
    pub const SOPRANO_SAX: u8 = 64;
    pub const ALTO_SAX: u8 = 65;
    pub const TENOR_SAX: u8 = 66;
    pub const BARITONE_SAX: u8 = 67;
    pub const OBOE: u8 = 68;
    pub const ENGLISH_HORN: u8 = 69;
    pub const BASSOON: u8 = 70;
    pub const CLARINET: u8 = 71;

    // Pipe (72..=79)
    pub const PICCOLO: u8 = 72;
    pub const FLUTE: u8 = 73;
    pub const RECORDER: u8 = 74;
    pub const PAN_FLUTE: u8 = 75;
    pub const BLOWN_BOTTLE: u8 = 76;
    pub const SHAKUHACHI: u8 = 77;
    pub const WHISTLE: u8 = 78;
    pub const OCARINA: u8 = 79;

    // Synth Lead (80..=87)
    pub const LEAD_1_SQUARE: u8 = 80;
    pub const LEAD_2_SAWTOOTH: u8 = 81;
    pub const LEAD_3_CALLIOPE: u8 = 82;
    pub const LEAD_4_CHIFF: u8 = 83;
    pub const LEAD_5_CHARANG: u8 = 84;
    pub const LEAD_6_VOICE: u8 = 85;
    pub const LEAD_7_FIFTHS: u8 = 86;
    pub const LEAD_8_BASS_AND_LEAD: u8 = 87;

    // Synth Pad (88..=95)
    pub const PAD_1_NEW_AGE: u8 = 88;
    pub const PAD_2_WARM: u8 = 89;
    pub const PAD_3_POLYSYNTH: u8 = 90;
    pub const PAD_4_CHOIR: u8 = 91;
    pub const PAD_5_BOWED: u8 = 92;
    pub const PAD_6_METALLIC: u8 = 93;
    pub const PAD_7_HALO: u8 = 94;
    pub const PAD_8_SWEEP: u8 = 95;

    // Synth Effects (96..=103)
    pub const FX_1_RAIN: u8 = 96;
    pub const FX_2_SOUNDTRACK: u8 = 97;
    pub const FX_3_CRYSTAL: u8 = 98;
    pub const FX_4_ATMOSPHERE: u8 = 99;
    pub const FX_5_BRIGHTNESS: u8 = 100;
    pub const FX_6_GOBLINS: u8 = 101;
    pub const FX_7_ECHOES: u8 = 102;
    pub const FX_8_SCI_FI: u8 = 103;

    // Ethnic (104..=111)
    pub const SITAR: u8 = 104;
    pub const BANJO: u8 = 105;
    pub const SHAMISEN: u8 = 106;
    pub const KOTO: u8 = 107;
    pub const KALIMBA: u8 = 108;
    pub const BAGPIPE: u8 = 109;
    pub const FIDDLE: u8 = 110;
    pub const SHANAI: u8 = 111;

    // Percussive (112..=119)
    pub const TINKLE_BELL: u8 = 112;
    pub const AGOGO: u8 = 113;
    pub const STEEL_DRUMS: u8 = 114;
    pub const WOODBLOCK: u8 = 115;
    pub const TAIKO_DRUM: u8 = 116;
    pub const MELODIC_TOM: u8 = 117;
    pub const SYNTH_DRUM: u8 = 118;
    pub const REVERSE_CYMBAL: u8 = 119;

    // Sound Effects (120..=127)
    pub const GUITAR_FRET_NOISE: u8 = 120;
    pub const BREATH_NOISE: u8 = 121;
    pub const SEASHORE: u8 = 122;
    pub const BIRD_TWEET: u8 = 123;
    pub const TELEPHONE_RING: u8 = 124;
    pub const HELICOPTER: u8 = 125;
    pub const APPLAUSE: u8 = 126;
    pub const GUNSHOT: u8 = 127;

    /// Display names for all 128 General MIDI Level 1 instrument programs.
    pub const NAMES: [&str; 128] = [
        "Acoustic Grand Piano",
        "Bright Acoustic Piano",
        "Electric Grand Piano",
        "Honky-tonk Piano",
        "Electric Piano 1",
        "Electric Piano 2",
        "Harpsichord",
        "Clavi",
        "Celesta",
        "Glockenspiel",
        "Music Box",
        "Vibraphone",
        "Marimba",
        "Xylophone",
        "Tubular Bells",
        "Dulcimer",
        "Drawbar Organ",
        "Percussive Organ",
        "Rock Organ",
        "Church Organ",
        "Reed Organ",
        "Accordion",
        "Harmonica",
        "Tango Accordion",
        "Acoustic Guitar (nylon)",
        "Acoustic Guitar (steel)",
        "Electric Guitar (jazz)",
        "Electric Guitar (clean)",
        "Electric Guitar (muted)",
        "Overdriven Guitar",
        "Distortion Guitar",
        "Guitar Harmonics",
        "Acoustic Bass",
        "Electric Bass (finger)",
        "Electric Bass (pick)",
        "Fretless Bass",
        "Slap Bass 1",
        "Slap Bass 2",
        "Synth Bass 1",
        "Synth Bass 2",
        "Violin",
        "Viola",
        "Cello",
        "Contrabass",
        "Tremolo Strings",
        "Pizzicato Strings",
        "Orchestral Harp",
        "Timpani",
        "String Ensemble 1",
        "String Ensemble 2",
        "SynthStrings 1",
        "SynthStrings 2",
        "Choir Aahs",
        "Voice Oohs",
        "Synth Voice",
        "Orchestra Hit",
        "Trumpet",
        "Trombone",
        "Tuba",
        "Muted Trumpet",
        "French Horn",
        "Brass Section",
        "SynthBrass 1",
        "SynthBrass 2",
        "Soprano Sax",
        "Alto Sax",
        "Tenor Sax",
        "Baritone Sax",
        "Oboe",
        "English Horn",
        "Bassoon",
        "Clarinet",
        "Piccolo",
        "Flute",
        "Recorder",
        "Pan Flute",
        "Blown Bottle",
        "Shakuhachi",
        "Whistle",
        "Ocarina",
        "Lead 1 (square)",
        "Lead 2 (sawtooth)",
        "Lead 3 (calliope)",
        "Lead 4 (chiff)",
        "Lead 5 (charang)",
        "Lead 6 (voice)",
        "Lead 7 (fifths)",
        "Lead 8 (bass + lead)",
        "Pad 1 (new age)",
        "Pad 2 (warm)",
        "Pad 3 (polysynth)",
        "Pad 4 (choir)",
        "Pad 5 (bowed)",
        "Pad 6 (metallic)",
        "Pad 7 (halo)",
        "Pad 8 (sweep)",
        "FX 1 (rain)",
        "FX 2 (soundtrack)",
        "FX 3 (crystal)",
        "FX 4 (atmosphere)",
        "FX 5 (brightness)",
        "FX 6 (goblins)",
        "FX 7 (echoes)",
        "FX 8 (sci-fi)",
        "Sitar",
        "Banjo",
        "Shamisen",
        "Koto",
        "Kalimba",
        "Bagpipe",
        "Fiddle",
        "Shanai",
        "Tinkle Bell",
        "Agogo",
        "Steel Drums",
        "Woodblock",
        "Taiko Drum",
        "Melodic Tom",
        "Synth Drum",
        "Reverse Cymbal",
        "Guitar Fret Noise",
        "Breath Noise",
        "Seashore",
        "Bird Tweet",
        "Telephone Ring",
        "Helicopter",
        "Applause",
        "Gunshot",
    ];

    /// Looks up the General MIDI instrument name for a program number (`0..=127`).
    pub fn name(program: u8) -> Option<&'static str> {
        NAMES.get(usize::from(program)).copied()
    }
}

/// Common MIDI Control Change (CC) controller numbers.
#[allow(missing_docs)]
pub mod cc {
    pub const BANK_SELECT_MSB: u8 = 0;
    pub const MODULATION: u8 = 1;
    pub const BREATH: u8 = 2;
    pub const FOOT: u8 = 4;
    pub const PORTAMENTO_TIME: u8 = 5;
    pub const DATA_ENTRY_MSB: u8 = 6;
    pub const VOLUME: u8 = 7;
    pub const BALANCE: u8 = 8;
    pub const PAN: u8 = 10;
    pub const EXPRESSION: u8 = 11;
    pub const BANK_SELECT_LSB: u8 = 32;
    pub const SUSTAIN: u8 = 64;
    pub const PORTAMENTO: u8 = 65;
    pub const SOSTENUTO: u8 = 66;
    pub const SOFT_PEDAL: u8 = 67;
    pub const LEGATO: u8 = 68;
    pub const HOLD_2: u8 = 69;
    pub const RESONANCE: u8 = 71;
    pub const RELEASE_TIME: u8 = 72;
    pub const ATTACK_TIME: u8 = 73;
    pub const BRIGHTNESS: u8 = 74;
    pub const REVERB: u8 = 91;
    pub const TREMOLO: u8 = 92;
    pub const CHORUS: u8 = 93;
    pub const DETUNE: u8 = 94;
    pub const PHASER: u8 = 95;
    pub const ALL_SOUND_OFF: u8 = 120;
    pub const RESET_ALL_CONTROLLERS: u8 = 121;
    pub const LOCAL_CONTROL: u8 = 122;
    pub const ALL_NOTES_OFF: u8 = 123;
}

/// General MIDI Level 1 percussion note numbers (used on [`DRUM_CHANNEL`]).
#[allow(missing_docs)]
pub mod drum {
    pub const ACOUSTIC_BASS_DRUM: u8 = 35;
    pub const BASS_DRUM_1: u8 = 36;
    pub const SIDE_STICK: u8 = 37;
    pub const ACOUSTIC_SNARE: u8 = 38;
    pub const HAND_CLAP: u8 = 39;
    pub const ELECTRIC_SNARE: u8 = 40;
    pub const LOW_FLOOR_TOM: u8 = 41;
    pub const CLOSED_HI_HAT: u8 = 42;
    pub const HIGH_FLOOR_TOM: u8 = 43;
    pub const PEDAL_HI_HAT: u8 = 44;
    pub const LOW_TOM: u8 = 45;
    pub const OPEN_HI_HAT: u8 = 46;
    pub const LOW_MID_TOM: u8 = 47;
    pub const HI_MID_TOM: u8 = 48;
    pub const CRASH_CYMBAL_1: u8 = 49;
    pub const HIGH_TOM: u8 = 50;
    pub const RIDE_CYMBAL_1: u8 = 51;
    pub const CHINESE_CYMBAL: u8 = 52;
    pub const RIDE_BELL: u8 = 53;
    pub const TAMBOURINE: u8 = 54;
    pub const SPLASH_CYMBAL: u8 = 55;
    pub const COWBELL: u8 = 56;
    pub const CRASH_CYMBAL_2: u8 = 57;
    pub const VIBRASLAP: u8 = 58;
    pub const RIDE_CYMBAL_2: u8 = 59;
    pub const HI_BONGO: u8 = 60;
    pub const LOW_BONGO: u8 = 61;
    pub const MUTE_HI_CONGA: u8 = 62;
    pub const OPEN_HI_CONGA: u8 = 63;
    pub const LOW_CONGA: u8 = 64;
    pub const HIGH_TIMBALE: u8 = 65;
    pub const LOW_TIMBALE: u8 = 66;
    pub const HIGH_AGOGO: u8 = 67;
    pub const LOW_AGOGO: u8 = 68;
    pub const CABASA: u8 = 69;
    pub const MARACAS: u8 = 70;
    pub const SHORT_WHISTLE: u8 = 71;
    pub const LONG_WHISTLE: u8 = 72;
    pub const SHORT_GUIRO: u8 = 73;
    pub const LONG_GUIRO: u8 = 74;
    pub const CLAVES: u8 = 75;
    pub const HI_WOOD_BLOCK: u8 = 76;
    pub const LOW_WOOD_BLOCK: u8 = 77;
    pub const MUTE_CUICA: u8 = 78;
    pub const OPEN_CUICA: u8 = 79;
    pub const MUTE_TRIANGLE: u8 = 80;
    pub const OPEN_TRIANGLE: u8 = 81;

    /// Looks up the General MIDI percussion name for a drum note number (`35..=81`).
    pub fn name(note: u8) -> Option<&'static str> {
        const NAMES: [&str; 47] = [
            "Acoustic Bass Drum",
            "Bass Drum 1",
            "Side Stick",
            "Acoustic Snare",
            "Hand Clap",
            "Electric Snare",
            "Low Floor Tom",
            "Closed Hi-Hat",
            "High Floor Tom",
            "Pedal Hi-Hat",
            "Low Tom",
            "Open Hi-Hat",
            "Low-Mid Tom",
            "Hi-Mid Tom",
            "Crash Cymbal 1",
            "High Tom",
            "Ride Cymbal 1",
            "Chinese Cymbal",
            "Ride Bell",
            "Tambourine",
            "Splash Cymbal",
            "Cowbell",
            "Crash Cymbal 2",
            "Vibraslap",
            "Ride Cymbal 2",
            "Hi Bongo",
            "Low Bongo",
            "Mute Hi Conga",
            "Open Hi Conga",
            "Low Conga",
            "High Timbale",
            "Low Timbale",
            "High Agogo",
            "Low Agogo",
            "Cabasa",
            "Maracas",
            "Short Whistle",
            "Long Whistle",
            "Short Guiro",
            "Long Guiro",
            "Claves",
            "Hi Wood Block",
            "Low Wood Block",
            "Mute Cuica",
            "Open Cuica",
            "Mute Triangle",
            "Open Triangle",
        ];
        note.checked_sub(35)
            .and_then(|idx| NAMES.get(usize::from(idx)).copied())
    }
}
