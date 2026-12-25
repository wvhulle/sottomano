use std::fmt;

const MASK_CHARACTER: char = '\u{2022}';

#[derive(Clone, PartialEq, Eq)]
pub struct SecretText(String);

impl SecretText {
    #[must_use]
    pub fn masked(&self) -> String {
        self.0
            .chars()
            .map(|character| match character {
                '\n' => '\n',
                _ => MASK_CHARACTER,
            })
            .collect()
    }
}

impl fmt::Debug for SecretText {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SecretText(masked)")
    }
}

impl From<String> for SecretText {
    fn from(secret: String) -> Self {
        Self(secret)
    }
}

impl From<&SecretText> for String {
    fn from(secret: &SecretText) -> Self {
        secret.0.clone()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CopiedSecret {
    Text(SecretText),
    NotText,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_debug_output_holds_no_content() {
        let secret = SecretText::from("hunter2".to_owned());
        assert_eq!(format!("{secret:?}"), "SecretText(masked)");
    }

    #[test]
    fn the_mask_keeps_length_and_line_breaks() {
        let secret = SecretText::from("ab\ncde".to_owned());
        assert_eq!(
            secret.masked(),
            "\u{2022}\u{2022}\n\u{2022}\u{2022}\u{2022}"
        );
    }
}
