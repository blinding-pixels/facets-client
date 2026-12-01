fn main() {
    use std::io::Write;
    let Ok(contract) = facets_sync::render_sync_ordering_contract_json() else {
        panic!("sync-ordering-contract-serialize-failed");
    };
    if std::io::stdout()
        .lock()
        .write_all(contract.as_bytes())
        .is_err()
    {
        panic!("sync-ordering-contract-stdout-write-failed");
    }
}
