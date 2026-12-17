//! Pitch naming, frequency conversion, scales, and chord builders.
//!
//! Uses standard scientific pitch notation where middle C (`C4`) is MIDI note `60`
//! and concert A (`A4`) is MIDI note `69` (`440.0` Hz).

use crate::error::{MidiError, Result};

/// Lowest valid MIDI note number (`C-1`).
pub const MIN_NOTE: u8 = 0;

/// Highest valid MIDI note number (`G9`).
pub const MAX_NOTE: u8 = 127;

/// Middle C (`C4`, MIDI note `60`).
pub const MIDDLE_C: u8 = 60;

/// Concert A (`A4`, MIDI note `69`, `440.0` Hz).
pub const CONCERT_A: u8 = 69;

const SHARP_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

const FLAT_NAMES: [&str; 12] = [
    "C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B",
];

/// One of the twelve chromatic pitch classes (`C` through `B`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PitchClass {
    /// C (semitone offset 0).
    C = 0,
    /// C# / Db (semitone offset 1).
    Cs = 1,
    /// D (semitone offset 2).
    D = 2,
    /// D# / Eb (semitone offset 3).
    Ds = 3,
    /// E (semitone offset 4).
    E = 4,
    /// F (semitone offset 5).
    F = 5,
    /// F# / Gb (semitone offset 6).
    Fs = 6,
    /// G (semitone offset 7).
    G = 7,
    /// G# / Ab (semitone offset 8).
    Gs = 8,
    /// A (semitone offset 9).
    A = 9,
    /// A# / Bb (semitone offset 10).
    As = 10,
    /// B (semitone offset 11).
    B = 11,
}

impl PitchClass {
    /// Returns the semitone offset (`0..=11`) from `C`.
    pub const fn semitone(self) -> u8 {
        self as u8
    }

    /// Returns the [`PitchClass`] of any MIDI note number.
    pub const fn from_midi(note: u8) -> Self {
        match note % 12 {
            0 => Self::C,
            1 => Self::Cs,
            2 => Self::D,
            3 => Self::Ds,
            4 => Self::E,
            5 => Self::F,
            6 => Self::Fs,
            7 => Self::G,
            8 => Self::Gs,
            9 => Self::A,
            10 => Self::As,
            _ => Self::B,
        }
    }

    /// Combines this pitch class with an octave in scientific pitch notation (`C4` = `60`).
    ///
    /// Returns [`MidiError::ValueOutOfRange`] if the resulting MIDI note falls outside `0..=127`.
    pub fn in_octave(self, octave: i8) -> Result<u8> {
        let value = (i32::from(octave) + 1) * 12 + i32::from(self.semitone());
        if !(0..=127).contains(&value) {
            return Err(MidiError::ValueOutOfRange {
                field: "note",
                value: i64::from(value),
                min: 0,
                max: 127,
            });
        }
        Ok(value as u8)
    }

    /// Returns the sharp spelling of this pitch class (e.g. `"C#"`).
    pub const fn sharp_name(self) -> &'static str {
        SHARP_NAMES[self.semitone() as usize]
    }

    /// Returns the flat spelling of this pitch class (e.g. `"Db"`).
    pub const fn flat_name(self) -> &'static str {
        FLAT_NAMES[self.semitone() as usize]
    }
}

/// Parses a pitch name in scientific pitch notation (e.g. `"C4"`, `"F#3"`, `"Bb2"`, `"C-1"`)
/// into a MIDI note number (`0..=127`).
///
/// Accepts ASCII `#`/`b` as well as Unicode `♯`/`♭`, case-insensitive for the note letter.
pub fn parse(name: &str) -> Result<u8> {
    let trimmed = name.trim();
    let mut chars = trimmed.chars();

    let letter = chars
        .next()
        .ok_or_else(|| MidiError::InvalidFormat("empty pitch name".to_string()))?;

    let base: i32 = match letter.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => {
            return Err(MidiError::InvalidFormat(format!(
                "invalid pitch letter in '{name}'"
            )));
        }
    };

    let rest = chars.as_str();
    let (accidental, octave_str) =
        if let Some(r) = rest.strip_prefix('#').or_else(|| rest.strip_prefix('♯')) {
            (1i32, r)
        } else if let Some(r) = rest.strip_prefix('b').or_else(|| rest.strip_prefix('♭')) {
            (-1i32, r)
        } else {
            (0i32, rest)
        };

    let octave: i32 = octave_str
        .parse()
        .map_err(|_| MidiError::InvalidFormat(format!("invalid octave in pitch '{name}'")))?;

    let value = (octave + 1) * 12 + base + accidental;
    if !(0..=127).contains(&value) {
        return Err(MidiError::ValueOutOfRange {
            field: "note",
            value: i64::from(value),
            min: 0,
            max: 127,
        });
    }

    Ok(value as u8)
}

