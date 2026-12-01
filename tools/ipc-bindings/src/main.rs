fn main() {
    facets_ipc_bindings::run(std::env::args().skip(1)).unwrap_or_else(|error| panic!("{error}"));
}
