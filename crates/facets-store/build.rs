use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let manifest_dir =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"));
    let mut generated = String::new();
    for (constant, directory) in [
        ("MAIN_STORE_MIGRATIONS", "migrations"),
        ("VAULT_BOOTSTRAP_MIGRATIONS", "migrations/vault_bootstrap"),
    ] {
        let directory = manifest_dir.join(directory);
        println!("cargo:rerun-if-changed={}", directory.display());
        let mut names = fs::read_dir(&directory)
            .expect("migration directory should list")
            .map(|entry| {
                entry
                    .expect("migration entry should read")
                    .file_name()
                    .into_string()
                    .expect("migration names are UTF-8")
            })
            .filter(|name| name.ends_with(".sql"))
            .collect::<Vec<_>>();
        names.sort();
        let entries: String = names
            .iter()
            .enumerate()
            .map(|(index, name)| {
                let (version, path) = (index + 1, directory.join(name));
                format!("    Migration {{ version: {version}, name: {name:?}, sql: include_str!({path:?}) }},\n")
            })
            .collect();
        generated += &format!("const {constant}: &[Migration] = &[\n{entries}];\n");
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"))
        .join("store_migrations.rs");
    fs::write(out, generated).expect("generated migration list should write");
}
