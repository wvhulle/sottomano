use wl_clipboard_rs::copy::{Error, MimeType, Options, Source};

pub fn write(text: &str) -> Result<(), Error> {
    if text.is_empty() {
        return Ok(());
    }
    let mut copy_options = Options::new();
    copy_options.trim_newline(true);
    copy_options.copy(Source::Bytes(text.as_bytes().into()), MimeType::Text)
}
