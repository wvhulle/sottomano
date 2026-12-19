use std::collections::HashMap;

use data_url::DataUrl;
use futures::{StreamExt, stream};
use sottomano_app_integration::browser::firefox::favicons::RawFavicon;

const FAVICON_FETCHES_IN_FLIGHT: usize = 8;

#[derive(Debug, thiserror::Error)]
enum FaviconFetchFailure {
    #[error("unreadable data url")]
    UnreadableDataUrl,
    #[error("download: {0}")]
    Download(#[from] reqwest::Error),
    #[error("neither a data nor an http url")]
    UnsupportedScheme,
}

fn decode_data_url(favicon_url: &str) -> Result<Vec<u8>, FaviconFetchFailure> {
    let data_url =
        DataUrl::process(favicon_url).map_err(|_| FaviconFetchFailure::UnreadableDataUrl)?;
    let (favicon_bytes, _) = data_url
        .decode_to_vec()
        .map_err(|_| FaviconFetchFailure::UnreadableDataUrl)?;
    Ok(favicon_bytes)
}

async fn fetch_favicon_bytes(
    http_client: &reqwest::Client,
    favicon_url: &str,
) -> Result<Vec<u8>, FaviconFetchFailure> {
    if favicon_url.starts_with("data:") {
        return decode_data_url(favicon_url);
    }
    if !(favicon_url.starts_with("https://") || favicon_url.starts_with("http://")) {
        return Err(FaviconFetchFailure::UnsupportedScheme);
    }
    Ok(http_client
        .get(favicon_url)
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?
        .to_vec())
}

pub async fn fetch_favicons(favicon_urls: Vec<String>) -> HashMap<String, RawFavicon> {
    let http_client = reqwest::Client::new();
    stream::iter(favicon_urls)
        .map(|favicon_url| {
            let http_client = &http_client;
            async move {
                match fetch_favicon_bytes(http_client, &favicon_url).await {
                    Ok(favicon_bytes) => Some((favicon_url, RawFavicon::from(favicon_bytes))),
                    Err(fetch_failure) => {
                        tracing::debug!(favicon_url, error = %fetch_failure, "favicon unavailable");
                        None
                    }
                }
            }
        })
        .buffer_unordered(FAVICON_FETCHES_IN_FLIGHT)
        .filter_map(|fetched| async move { fetched })
        .collect()
        .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_data_url_decodes_to_its_bytes() {
        assert_eq!(
            decode_data_url("data:image/svg+xml;base64,PHN2Zy8+").unwrap(),
            b"<svg/>"
        );
    }

    #[test]
    fn percent_encoded_data_url_decodes_to_its_bytes() {
        assert_eq!(
            decode_data_url("data:image/svg+xml,%3Csvg/%3E").unwrap(),
            b"<svg/>"
        );
    }
}
