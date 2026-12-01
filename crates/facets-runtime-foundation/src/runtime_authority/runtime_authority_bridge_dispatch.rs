use super::teardown_gate::{RuntimeStoreAccessGate, StoreAccessTicket};
use crate::bootstrap::main_store_access::{MainStoreAccessError, MainStoreHandle};
use std::cell::RefCell;
use std::future::Future;
use std::sync::Arc;

thread_local! {
    static DISPATCH_AUTHORITY: RefCell<Option<LocalBridgeDispatchAuthority>> = const { RefCell::new(None) };
}

#[derive(Clone)]
pub struct LocalBridgeDispatchAuthority {
    store: Arc<MainStoreHandle>,
    gate: RuntimeStoreAccessGate,
    generation: u64,
}

struct DispatchAuthorityRestore(Option<LocalBridgeDispatchAuthority>);

impl Drop for DispatchAuthorityRestore {
    fn drop(&mut self) {
        DISPATCH_AUTHORITY.with(|authority| *authority.borrow_mut() = self.0.take());
    }
}

impl LocalBridgeDispatchAuthority {
    pub fn new(store: Arc<MainStoreHandle>, gate: RuntimeStoreAccessGate, generation: u64) -> Self {
        Self {
            store,
            gate,
            generation,
        }
    }

    pub fn current_local_bridge_dispatch_authority() -> Option<Self> {
        DISPATCH_AUTHORITY.with(|authority| authority.borrow().clone())
    }

    pub fn store_access_generation_for_dispatch(&self, store: &MainStoreHandle) -> Option<u64> {
        std::ptr::eq(self.store.as_ref(), store).then_some(self.generation)
    }

    pub fn with_current_authority<T>(&self, action: impl FnOnce() -> T) -> T {
        let _restore = DispatchAuthorityRestore(
            DISPATCH_AUTHORITY.with(|authority| authority.replace(Some(self.clone()))),
        );
        action()
    }

    pub async fn scope<T>(&self, action: impl Future<Output = T>) -> T {
        let mut action = std::pin::pin!(action);
        std::future::poll_fn(|context| {
            self.with_current_authority(|| action.as_mut().poll(context))
        })
        .await
    }

    pub fn capture_current<T, F: FnOnce() -> T + Send>(action: F) -> impl FnOnce() -> T + Send {
        let authority = Self::current_local_bridge_dispatch_authority();
        move || match authority {
            Some(authority) => authority.with_current_authority(action),
            None => action(),
        }
    }

    pub fn capture_current_future<F: Future>(action: F) -> impl Future<Output = F::Output> {
        let authority = Self::current_local_bridge_dispatch_authority();
        async move {
            match authority {
                Some(authority) => authority.scope(action).await,
                None => action.await,
            }
        }
    }

    pub fn generation_is_open(&self) -> bool {
        self.gate.store_access_generation_is_open(self.generation)
    }

    pub(crate) fn enter_current_store_access(
        store: &MainStoreHandle,
    ) -> Result<Option<StoreAccessTicket>, MainStoreAccessError> {
        DISPATCH_AUTHORITY.with(|authority| {
            let authority = authority.borrow();
            match authority.as_ref() {
                Some(authority) => authority
                    .store_access_generation_for_dispatch(store)
                    .and_then(|generation| {
                        authority.gate.enter_store_access_in_generation(generation)
                    })
                    .map(Some)
                    .ok_or(MainStoreAccessError::Locked),
                None => Ok(None),
            }
        })
    }
}
