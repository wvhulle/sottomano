use std::{
    error::Error as StdError,
    fmt::{Display, Formatter, Result as FmtResult},
    iter::successors,
    net::SocketAddr,
    time::Duration,
};

use reqwest::{
    Client, ClientBuilder, Method, Url,
    dns::{Addrs, Name, Resolve, Resolving},
    header::{CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue},
};
use serde::{Serialize, de::DeserializeOwned};
use tokio::{
    net::lookup_host,
    time::{error::Elapsed, timeout},
};

use super::{
    CONNECT_TIMEOUT, Error, HostResolutionFailure, REQUEST_TIMEOUT, RequestBody, Response,
    ResponseBody, decode, innermost_cause,
};

const RESOLVE_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug)]
struct UnresolvedHost {
    host: String,
    failure: HostResolutionFailure,
}

impl Display for UnresolvedHost {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        write!(
            formatter,
            "{} could not be resolved: {}",
            self.host, self.failure
        )
    }
}

impl StdError for UnresolvedHost {}

struct TimedHostResolver;

impl Resolve for TimedHostResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let host = name.as_str().to_owned();
        Box::pin(async move {
            let unresolved = |failure| UnresolvedHost {
                host: host.clone(),
                failure,
            };
            let addresses: Vec<SocketAddr> = timeout(
                RESOLVE_TIMEOUT,
                lookup_host((host.as_str(), 0)),
            )
            .await
            .map_err(|Elapsed { .. }| unresolved(HostResolutionFailure::TimedOut))?
            .inspect_err(|lookup_failure| {
                tracing::debug!(host = %host, error = %lookup_failure, "host lookup failed");
            })
            .map_err(|lookup_failure| {
                unresolved(HostResolutionFailure::LookupFailed(lookup_failure.kind()))
            })?
            .collect();
            if addresses.is_empty() {
                return Err(unresolved(HostResolutionFailure::NoAddresses).into());
            }
            let resolved: Addrs = Box::new(addresses.into_iter());
            Ok(resolved)
        })
    }
}

#[derive(Debug, Clone)]
enum ClientBuild {
    Built(Client),
    Failed,
}

#[derive(Debug, Clone)]
pub struct HttpJsonClient {
    client_build: ClientBuild,
}

struct RequestTarget {
    url: Url,
    host: String,
}

impl RequestTarget {
    fn parsed(url: &str) -> Result<Self, Error> {
        let url = Url::parse(url).map_err(|_| Error::Url(url.to_owned()))?;
        let host = url
            .host_str()
            .ok_or_else(|| Error::Url(url.to_string()))?
            .to_owned();
        Ok(Self { url, host })
    }

    fn send_failure(&self, failure: &reqwest::Error) -> Error {
        let unresolved_host = successors(Some(failure as &(dyn StdError + 'static)), |&cause| {
            cause.source()
        })
        .find_map(|cause| cause.downcast_ref::<UnresolvedHost>());
        match unresolved_host {
            Some(unresolved_host) => Error::HostNotResolved {
                host: unresolved_host.host.clone(),
                failure: unresolved_host.failure,
            },
            None => Error::Unreachable {
                host: self.host.clone(),
                detail: innermost_cause(failure),
            },
        }
    }
}

struct FetchedBytes {
    status: u16,
    headers: HeaderMap,
    body_bytes: Vec<u8>,
}

fn header_map(headers: &[(&str, &str)]) -> Result<HeaderMap, Error> {
    let mut header_map = HeaderMap::with_capacity(headers.len() + 1);
    for (name, value) in headers {
        header_map.insert(
            HeaderName::from_bytes(name.as_bytes())
                .map_err(|_| Error::Header((*name).to_owned()))?,
            HeaderValue::from_str(value).map_err(|_| Error::Header((*name).to_owned()))?,
        );
    }
    Ok(header_map)
}

impl Default for HttpJsonClient {
    fn default() -> Self {
        let client_build = match ClientBuilder::new()
            .connect_timeout(CONNECT_TIMEOUT)
            .dns_resolver(TimedHostResolver)
            .build()
        {
            Ok(client) => ClientBuild::Built(client),
            Err(build_failure) => {
                tracing::warn!(error = %build_failure, "http client setup failed");
                ClientBuild::Failed
            }
        };
        Self { client_build }
    }
}

impl HttpJsonClient {
    fn reused_client(&self) -> Result<&Client, Error> {
        match &self.client_build {
            ClientBuild::Built(client) => Ok(client),
            ClientBuild::Failed => Err(Error::ClientSetup),
        }
    }

