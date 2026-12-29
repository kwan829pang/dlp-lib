use std::fmt;

use crate::error::ConfigError;
use crate::wipe::wipe_string;

/// In-memory DLP engine configuration.
///
/// Keywords are secret keying material. Do not print [`DlpConfig::to_text`]
/// output.
#[derive(PartialEq, Eq)]
pub struct DlpConfig {
    keywords: Vec<String>,
    reverse_mask: u16,
}

impl fmt::Debug for DlpConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DlpConfig")
            .field("keyword_count", &self.keywords.len())
            .finish()
    }
}

impl Drop for DlpConfig {
    fn drop(&mut self) {
        for keyword in &mut self.keywords {
            wipe_string(keyword);
        }
    }
}

impl DlpConfig {
    /// Builds a validated config from keywords and a reverse mask.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError`] when `keywords.len()` is outside `6..=12`, any
    /// keyword is empty, shorter than 2 characters, whitespace-only, or
    /// contains a line break, or `reverse_mask` is outside `0..<(1 << N)`.
    pub fn new(keywords: &[&str], reverse_mask: u16) -> Result<Self, ConfigError> {
        validate_keywords(keywords)?;
        validate_mask(reverse_mask, keywords.len())?;
        Ok(Self {
            keywords: keywords.iter().map(|k| (*k).to_owned()).collect(),
            reverse_mask,
        })
    }

    /// Parses the line-oriented config text shared by CLI, library, and WASM.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError`] for malformed lines or failed validation.
    /// Parse details never include raw line contents.
    pub fn parse(text: &str) -> Result<Self, ConfigError> {
        let mut reverse_mask: Option<u16> = None;
        let mut keywords: Vec<String> = Vec::new();

        for (line_no, raw) in text.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                wipe_keyword_vec(&mut keywords);
                return Err(ConfigError::Parse {
                    detail: format!("line {} is missing '='", line_no + 1),
                });
            };
            match key.trim() {
                "reverse_mask" => {
                    if reverse_mask.is_some() {
                        wipe_keyword_vec(&mut keywords);
                        return Err(ConfigError::Parse {
                            detail: "duplicate reverse_mask".to_owned(),
                        });
                    }
                    reverse_mask = Some(parse_mask(value.trim()).inspect_err(|_| {
                        wipe_keyword_vec(&mut keywords);
                    })?);
                }
                "keyword" => {
                    if keywords.len() >= 12 {
                        wipe_keyword_vec(&mut keywords);
                        return Err(ConfigError::KeywordCount { got: 13 });
                    }
                    keywords.push(value.to_owned());
                }
                _ => {
                    wipe_keyword_vec(&mut keywords);
                    return Err(ConfigError::Parse {
                        detail: format!("unknown key on line {}", line_no + 1),
                    });
                }
            }
        }

        let mask = reverse_mask.ok_or_else(|| {
            wipe_keyword_vec(&mut keywords);
            ConfigError::Parse {
                detail: "missing reverse_mask".to_owned(),
            }
        })?;
        let keyword_refs: Vec<&str> = keywords.iter().map(String::as_str).collect();
        let result = Self::new(&keyword_refs, mask);
        wipe_keyword_vec(&mut keywords);
        result
    }

    /// Serializes this config to the shared text format.
    ///
    /// The returned string contains keywords in clear text. Do not log it.
    pub fn to_text(&self) -> String {
        let mut out = format!("reverse_mask={}\n", self.reverse_mask);
        for keyword in &self.keywords {
            out.push_str("keyword=");
            out.push_str(keyword);
            out.push('\n');
        }
        out
    }

    /// Ordered keywords. Crate-private secret material.
    pub(crate) fn keywords(&self) -> &[String] {
        &self.keywords
    }

    /// Direction mask; bit `i` selects level `i + 1`.
    pub fn reverse_mask(&self) -> u16 {
        self.reverse_mask
    }

    /// Cascade depth `N`.
    pub fn keyword_count(&self) -> usize {
        self.keywords.len()
    }
}

fn wipe_keyword_vec(keywords: &mut [String]) {
    for keyword in keywords {
        wipe_string(keyword);
    }
}

fn validate_keywords(keywords: &[&str]) -> Result<(), ConfigError> {
    let n = keywords.len();
    if !(6..=12).contains(&n) {
        return Err(ConfigError::KeywordCount { got: n });
    }
    for (index, keyword) in keywords.iter().enumerate() {
        if keyword.is_empty() {
            return Err(ConfigError::EmptyKeyword { index });
        }
        if keyword.trim().is_empty() {
            return Err(ConfigError::WhitespaceKeyword { index });
        }
        if keyword.chars().count() < 2 {
            return Err(ConfigError::ShortKeyword { index });
        }
        if keyword.contains('\n') || keyword.contains('\r') {
            return Err(ConfigError::KeywordLineBreak { index });
        }
    }
    Ok(())
}

fn validate_mask(mask: u16, keyword_count: usize) -> Result<(), ConfigError> {
    let limit = 1u32 << keyword_count;
    if u32::from(mask) >= limit {
        return Err(ConfigError::ReverseMask {
            mask,
            keyword_count,
        });
    }
    Ok(())
}

fn parse_mask(value: &str) -> Result<u16, ConfigError> {
    let parsed = if let Some(hex) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        u16::from_str_radix(hex, 16)
    } else {
        value.parse::<u16>()
    };
    parsed.map_err(|_| ConfigError::Parse {
        detail: "reverse_mask is not a u16".to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn six() -> [&'static str; 6] {
        ["alpha", "bravo", "charlie", "delta", "echo", "foxtrot"]
    }

    #[test]
    fn rejects_short_keyword_list() {
        let err = DlpConfig::new(&["a", "b"], 1).unwrap_err();
        assert_eq!(err, ConfigError::KeywordCount { got: 2 });
    }

    #[test]
    fn rejects_empty_keyword() {
        let mut keys = six();
        keys[2] = "";
        let err = DlpConfig::new(&keys, 1).unwrap_err();
        assert_eq!(err, ConfigError::EmptyKeyword { index: 2 });
    }

    #[test]
    fn rejects_mask_out_of_range() {
        let err = DlpConfig::new(&six(), 64).unwrap_err();
        assert_eq!(
            err,
            ConfigError::ReverseMask {
                mask: 64,
                keyword_count: 6
            }
        );
    }

    #[test]
    fn parse_round_trip() {
        let cfg = DlpConfig::new(&six(), 21).unwrap();
        let parsed = DlpConfig::parse(&cfg.to_text()).unwrap();
        assert_eq!(cfg, parsed);
    }

    #[test]
    fn debug_redacts_keywords() {
        let cfg = DlpConfig::new(&six(), 21).unwrap();
        let rendered = format!("{cfg:?}");
        for keyword in six() {
            assert!(
                !rendered.contains(keyword),
                "Debug output must not contain keyword text"
            );
        }
        assert!(rendered.contains("keyword_count"));
        assert!(!rendered.contains("reverse_mask"));
        assert!(!rendered.contains("21"));
    }

    #[test]
    fn rejects_one_character_keyword() {
        let mut keys = six();
        keys[4] = "x";
        let err = DlpConfig::new(&keys, 1).unwrap_err();
        assert_eq!(err, ConfigError::ShortKeyword { index: 4 });
    }
}
