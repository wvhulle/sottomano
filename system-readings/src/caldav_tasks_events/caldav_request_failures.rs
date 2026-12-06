use http::StatusCode;
use libdav::dav::{FindCurrentUserPrincipalError, RequestError, ResolveContextPathError};

use crate::caldav_tasks_events::caldav_webdav_requests::{CaldavClientFailure, CaldavRequestError};

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum CaldavRequestFailure {
    #[error("http response stream broke off")]
    ResponseStreamBroken,
    #[error("cannot connect to the server")]
    ConnectFailed,
    #[error("http client failed to send the request")]
    SendFailed,
    #[error("parsing XML response: {0}")]
    MalformedXml(roxmltree::Error),
    #[error("http request returned {0}")]
    BadStatus(StatusCode),
    #[error("request cannot be built from the given input")]
    InvalidRequestInput,
    #[error("server response holds invalid data")]
    InvalidResponse,
    #[error("server precondition failed")]
    PreconditionFailed,
    #[error("redirect response lacks a Location header")]
    MissingLocation,
    #[error("redirect Location is not a valid address")]
    BadLocation,
    #[error("too many redirections")]
    TooManyRedirects,
}

impl From<RequestError<CaldavClientFailure>> for CaldavRequestFailure {
    fn from(request_error: RequestError<CaldavClientFailure>) -> Self {
        match request_error {
            RequestError::Http(_) => Self::ResponseStreamBroken,
            RequestError::Client(client_failure) if client_failure.is_connect() => {
                Self::ConnectFailed
            }
            RequestError::Client(_) => Self::SendFailed,
        }
    }
}

impl From<CaldavRequestError> for CaldavRequestFailure {
    fn from(webdav_error: CaldavRequestError) -> Self {
        match webdav_error {
            CaldavRequestError::Request(request_error) => Self::from(request_error),
            CaldavRequestError::Xml(xml_error) => Self::MalformedXml(xml_error),
            CaldavRequestError::BadStatusCode(status) => Self::BadStatus(status),
            CaldavRequestError::InvalidInput(_) => Self::InvalidRequestInput,
            CaldavRequestError::InvalidResponse(_) => Self::InvalidResponse,
            CaldavRequestError::PreconditionFailed(_) => Self::PreconditionFailed,
        }
    }
}

impl From<ResolveContextPathError<CaldavClientFailure>> for CaldavRequestFailure {
    fn from(resolve_error: ResolveContextPathError<CaldavClientFailure>) -> Self {
        match resolve_error {
            ResolveContextPathError::BadInput(_) => Self::InvalidRequestInput,
            ResolveContextPathError::Request(request_error) => Self::from(request_error),
            ResolveContextPathError::MissingLocation => Self::MissingLocation,
            ResolveContextPathError::BadLocation(_) => Self::BadLocation,
            ResolveContextPathError::BadStatusCode(status) => Self::BadStatus(status),
            ResolveContextPathError::TooManyRedirects => Self::TooManyRedirects,
        }
    }
}

impl From<FindCurrentUserPrincipalError<CaldavClientFailure>> for CaldavRequestFailure {
    fn from(lookup_error: FindCurrentUserPrincipalError<CaldavClientFailure>) -> Self {
        match lookup_error {
            FindCurrentUserPrincipalError::RequestError(webdav_error) => Self::from(webdav_error),
            FindCurrentUserPrincipalError::InvalidInput(_) => Self::InvalidRequestInput,
        }
    }
}
