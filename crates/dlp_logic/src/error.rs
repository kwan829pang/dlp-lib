use std::fmt;

/// Configuration validation or parse failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    /// Keyword count is outside `6..=12`.
    KeywordCount {
        /// Observed keyword count.
        got: usize,
    },
    /// A keyword is empty.
    EmptyKeyword {
        /// Zero-based keyword index.
        index: usize,
    },
    /// A keyword has fewer than two characters.
    ShortKeyword {
        /// Zero-based keyword index.
        index: usize,
    },
    /// A keyword is only whitespace.
    WhitespaceKeyword {
        /// Zero-based keyword index.
        index: usize,
    },
    /// A keyword contains a line break and cannot round-trip through config text.
    KeywordLineBreak {
        /// Zero-based keyword index.
        index: usize,
    },
    /// `reverse_mask` is not in `0..<(1 << N)`.
    ReverseMask {
        /// Provided mask. Callers must not print this value.
        mask: u16,
        /// Keyword count `N`.
        keyword_count: usize,
    },
    /// Config text could not be parsed.
    Parse {
        /// Human-readable parse detail.
        detail: String,
    },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::KeywordCount { got } => {
                write!(f, "keyword count must be in 6..=12, got {got}")
            }
            Self::EmptyKeyword { index } => {
                write!(f, "keyword at index {index} is empty")
            }
            Self::ShortKeyword { index } => {
                write!(f, "keyword at index {index} is shorter than 2 characters")
            }
            Self::WhitespaceKeyword { index } => {
                write!(f, "keyword at index {index} is whitespace-only")
            }
            Self::KeywordLineBreak { index } => {
                write!(f, "keyword at index {index} contains a line break")
            }
            Self::ReverseMask { keyword_count, .. } => {
                write!(f, "reverse_mask is outside 0..<(1 << {keyword_count})")
            }
            Self::Parse { detail } => write!(f, "invalid config text: {detail}"),
        }
    }
}

impl std::error::Error for ConfigError {}

/// Engine construction or transform failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineError {
    /// Config rejected before table setup.
    Config(ConfigError),
    /// Payload length exceeds [`crate::MAX_PAYLOAD_LEN`].
    InputTooLarge {
        /// Observed input length.
        len: usize,
        /// Maximum accepted length.
        max: usize,
    },
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Config(err) => write!(f, "{err}"),
            Self::InputTooLarge { len, max } => {
                write!(f, "input length {len} exceeds cap {max}")
            }
        }
    }
}

impl std::error::Error for EngineError {}

impl From<ConfigError> for EngineError {
    fn from(value: ConfigError) -> Self {
        Self::Config(value)
    }
}
