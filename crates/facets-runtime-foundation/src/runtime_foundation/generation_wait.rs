pub async fn changed_generation(
    notify: &tokio::sync::Notify,
    generation: impl Fn() -> u64,
    observed_generation: u64,
) -> u64 {
    loop {
        let notified = notify.notified();
        tokio::pin!(notified);
        notified.as_mut().enable();
        let generation = generation();
        if generation != observed_generation {
            return generation;
        }
        notified.await;
    }
}
