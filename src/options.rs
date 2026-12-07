//! Schema of the v1 options.ini (read by the stock bin\launch.ps1, which throws on any unknown
//! key or value). The launcher no longer edits options.ini: `stores::migrate_options` moves its
//! keys into the stores they now live in and checks each value against these rules first.
//! The Launcher store keeps the HDR and pipeline_wait rules (`stores::START_OPTIONS`).

use crate::i18n::trf;

/// What a key accepts besides its fixed words.
#[derive(Clone, Copy)]
enum Num {
    None,
    /// An integer from min to max, written without leading zeros.
    Int(u32, u32),
}

struct Field {
    key: &'static str,
    words: &'static [&'static str],
    num: Num,
}

const FIELDS: &[Field] = &[
    Field {
        key: "frame_rate",
        words: &["30", "40", "60"],
        num: Num::None,
    },
    Field {
        key: "resolution",
        words: &[
            "default", "5120x1440", "3440x1440", "3840x2160", "2560x1440", "1920x1080",
            "1664x936", "1280x720",
        ],
        num: Num::None,
    },
    Field {
        key: "hdr",
        words: &["off", "on"],
        num: Num::None,
    },
    Field {
        key: "hdr_max_nits",
        words: &["default"],
        num: Num::Int(200, 10000),
    },
    Field {
        key: "hdr_paper_white",
        words: &["default"],
        num: Num::Int(80, 500),
    },
    Field {
        key: "display_mode",
        words: &["default", "borderless", "windowed"],
        num: Num::None,
    },
    Field {
        key: "hud_placement",
        words: &["default", "centered", "screen edges"],
        num: Num::None,
    },
    Field {
        key: "pipeline_wait",
        words: &["off"],
        num: Num::Int(1, 99),
    },
    Field {
        key: "stream_budget",
        words: &["default"],
        num: Num::Int(1, 9_999_999),
    },
];

fn field(key: &str) -> Option<&'static Field> {
    FIELDS.iter().find(|f| f.key == key)
}

/// Digits only, no leading zero, inside [min, max].
pub(crate) fn int_in(value: &str, min: u32, max: u32) -> bool {
    let digits_ok = !value.is_empty()
        && value.len() <= 8
        && value.bytes().all(|b| b.is_ascii_digit())
        && !value.starts_with('0');
    digits_ok && value.parse::<u32>().is_ok_and(|n| (min..=max).contains(&n))
}

/// Ok if launch.ps1 accepts `value` for `key`; else a message in `lang`.
pub fn validate_option(lang: &str, key: &str, value: &str) -> Result<(), String> {
    if value.contains(['\r', '\n']) {
        return Err(trf(lang, "err.value_newline", &[("key", key)]));
    }
    let f = field(key).ok_or_else(|| trf(lang, "err.unknown_option", &[("key", key)]))?;
    if f.words.contains(&value) {
        return Ok(());
    }
    let words = f.words.join(", ");
    if let Num::Int(min, max) = f.num {
        if int_in(value, min, max) {
            return Ok(());
        }
        return Err(trf(
            lang,
            "err.invalid_words_or_range",
            &[
                ("key", f.key),
                ("value", value),
                ("words", &words),
                ("min", &min.to_string()),
                ("max", &max.to_string()),
            ],
        ));
    }
    Err(trf(
        lang,
        "err.invalid_allowed",
        &[("key", f.key), ("value", value), ("allowed", &words)],
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_rejects_bad_frame_rate() {
        assert!(validate_option("de", "frame_rate", "45").is_err());
        assert!(validate_option("de", "frame_rate", "40").is_ok());
    }

    #[test]
    fn options_accepts_screen_edges() {
        assert!(validate_option("de", "hud_placement", "screen edges").is_ok());
        assert!(validate_option("de", "hud_placement", "screen-edges").is_err());
    }

    #[test]
    fn options_rejects_newline() {
        assert!(validate_option("de", "hdr", "on\n").is_err());
        assert!(validate_option("de", "hdr", "on\rx").is_err());
        assert!(validate_option("de", "hud_placement", "centered\r\nhdr = on").is_err());
    }

    #[test]
    fn hdr_nits_range() {
        assert!(validate_option("de", "hdr_max_nits", "199").is_err());
        assert!(validate_option("de", "hdr_max_nits", "200").is_ok());
        assert!(validate_option("de", "hdr_max_nits", "10000").is_ok());
        assert!(validate_option("de", "hdr_max_nits", "10001").is_err());
        assert!(validate_option("de", "hdr_max_nits", "default").is_ok());
        assert!(validate_option("de", "hdr_max_nits", "abc").is_err());
        assert!(validate_option("de", "hdr_max_nits", "").is_err());
    }

    #[test]
    fn hdr_paper_white_range() {
        assert!(validate_option("de", "hdr_paper_white", "79").is_err());
        assert!(validate_option("de", "hdr_paper_white", "80").is_ok());
        assert!(validate_option("de", "hdr_paper_white", "500").is_ok());
        assert!(validate_option("de", "hdr_paper_white", "501").is_err());
    }

    #[test]
    fn pipeline_wait_off_or_1_99() {
        assert!(validate_option("de", "pipeline_wait", "off").is_ok());
        assert!(validate_option("de", "pipeline_wait", "1").is_ok());
        assert!(validate_option("de", "pipeline_wait", "99").is_ok());
        assert!(validate_option("de", "pipeline_wait", "0").is_err());
        assert!(validate_option("de", "pipeline_wait", "100").is_err());
        assert!(validate_option("de", "pipeline_wait", "08").is_err());
        assert!(validate_option("de", "pipeline_wait", "default").is_err());
    }

    #[test]
    fn stream_budget_values() {
        assert!(validate_option("de", "stream_budget", "default").is_ok());
        assert!(validate_option("de", "stream_budget", "2000").is_ok());
        assert!(validate_option("de", "stream_budget", "9999999").is_ok());
        assert!(validate_option("de", "stream_budget", "10000000").is_err());
        assert!(validate_option("de", "stream_budget", "-5").is_err());
    }

    #[test]
    fn resolution_display_mode_hdr_words() {
        assert!(validate_option("de", "resolution", "3440x1440").is_ok());
        assert!(validate_option("de", "resolution", "1024x768").is_err());
        assert!(validate_option("de", "display_mode", "windowed").is_ok());
        assert!(validate_option("de", "display_mode", "fullscreen").is_err());
        assert!(validate_option("de", "hdr", "default").is_err());
    }

    #[test]
    fn unknown_option_rejected() {
        assert!(validate_option("de", "upscaler", "dlss").is_err());
    }

    #[test]
    fn messages_follow_language() {
        let de = validate_option("de", "frame_rate", "45").unwrap_err();
        let en = validate_option("en", "frame_rate", "45").unwrap_err();
        assert_eq!(de, "frame_rate: „45“ ist ungültig (erlaubt: 30, 40, 60)");
        assert_eq!(en, "frame_rate: “45” is invalid (allowed: 30, 40, 60)");
        assert_eq!(
            validate_option("de", "pipeline_wait", "0").unwrap_err(),
            "pipeline_wait: „0“ ist ungültig (off oder 1 bis 99)"
        );
        assert_eq!(validate_option("es", "upscaler", "x").unwrap_err(), "Opción desconocida: upscaler");
    }
}