/// Formats a MIDI note (`0..=127`) using sharps (e.g. `60` -> `"C4"`, `61` -> `"C#4"`).
pub fn to_name(note: u8) -> Result<String> {
    validate_note(note)?;
    let pc = PitchClass::from_midi(note);
    let octave = (i16::from(note) / 12) - 1;
    Ok(format!("{}{octave}", pc.sharp_name()))
}

/// Formats a MIDI note (`0..=127`) using flats (e.g. `60` -> `"C4"`, `61` -> `"Db4"`).
pub fn to_flat_name(note: u8) -> Result<String> {
    validate_note(note)?;
    let pc = PitchClass::from_midi(note);
    let octave = (i16::from(note) / 12) - 1;
    Ok(format!("{}{octave}", pc.flat_name()))
}

/// Converts a MIDI note number (`0..=127`) to frequency in Hz (`A4 = 440.0` Hz, 12-TET).
pub fn to_freq_hz(note: u8) -> Result<f64> {
    validate_note(note)?;
    Ok(440.0 * 2.0_f64.powf((f64::from(note) - 69.0) / 12.0))
}

/// Converts a frequency in Hz to the nearest MIDI note number (`0..=127`, `A4 = 440.0` Hz).
pub fn from_freq_hz(freq_hz: f64) -> Result<u8> {
    if !freq_hz.is_finite() || freq_hz <= 0.0 {
        return Err(MidiError::InvalidFormat(format!(
            "frequency must be finite and positive, got {freq_hz}"
        )));
    }
    let note = (69.0 + 12.0 * (freq_hz / 440.0).log2()).round();
    if !(0.0..=127.0).contains(&note) {
        return Err(MidiError::ValueOutOfRange {
            field: "note",
            value: note as i64,
            min: 0,
            max: 127,
        });
    }
    Ok(note as u8)
}

/// Common musical scales for generative composition and experimentation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Scale {
    /// Major (Ionian) scale: `W-W-H-W-W-W-H`.
    Major,
    /// Natural minor (Aeolian) scale: `W-H-W-W-H-W-W`.
    NaturalMinor,
    /// Harmonic minor scale.
    HarmonicMinor,
    /// Ascending melodic minor scale.
    MelodicMinor,
    /// Major pentatonic scale.
    PentatonicMajor,
    /// Minor pentatonic scale.
    PentatonicMinor,
    /// Six-note blues scale.
    Blues,
    /// Dorian mode.
    Dorian,
    /// Phrygian mode.
    Phrygian,
    /// Lydian mode.
    Lydian,
    /// Mixolydian mode.
    Mixolydian,
    /// Locrian mode.
    Locrian,
    /// All 12 chromatic semitones.
    Chromatic,
}

impl Scale {
    /// Returns the semitone intervals from the root for one octave of this scale.
    pub const fn intervals(self) -> &'static [u8] {
        match self {
            Scale::Major => &[0, 2, 4, 5, 7, 9, 11],
            Scale::NaturalMinor => &[0, 2, 3, 5, 7, 8, 10],
            Scale::HarmonicMinor => &[0, 2, 3, 5, 7, 8, 11],
            Scale::MelodicMinor => &[0, 2, 3, 5, 7, 9, 11],
            Scale::PentatonicMajor => &[0, 2, 4, 7, 9],
            Scale::PentatonicMinor => &[0, 3, 5, 7, 10],
            Scale::Blues => &[0, 3, 5, 6, 7, 10],
            Scale::Dorian => &[0, 2, 3, 5, 7, 9, 10],
            Scale::Phrygian => &[0, 1, 3, 5, 7, 8, 10],
            Scale::Lydian => &[0, 2, 4, 6, 7, 9, 11],
            Scale::Mixolydian => &[0, 2, 4, 5, 7, 9, 10],
            Scale::Locrian => &[0, 1, 3, 5, 6, 8, 10],
            Scale::Chromatic => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
        }
    }

    /// Generates MIDI note numbers for `octaves` octaves starting at `root` (including the
    /// closing octave root if it fits within `0..=127`).
    ///
    /// Notes that would exceed `127` are omitted.
    pub fn notes(self, root: u8, octaves: u8) -> Vec<u8> {
        if root > MAX_NOTE || octaves == 0 {
            return Vec::new();
        }
        let intervals = self.intervals();
        let mut out = Vec::with_capacity(intervals.len() * usize::from(octaves) + 1);

        for oct in 0..octaves {
            let base = u16::from(root) + u16::from(oct) * 12;
            for &interval in intervals {
                let n = base + u16::from(interval);
                if n <= u16::from(MAX_NOTE) {
                    out.push(n as u8);
                }
            }
        }

        let top = u16::from(root) + u16::from(octaves) * 12;
        if top <= u16::from(MAX_NOTE) {
            out.push(top as u8);
        }

        out
    }
}

