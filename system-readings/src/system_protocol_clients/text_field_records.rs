use serde::de::DeserializeOwned;
pub use serde_json::Error as TextFieldDecodeError;
use serde_json::Value;

pub fn decode_text_fields<
    Record: DeserializeOwned,
    FieldName: Into<String>,
    FieldText: Into<String>,
>(
    text_fields: impl IntoIterator<Item = (FieldName, FieldText)>,
) -> Result<Record, TextFieldDecodeError> {
    serde_json::from_value(Value::Object(
        text_fields
            .into_iter()
            .map(|(name, text)| (name.into(), Value::String(text.into())))
            .collect(),
    ))
}