    async fn fetched(
        &self,
        method: Method,
        url: &str,
        header_map: HeaderMap,
        request_body: RequestBody<'_>,
    ) -> Result<FetchedBytes, Error> {
        let target = RequestTarget::parsed(url)?;
        let mut request_builder = self
            .reused_client()?
            .request(method, target.url.clone())
            .headers(header_map);
        if let RequestBody::Json(body) = request_body {
            request_builder = request_builder
                .header(CONTENT_TYPE, "application/json")
                .body(serde_json::to_vec(body).map_err(|error| Error::Body(error.to_string()))?);
        }
        let answered = async {
            let response = request_builder
                .send()
                .await
                .map_err(|failure| target.send_failure(&failure))?;
            let status = response.status().as_u16();
            let headers = response.headers().clone();
            let body_bytes = response
                .bytes()
                .await
                .map_err(|error| Error::Body(innermost_cause(&error)))?
                .to_vec();
            Ok(FetchedBytes {
                status,
                headers,
                body_bytes,
            })
        };
        timeout(REQUEST_TIMEOUT, answered)
            .await
            .map_err(|Elapsed { .. }| Error::TimedOut {
                host: target.host.clone(),
                after: REQUEST_TIMEOUT,
            })?
    }

    async fn request(
        &self,
        method: Method,
        url: &str,
        headers: &[(&str, &str)],
        request_body: RequestBody<'_>,
    ) -> Result<Response, Error> {
        let fetched = self
            .fetched(method, url, header_map(headers)?, request_body)
            .await?;
        Ok(Response {
            status: fetched.status,
            headers: fetched.headers,
            body: serde_json::from_slice(&fetched.body_bytes)
                .inspect_err(|parse_failure| {
                    tracing::debug!(url, error = %parse_failure, "http body is not json");
                })
                .map_or(ResponseBody::NotJson, ResponseBody::Json),
        })
    }

    pub async fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<Response, Error> {
        self.request(Method::GET, url, headers, RequestBody::Empty)
            .await
    }

    pub async fn post_json(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        body: &impl Serialize,
    ) -> Result<Response, Error> {
        let json_body =
            serde_json::to_value(body).map_err(|error| Error::Body(error.to_string()))?;
        self.request(Method::POST, url, headers, RequestBody::Json(&json_body))
            .await
    }

    pub async fn get_json<T: DeserializeOwned>(
        &self,
        url: &str,
        headers: &[(&str, &str)],
    ) -> Result<T, Error> {
        let response = self.get(url, headers).await?;
        if response.status != 200 {
            return Err(Error::status(response.status, response.body));
        }
        decode(response.body)
    }

    pub async fn get_text(&self, url: &str) -> Result<String, Error> {
        let fetched = self
            .fetched(Method::GET, url, HeaderMap::new(), RequestBody::Empty)
            .await?;
        let body = String::from_utf8(fetched.body_bytes)
            .map_err(|error| Error::Body(error.to_string()))?;
        if !(200..300).contains(&fetched.status) {
            return Err(Error::status(
                fetched.status,
                serde_json::from_str(&body)
                    .inspect_err(|parse_failure| {
                        tracing::debug!(
                            url,
                            status = fetched.status,
                            error = %parse_failure,
                            "http failure body is not json"
                        );
                    })
                    .map_or(ResponseBody::NotJson, ResponseBody::Json),
            ));
        }
        if body.trim().is_empty() {
            return Err(Error::Empty);
        }
        Ok(body)
    }
}