/// Common chord qualities for building harmonies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Chord {
    /// Major triad (`0, 4, 7`).
    Major,
    /// Minor triad (`0, 3, 7`).
    Minor,
    /// Diminished triad (`0, 3, 6`).
    Diminished,
    /// Augmented triad (`0, 4, 8`).
    Augmented,
    /// Suspended 2nd (`0, 2, 7`).
    Sus2,
    /// Suspended 4th (`0, 5, 7`).
    Sus4,
    /// Major 7th (`0, 4, 7, 11`).
    Major7,
    /// Minor 7th (`0, 3, 7, 10`).
    Minor7,
    /// Dominant 7th (`0, 4, 7, 10`).
    Dominant7,
    /// Diminished 7th (`0, 3, 6, 9`).
    Diminished7,
    /// Half-diminished 7th / m7b5 (`0, 3, 6, 10`).
    HalfDiminished7,
    /// Power chord / fifth (`0, 7`).
    Power,
}

impl Chord {
    /// Returns the semitone intervals from the root for this chord quality.
    pub const fn intervals(self) -> &'static [u8] {
        match self {
            Chord::Major => &[0, 4, 7],
            Chord::Minor => &[0, 3, 7],
            Chord::Diminished => &[0, 3, 6],
            Chord::Augmented => &[0, 4, 8],
            Chord::Sus2 => &[0, 2, 7],
            Chord::Sus4 => &[0, 5, 7],
            Chord::Major7 => &[0, 4, 7, 11],
            Chord::Minor7 => &[0, 3, 7, 10],
            Chord::Dominant7 => &[0, 4, 7, 10],
            Chord::Diminished7 => &[0, 3, 6, 9],
            Chord::HalfDiminished7 => &[0, 3, 6, 10],
            Chord::Power => &[0, 7],
        }
    }

    /// Builds the MIDI notes of this chord in root position starting at `root`.
    ///
    /// Notes exceeding `127` are omitted.
    pub fn notes(self, root: u8) -> Vec<u8> {
        if root > MAX_NOTE {
            return Vec::new();
        }
        self.intervals()
            .iter()
            .filter_map(|&interval| {
                let n = u16::from(root) + u16::from(interval);
                (n <= u16::from(MAX_NOTE)).then_some(n as u8)
            })
            .collect()
    }

    /// Builds an inversion of this chord (`0` = root position, `1` = first inversion, etc.).
    ///
    /// Each inversion raises the lowest note by one octave (12 semitones). Notes exceeding
    /// `127` are omitted.
    pub fn inversion(self, root: u8, inversion: u8) -> Vec<u8> {
        let mut notes: Vec<u16> = self
            .intervals()
            .iter()
            .map(|&interval| u16::from(root) + u16::from(interval))
            .collect();

        if notes.is_empty() || root > MAX_NOTE {
            return Vec::new();
        }

        for _ in 0..inversion {
            if let Some(lowest) = notes.first().copied() {
                notes.remove(0);
                notes.push(lowest + 12);
            }
        }

        notes
            .into_iter()
            .filter_map(|n| (n <= u16::from(MAX_NOTE)).then_some(n as u8))
            .collect()
    }
}

fn validate_note(note: u8) -> Result<()> {
    if note > MAX_NOTE {
        return Err(MidiError::ValueOutOfRange {
            field: "note",
            value: i64::from(note),
            min: 0,
            max: i64::from(MAX_NOTE),
        });
    }
    Ok(())
}
