use std::time::Duration;

use reqwest::IntoUrl;
use tokio_tungstenite::{
    connect_async_tls_with_config,
    tungstenite::{client::IntoClientRequest, error::TlsError, handshake::client::Response, Error},
    Connector, MaybeTlsStream, WebSocketStream,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RelayDestination {
    follow_redirects: bool,
    timeout: Option<Duration>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RelayAnswerer {
    Relay,
    ObjectStorage,
}

impl RelayDestination {
    pub const RELAY: Self = Self {
        follow_redirects: true,
        timeout: None,
    };

    pub const fn relay_within(timeout: Duration) -> Self {
        Self {
            follow_redirects: true,
            timeout: Some(timeout),
        }
    }

    pub const fn object_storage_within(timeout: Duration) -> Self {
        Self {
            follow_redirects: false,
            timeout: Some(timeout),
        }
    }

    const fn answerer(self) -> RelayAnswerer {
        match self.follow_redirects {
            true => RelayAnswerer::Relay,
            false => RelayAnswerer::ObjectStorage,
        }
    }

    pub fn connect(self) -> reqwest::Result<RelayHttp> {
        let builder =
            reqwest::Client::builder().default_headers(crate::relay_client_default_headers());
        let builder = match self.follow_redirects {
            true => builder,
            false => builder.redirect(reqwest::redirect::Policy::none()),
        };
        match self.timeout {
            Some(timeout) => builder.timeout(timeout),
            None => builder,
        }
        .build()
        .map(|client| RelayHttp(client, self.answerer()))
    }

    pub fn connect_blocking(self) -> reqwest::Result<BlockingRelayHttp> {
        let builder = reqwest::blocking::Client::builder()
            .default_headers(crate::relay_client_default_headers());
        let builder = match self.follow_redirects {
            true => builder,
            false => builder.redirect(reqwest::redirect::Policy::none()),
        };
        match self.timeout {
            Some(timeout) => builder.timeout(timeout),
            None => builder,
        }
        .build()
        .map(|client| BlockingRelayHttp(client, self.answerer()))
    }
}

#[derive(Clone)]
pub struct RelayHttp(reqwest::Client, RelayAnswerer);

impl RelayHttp {
    pub fn get(&self, url: impl IntoUrl) -> reqwest::RequestBuilder {
        self.0.get(url)
    }

    pub fn post(&self, url: impl IntoUrl) -> reqwest::RequestBuilder {
        self.0.post(url)
    }

    pub fn put(&self, url: impl IntoUrl) -> reqwest::RequestBuilder {
        self.0.put(url)
    }

    pub async fn exchange(
        &self,
        request: reqwest::RequestBuilder,
    ) -> reqwest::Result<reqwest::Response> {
        let response = self.0.execute(request.build()?).await?;
        if self.1 == RelayAnswerer::Relay {
            super::client_protocol_notice::observe_reqwest_answer(
                response.status(),
                response.headers(),
            );
        }
        Ok(response)
    }
}

#[derive(Clone)]
pub struct BlockingRelayHttp(reqwest::blocking::Client, RelayAnswerer);

impl BlockingRelayHttp {
    pub fn get(&self, url: impl IntoUrl) -> reqwest::blocking::RequestBuilder {
        self.0.get(url)
    }

    pub fn post(&self, url: impl IntoUrl) -> reqwest::blocking::RequestBuilder {
        self.0.post(url)
    }

    pub fn put(&self, url: impl IntoUrl) -> reqwest::blocking::RequestBuilder {
        self.0.put(url)
    }

    pub fn delete(&self, url: impl IntoUrl) -> reqwest::blocking::RequestBuilder {
        self.0.delete(url)
    }

    pub fn exchange(
        &self,
        request: reqwest::blocking::RequestBuilder,
    ) -> reqwest::Result<reqwest::blocking::Response> {
        let response = self.0.execute(request.build()?)?;
        if self.1 == RelayAnswerer::Relay {
            super::client_protocol_notice::observe_reqwest_answer(
                response.status(),
                response.headers(),
            );
        }
        Ok(response)
    }
}

pub(crate) type RelaySocket = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;

pub(crate) async fn dial_relay_websocket(
    request: impl IntoClientRequest + Unpin,
) -> Result<(RelaySocket, Response), Error> {
    match facets_crypto::relay_tls_client_config() {
        Ok(config) => {
            connect_async_tls_with_config(request, None, false, Some(Connector::Rustls(config)))
                .await
        }
        Err(error) => Err(TlsError::from(error).into()),
    }
}
