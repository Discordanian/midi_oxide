//! Error types for MIDI parsing, validation, and serialization.

use std::fmt;
use std::io;

/// Convenient result alias for operations in this crate.
pub type Result<T> = std::result::Result<T, MidiError>;

/// Errors that can occur when reading, validating, or writing a Standard MIDI File.
#[derive(Debug)]
pub enum MidiError {
    /// An underlying I/O error occurred while reading or writing.
    Io(io::Error),
    /// The MIDI data violates the Standard MIDI File specification.
    InvalidFormat(String),
    /// A variable-length quantity exceeded the SMF 1.0 4-byte (28-bit) limit.
    InvalidVlq,
    /// A field value is out of the valid MIDI range for serialization.
    ValueOutOfRange {
        /// Name of the field that failed range validation.
        field: &'static str,
        /// The offending value.
        value: i64,
        /// Minimum allowed value (inclusive).
        min: i64,
        /// Maximum allowed value (inclusive).
        max: i64,
    },
    /// The input ended unexpectedly before a complete chunk or event was read.
    UnexpectedEof(&'static str),
}

impl fmt::Display for MidiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MidiError::Io(err) => write!(f, "I/O error: {err}"),
            MidiError::InvalidFormat(msg) => write!(f, "invalid MIDI format: {msg}"),
            MidiError::InvalidVlq => {
                write!(f, "invalid variable-length quantity (exceeds 4 bytes)")
            }
            MidiError::ValueOutOfRange {
                field,
                value,
                min,
                max,
            } => write!(
                f,
                "MIDI field '{field}' value {value} out of valid range {min}..={max}"
            ),
            MidiError::UnexpectedEof(context) => {
                write!(f, "unexpected end of MIDI data while reading {context}")
            }
        }
    }
}

impl std::error::Error for MidiError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            MidiError::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<io::Error> for MidiError {
    fn from(err: io::Error) -> Self {
        MidiError::Io(err)
    }
}
