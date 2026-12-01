fn main() {
    use std::io::Write;
    if std::io::stdout()
        .lock()
        .write_all(facets_runtime::render_sync_courier_registry_map().as_bytes())
        .is_err()
    {
        panic!("sync-courier-map-stdout-write-failed");
    }
}
