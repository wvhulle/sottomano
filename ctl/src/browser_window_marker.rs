use std::iter::successors;

use crate::browser_page_reports::BrowserWindowId;

const MARKER_FRAME: char = '\u{2063}';
const MARKER_DIGITS: [char; 4] = ['\u{200B}', '\u{200C}', '\u{200D}', '\u{2060}'];
const MARKER_BASE: i32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkedTitle<'title> {
    Marked {
        browser_window: BrowserWindowId,
        title: &'title str,
    },
    Unmarked {
        title: &'title str,
    },
}

impl<'title> MarkedTitle<'title> {
    #[must_use]
    pub fn title(self) -> &'title str {
        match self {
            MarkedTitle::Marked { title, .. } | MarkedTitle::Unmarked { title } => title,
        }
    }
}

fn marker_digit_value(digit: char) -> Option<i32> {
    MARKER_DIGITS
        .iter()
        .zip(0..)
        .find_map(|(marker_digit, digit_value)| (*marker_digit == digit).then_some(digit_value))
}

fn decoded_window(digits: &str) -> Option<BrowserWindowId> {
    if digits.is_empty() {
        return None;
    }
    digits
        .chars()
        .try_fold(0_i32, |decoded, digit| {
            decoded
                .checked_mul(MARKER_BASE)?
                .checked_add(marker_digit_value(digit)?)
        })
        .map(BrowserWindowId::from)
}

impl<'title> From<&'title str> for MarkedTitle<'title> {
    fn from(raw_title: &'title str) -> Self {
        let Some(after_frame) = raw_title.strip_prefix(MARKER_FRAME) else {
            return MarkedTitle::Unmarked { title: raw_title };
        };
        let Some((digits, title)) = after_frame.split_once(MARKER_FRAME) else {
            return MarkedTitle::Unmarked { title: raw_title };
        };
        match decoded_window(digits) {
            Some(browser_window) => MarkedTitle::Marked {
                browser_window,
                title,
            },
            None => MarkedTitle::Unmarked { title: raw_title },
        }
    }
}

#[must_use]
pub fn window_marker(browser_window: BrowserWindowId) -> String {
    let window_number = i32::from(browser_window).abs();
    let digits: String = base_four_digits(window_number)
        .into_iter()
        .rev()
        .map(|digit_value| {
            MARKER_DIGITS[usize::try_from(digit_value)
                .expect("base-four digits index the four marker digits")]
        })
        .collect();
    format!("{MARKER_FRAME}{digits}{MARKER_FRAME}")
}

fn base_four_digits(window_number: i32) -> Vec<i32> {
    successors(Some(window_number), |remaining| {
        (*remaining >= MARKER_BASE).then_some(remaining / MARKER_BASE)
    })
    .map(|remaining| remaining % MARKER_BASE)
    .collect()
}

#[cfg(test)]
mod tests {
    use super::{MarkedTitle, window_marker};
    use crate::browser_page_reports::BrowserWindowId;

    #[test]
    fn a_marked_title_round_trips_its_window() {
        [1, 3, 4, 17, 4096, 70_000]
            .into_iter()
            .for_each(|window_number| {
                let raw_title = format!(
                    "{}Issues — Mozilla Firefox",
                    window_marker(BrowserWindowId::from(window_number))
                );
                assert_eq!(
                    MarkedTitle::from(raw_title.as_str()),
                    MarkedTitle::Marked {
                        browser_window: BrowserWindowId::from(window_number),
                        title: "Issues — Mozilla Firefox",
                    }
                );
            });
    }

    #[test]
    fn the_extensions_marker_for_window_17_decodes() {
        assert_eq!(
            MarkedTitle::from("\u{2063}\u{200C}\u{200B}\u{200C}\u{2063}Issues"),
            MarkedTitle::Marked {
                browser_window: BrowserWindowId::from(17),
                title: "Issues",
            }
        );
    }

    #[test]
    fn a_plain_title_stays_unmarked() {
        assert_eq!(
            MarkedTitle::from("Issues — Mozilla Firefox"),
            MarkedTitle::Unmarked {
                title: "Issues — Mozilla Firefox",
            }
        );
    }
}
