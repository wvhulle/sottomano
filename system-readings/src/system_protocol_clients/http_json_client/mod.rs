use crate::network_connectivity::internet_connectivity_gate::InternetUnreachable;
mod tcp_json_client;
mod unix_socket_json_client;

use std::{
    error::Error as StdError,
    fmt::{Display, Formatter, Result as FmtResult},
    io,
    iter::successors,
    time::Duration,
};

use reqwest::header::HeaderMap;
use serde::{Deserialize, Deserializer, de::DeserializeOwned};
use serde_json::Value;
use uom::si::{f64::Ratio, ratio::percent};

pub use self::{tcp_json_client::HttpJsonClient, unix_socket_json_client::UnixSocketJsonClient};
use crate::SourcePresence;

#[derive(Debug, Clone, Copy)]
pub enum RequestBody<'body> {
    Empty,
    Json(&'body Value),
}

pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);
pub const TOO_MANY_REQUESTS_STATUS: u16 = 429;
pub const SERVER_ERROR_STATUS: u16 = 500;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Url(String),
    Header(String),
    ClientSetup,
    HostNotResolved {
        host: String,
        failure: HostResolutionFailure,
    },
    TimedOut {
        host: String,
        after: Duration,
    },
    Unreachable {
        host: String,
        detail: String,
    },
    Body(String),
    Empty,
    Offline(InternetUnreachable),
    Status {
        status: u16,
        message: StatusExplanation,
    },
    Decode(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostResolutionFailure {
    TimedOut,
    LookupFailed(io::ErrorKind),
    NoAddresses,
}

impl Display for HostResolutionFailure {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        match self {
            HostResolutionFailure::TimedOut => write!(formatter, "the lookup timed out"),
            HostResolutionFailure::LookupFailed(error_kind) => {
                write!(formatter, "the lookup failed: {error_kind}")
            }
            HostResolutionFailure::NoAddresses => write!(formatter, "it has no addresses"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatusExplanation {
    Stated(String),
    Unexplained,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResponseBody {
    Json(Value),
    NotJson,
}

impl Error {
    #[must_use]
    pub fn status(status: u16, body: ResponseBody) -> Self {
        Error::Status {
            status,
            message: failure_message(body),
        }
    }
}

#[must_use]
pub fn failure_message(body: ResponseBody) -> StatusExplanation {
    decode::<FailureExplanation>(body)
        .inspect_err(|decode_failure| {
            tracing::debug!(error = %decode_failure, "http failure body carries no explanation");
        })
        .map_or(StatusExplanation::Unexplained, |explanation| {
            StatusExplanation::Stated(String::from(explanation))
        })
}

#[derive(Deserialize)]
#[serde(untagged)]
enum FailureExplanation {
    Wrapped {
        error: Box<FailureExplanation>,
    },
    Stated {
        #[serde(alias = "reason")]
        message: String,
    },
}

impl From<FailureExplanation> for String {
    fn from(explanation: FailureExplanation) -> Self {
        match explanation {
            FailureExplanation::Wrapped { error } => String::from(*error),
            FailureExplanation::Stated { message } => message,
        }
    }
}

impl Display for Error {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        match self {
            Error::Url(url) => write!(formatter, "invalid address {url}"),
            Error::Header(name) => write!(formatter, "invalid header {name}"),
            Error::ClientSetup => write!(formatter, "http client setup failed"),
            Error::HostNotResolved { host, failure } => {
                write!(formatter, "{host} could not be resolved: {failure}")
            }
            Error::TimedOut { host, after } => {
                write!(
                    formatter,
                    "{host} did not answer within {} s",
                    after.as_secs()
                )
            }
            Error::Unreachable { host, detail } => {
                write!(formatter, "{host} is unreachable: {detail}")
            }
            Error::Body(detail) => write!(formatter, "unreadable response: {detail}"),
            Error::Empty => write!(formatter, "empty response"),
            Error::Offline(reason) => write!(formatter, "{reason}"),
            Error::Status {
                status,
                message: StatusExplanation::Stated(message),
            } => write!(formatter, "{message} (HTTP {status})"),
            Error::Status {
                status,
                message: StatusExplanation::Unexplained,
            } => write!(formatter, "HTTP {status}"),
            Error::Decode(detail) => write!(formatter, "unexpected response: {detail}"),
        }
    }
}

impl StdError for Error {}

pub fn deserialize_percent_ratio<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Ratio, D::Error> {
    f64::deserialize(deserializer).map(Ratio::new::<percent>)
}

pub struct Response {
    pub status: u16,
    pub headers: HeaderMap,
    pub body: ResponseBody,
}

impl Response {
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).and_then(|value| {
            value
                .to_str()
                .inspect_err(|text_failure| {
                    tracing::warn!(
                        header = name,
                        error = %text_failure,
                        "http header is not visible ascii"
                    );
                })
                .ok()
        })
    }
}

pub fn decode<T: DeserializeOwned>(body: ResponseBody) -> Result<T, Error> {
    let json_value = match body {
        ResponseBody::Json(json_value) => json_value,
        ResponseBody::NotJson => Value::Null,
    };
    serde_json::from_value(json_value).map_err(|error| Error::Decode(error.to_string()))
}

fn innermost_cause(failure: &(dyn StdError + 'static)) -> String {
    successors(Some(failure), |&cause| cause.source())
        .last()
        .map_or_else(|| failure.to_string(), ToString::to_string)
}

impl From<InternetUnreachable> for Error {
    fn from(reason: InternetUnreachable) -> Self {
        Error::Offline(reason)
    }
}

impl From<Error> for SourcePresence {
    fn from(_failure: Error) -> Self {
        SourcePresence::Present
    }
}
