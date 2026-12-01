use crate::{
    AsyncRelayLiveTransport, AsyncRelayTransport, EnsureRelayHistoryGenerationRequest,
    HttpRelayClient, PublishEnvelopeRequest, PublishEnvelopeResponse,
    ReadMlsArtifactsForDeviceRequest, ReadMlsArtifactsForDeviceResponse, RelayClientConfig,
    RelayClientError, RelayFailureClass, RelayLivePushMessage, RelaySubscription,
    RelayWebSocketClient, ReplayRequest, ReplayResponse, StreamHeadRequest, StreamHeadResponse,
};
#[cfg(any(test, feature = "test-support"))]
use crate::{RelayLiveTransport, RelayTransport};

pub struct CompositeRelayClient {
    config: RelayClientConfig,
    http: HttpRelayClient,
    websocket: Option<RelayWebSocketClient>,
    inbox_websocket: Option<RelayWebSocketClient>,
}

impl CompositeRelayClient {
    pub fn new(config: RelayClientConfig) -> Result<Self, RelayClientError> {
        let http = HttpRelayClient::new(config.clone())?;
        Ok(Self {
            config,
            http,
            websocket: None,
            inbox_websocket: None,
        })
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn connect_live(&mut self) -> Result<(), RelayClientError> {
        if self.websocket.is_none() {
            self.websocket = Some(RelayWebSocketClient::connect(
                self.config.without_account_credentials(),
            )?);
        }
        Ok(())
    }

    pub async fn connect_live_async(&mut self) -> Result<(), RelayClientError> {
        if self.websocket.is_none() {
            self.websocket = Some(
                RelayWebSocketClient::connect_async(self.config.without_account_credentials())
                    .await?,
            );
        }
        Ok(())
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn subscribe(&self, subscription: RelaySubscription) -> Result<(), RelayClientError> {
        let websocket = self
            .websocket
            .as_ref()
            .ok_or(RelayClientError::Disconnected)?;
        websocket.subscribe(subscription)
    }

    pub async fn subscribe_async(
        &mut self,
        subscription: RelaySubscription,
    ) -> Result<(), RelayClientError> {
        let websocket = self
            .websocket
            .as_mut()
            .ok_or(RelayClientError::Disconnected)?;
        websocket.subscribe_async(subscription).await
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn subscribe_inbox(&mut self) -> Result<(), RelayClientError> {
        if self.websocket.is_none() {
            return Err(RelayClientError::Disconnected);
        }
        if self.inbox_websocket.is_none() {
            self.inbox_websocket = Some(RelayWebSocketClient::connect(self.config.clone())?);
        }
        self.inbox_websocket
            .as_ref()
            .ok_or(RelayClientError::Disconnected)?
            .subscribe_inbox()
    }

    pub async fn subscribe_inbox_async(&mut self) -> Result<(), RelayClientError> {
        if self.websocket.is_none() {
            return Err(RelayClientError::Disconnected);
        }
        if self.inbox_websocket.is_none() {
            self.inbox_websocket =
                Some(RelayWebSocketClient::connect_async(self.config.clone()).await?);
        }
        self.inbox_websocket
            .as_mut()
            .ok_or(RelayClientError::Disconnected)?
            .subscribe_inbox_async()
            .await
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn unsubscribe(&self, subscription: RelaySubscription) -> Result<(), RelayClientError> {
        let websocket = self
            .websocket
            .as_ref()
            .ok_or(RelayClientError::Disconnected)?;
        websocket.unsubscribe(subscription)
    }

    pub async fn unsubscribe_async(
        &mut self,
        subscription: RelaySubscription,
    ) -> Result<(), RelayClientError> {
        let websocket = self
            .websocket
            .as_mut()
            .ok_or(RelayClientError::Disconnected)?;
        websocket.unsubscribe_async(subscription).await
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn try_next_live_push_message(
        &mut self,
    ) -> Result<Option<RelayLivePushMessage>, RelayClientError> {
        let websocket = self
            .websocket
            .as_mut()
            .ok_or(RelayClientError::Disconnected)?;
        if let Some(message) = websocket.try_next_live_push_message()? {
            return Ok(Some(message));
        }
        match self.inbox_websocket.as_mut() {
            Some(inbox) => inbox.try_next_live_push_message(),
            None => Ok(None),
        }
    }

    pub async fn publish_document_async(
        &mut self,
        request: PublishEnvelopeRequest,
        expected_history_generation: Option<String>,
    ) -> Result<PublishEnvelopeResponse, RelayClientError> {
        let websocket = self
            .websocket
            .as_mut()
            .ok_or(RelayClientError::Disconnected)?;
        websocket
            .publish_document_async(request, expected_history_generation)
            .await
    }

    pub async fn try_next_live_push_message_async(
        &mut self,
    ) -> Result<Option<RelayLivePushMessage>, RelayClientError> {
        let websocket = self
            .websocket
            .as_mut()
            .ok_or(RelayClientError::Disconnected)?;
        if let Some(message) = websocket.try_next_live_push_message_async().await? {
            return Ok(Some(message));
        }
        match self.inbox_websocket.as_mut() {
            Some(inbox) => inbox.try_next_live_push_message_async().await,
            None => Ok(None),
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn health(&mut self) -> Result<(), RelayClientError> {
        self.http.health()
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn ready(&mut self) -> Result<(), RelayClientError> {
        self.http.ready()
    }

    pub async fn health_async(&mut self) -> Result<(), RelayClientError> {
        self.http.health_async().await
    }

    pub async fn ready_async(&mut self) -> Result<(), RelayClientError> {
        self.http.ready_async().await
    }

    pub async fn read_device_mls_artifacts_via_http_async(
        &mut self,
        request: ReadMlsArtifactsForDeviceRequest,
    ) -> Result<ReadMlsArtifactsForDeviceResponse, RelayClientError> {
        self.http.read_mls_artifacts_for_device_async(request).await
    }
}

#[cfg(any(test, feature = "test-support"))]
impl RelayTransport for CompositeRelayClient {
    type Error = RelayClientError;

    fn publish(
        &mut self,
        request: PublishEnvelopeRequest,
    ) -> Result<PublishEnvelopeResponse, Self::Error> {
        self.http.publish(request)
    }

    fn head(&mut self, request: StreamHeadRequest) -> Result<StreamHeadResponse, Self::Error> {
        RelayTransport::head(&mut self.http, request)
    }
    fn replay(&mut self, request: ReplayRequest) -> Result<ReplayResponse, Self::Error> {
        self.http.replay(request)
    }

    fn classify_publish_error(&self, error: &Self::Error) -> RelayFailureClass {
        crate::classify_relay_client_error(error)
    }

    fn set_history_generation(&mut self, history_generation: Option<&str>) {
        RelayTransport::set_history_generation(&mut self.http, history_generation);
    }

    fn supports_history_generation(&self) -> bool {
        true
    }

    fn last_history_generation(&self) -> Option<&str> {
        RelayTransport::last_history_generation(&self.http)
    }
}

impl AsyncRelayTransport for CompositeRelayClient {
    type Error = RelayClientError;

    fn publish_async(
        &mut self,
        request: PublishEnvelopeRequest,
    ) -> futures_util::future::BoxFuture<'_, Result<PublishEnvelopeResponse, Self::Error>> {
        self.http.publish_async(request)
    }

    fn head_async(
        &mut self,
        request: StreamHeadRequest,
    ) -> futures_util::future::BoxFuture<'_, Result<StreamHeadResponse, Self::Error>> {
        self.http.head_async(request)
    }

    fn ensure_history_generation_async(
        &mut self,
        request: EnsureRelayHistoryGenerationRequest,
    ) -> futures_util::future::BoxFuture<'_, Result<(), Self::Error>> {
        self.http.ensure_history_generation_async(request)
    }
    fn replay_async(
        &mut self,
        request: ReplayRequest,
    ) -> futures_util::future::BoxFuture<'_, Result<ReplayResponse, Self::Error>> {
        self.http.replay_async(request)
    }

    fn classify_publish_error(&self, error: &Self::Error) -> RelayFailureClass {
        crate::classify_relay_client_error(error)
    }

    fn refused_as_relay_behind(&self, error: &Self::Error) -> bool {
        AsyncRelayTransport::refused_as_relay_behind(&self.http, error)
    }

    fn set_history_generation(&mut self, history_generation: Option<&str>) {
        AsyncRelayTransport::set_history_generation(&mut self.http, history_generation);
    }

    fn supports_history_generation(&self) -> bool {
        true
    }

    fn last_history_generation(&self) -> Option<&str> {
        AsyncRelayTransport::last_history_generation(&self.http)
    }
}

#[cfg(any(test, feature = "test-support"))]
impl RelayLiveTransport for CompositeRelayClient {
    fn connect_live(&mut self) -> Result<(), Self::Error> {
        Self::connect_live(self)
    }

    fn subscribe(&mut self, subscription: RelaySubscription) -> Result<(), Self::Error> {
        Self::subscribe(self, subscription)
    }

    fn subscribe_inbox(&mut self) -> Result<(), Self::Error> {
        Self::subscribe_inbox(self)
    }

    fn unsubscribe(&mut self, subscription: RelaySubscription) -> Result<(), Self::Error> {
        Self::unsubscribe(self, subscription)
    }

    fn try_next_live_push_message(&mut self) -> Result<Option<RelayLivePushMessage>, Self::Error> {
        Self::try_next_live_push_message(self)
    }
}

impl AsyncRelayLiveTransport for CompositeRelayClient {
    fn connect_live_async(
        &mut self,
    ) -> futures_util::future::BoxFuture<'_, Result<(), Self::Error>> {
        Box::pin(async move { Self::connect_live_async(self).await })
    }

    fn publish_document_async(
        &mut self,
        request: PublishEnvelopeRequest,
        expected_history_generation: Option<String>,
    ) -> futures_util::future::BoxFuture<'_, Result<PublishEnvelopeResponse, Self::Error>> {
        Box::pin(async move {
            Self::publish_document_async(self, request, expected_history_generation).await
        })
    }

    fn subscribe_async(
        &mut self,
        subscription: RelaySubscription,
    ) -> futures_util::future::BoxFuture<'_, Result<(), Self::Error>> {
        Box::pin(async move { Self::subscribe_async(self, subscription).await })
    }

    fn subscribe_inbox_async(
        &mut self,
    ) -> futures_util::future::BoxFuture<'_, Result<(), Self::Error>> {
        Box::pin(async move { Self::subscribe_inbox_async(self).await })
    }

    fn unsubscribe_async(
        &mut self,
        subscription: RelaySubscription,
    ) -> futures_util::future::BoxFuture<'_, Result<(), Self::Error>> {
        Box::pin(async move { Self::unsubscribe_async(self, subscription).await })
    }

    fn try_next_live_push_message_async(
        &mut self,
    ) -> futures_util::future::BoxFuture<'_, Result<Option<RelayLivePushMessage>, Self::Error>>
    {
        Box::pin(async move { Self::try_next_live_push_message_async(self).await })
    }
}
