#[derive(Debug, Clone)]
pub struct RawFavicon {
    pub bytes: Vec<u8>,
    pub kind: FaviconKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaviconKind {
    Raster,
    Svg,
}

impl From<Vec<u8>> for RawFavicon {
    fn from(bytes: Vec<u8>) -> Self {
        let body = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
        let kind = match body.trim_ascii_start() {
            [b'<', ..] | [0x1f, 0x8b, ..] => FaviconKind::Svg,
            _ => FaviconKind::Raster,
        };
        Self { bytes, kind }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svg_markup_reads_as_svg() {
        assert_eq!(RawFavicon::from(b"<svg/>".to_vec()).kind, FaviconKind::Svg);
    }

    #[test]
    fn png_bytes_read_as_raster() {
        assert_eq!(
            RawFavicon::from(vec![0x89, b'P', b'N', b'G']).kind,
            FaviconKind::Raster
        );
    }
}
