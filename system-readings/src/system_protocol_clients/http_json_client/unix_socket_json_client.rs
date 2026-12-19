use std::path::Path;

use reqwest::{Client, ClientBuilder, Method, header::CONTENT_TYPE};
use serde::de::DeserializeOwned;
use tokio::time::{error::Elapsed, timeout};

use super::{
    CONNECT_TIMEOUT, Error, REQUEST_TIMEOUT, RequestBody, ResponseBody, decode, innermost_cause,
};

#[derive(Debug, Clone)]
enum ClientBuild {
    Built(Client),
    Failed,
}

#[derive(Debug, Clone)]
pub struct UnixSocketJsonClient {
    client_build: ClientBuild,
    socket_label: String,
}

struct UnixSocketReply {
    status: u16,
    body: ResponseBody,
}

impl UnixSocketJsonClient {
    #[must_use]
    pub fn new(socket_path: &Path) -> Self {
        let client_build = match ClientBuilder::new()
            .connect_timeout(CONNECT_TIMEOUT)
            .unix_socket(socket_path)
            .build()
        {
            Ok(client) => ClientBuild::Built(client),
            Err(build_failure) => {
                tracing::warn!(
                    socket = %socket_path.display(),
                    error = %build_failure,
                    "http client setup failed"
                );
                ClientBuild::Failed
            }
        };
        Self {
            client_build,
            socket_label: socket_path.display().to_string(),
        }
    }

    fn reused_client(&self) -> Result<&Client, Error> {
        match &self.client_build {
            ClientBuild::Built(client) => Ok(client),
            ClientBuild::Failed => Err(Error::ClientSetup),
        }
    }

    async fn exchanged(
        &self,
        method: Method,
        url: &str,
        request_body: RequestBody<'_>,
    ) -> Result<UnixSocketReply, Error> {
        let socket_label = &self.socket_label;
        let reused_client = self.reused_client()?;
        let answered = async {
            let request = reused_client.request(method, url);
            let request = match request_body {
                RequestBody::Json(json_body) => {
                    request.header(CONTENT_TYPE, "application/json").body(
                        serde_json::to_vec(json_body)
                            .map_err(|error| Error::Body(error.to_string()))?,
                    )
                }
                RequestBody::Empty => request,
            };
            let response = request.send().await.map_err(|failure| Error::Unreachable {
                host: socket_label.clone(),
                detail: innermost_cause(&failure),
            })?;
            let status = response.status().as_u16();
            let body_bytes = response
                .bytes()
                .await
                .map_err(|error| Error::Body(innermost_cause(&error)))?;
            Ok(UnixSocketReply {
                status,
                body: serde_json::from_slice(&body_bytes)
                    .inspect_err(|parse_failure| {
                        tracing::debug!(
                            url,
                            socket = %socket_label,
                            error = %parse_failure,
                            "http body over unix socket is not json"
                        );
                    })
                    .map_or(ResponseBody::NotJson, ResponseBody::Json),
            })
        };
        timeout(REQUEST_TIMEOUT, answered)
            .await
            .map_err(|Elapsed { .. }| Error::TimedOut {
                host: socket_label.clone(),
                after: REQUEST_TIMEOUT,
            })?
    }

    pub async fn get_json<T: DeserializeOwned>(&self, url: &str) -> Result<T, Error> {
        let reply = self.exchanged(Method::GET, url, RequestBody::Empty).await?;
        if reply.status != 200 {
            return Err(Error::status(reply.status, reply.body));
        }
        decode(reply.body)
    }

    pub async fn post(&self, url: &str) -> Result<u16, Error> {
        let reply = self
            .exchanged(Method::POST, url, RequestBody::Empty)
            .await?;
        if reply.status >= 400 {
            return Err(Error::status(reply.status, reply.body));
        }
        Ok(reply.status)
    }

    pub async fn put(&self, url: &str, request_body: RequestBody<'_>) -> Result<u16, Error> {
        let reply = self.exchanged(Method::PUT, url, request_body).await?;
        if reply.status >= 400 {
            return Err(Error::status(reply.status, reply.body));
        }
        Ok(reply.status)
    }
}
