use std::env;
use std::path::Path;
use std::process::Command;

const DEFAULT_RELAY_BASE_URL: &str = "https://relay.getfacets.app";

fn main() {
    println!("cargo:rerun-if-env-changed=FACETS_RELAY_URL");
    refuse_relay_override_in_release();
    println!("cargo:rerun-if-env-changed=APPLE_TEAM_ID");
    println!("cargo:rerun-if-env-changed=APPLE_SIGNING_IDENTITY");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
        build_native_platform_unlock_key_library();
        build_native_recovery_phrase_library();
    }

    tauri_build::build();
}

fn build_native_recovery_phrase_library() {
    let helper_root = Path::new("../native/macos/recovery-phrase-helper");
    let recovery_source = helper_root
        .join("Sources")
        .join("FacetsRecoveryPhraseHelper")
        .join("FacetsRecoveryPhraseWindow.swift");
    let recovery_authority_source = helper_root
        .join("Sources")
        .join("FacetsRecoveryPhraseHelper")
        .join("FacetsRecoveryCeremonyAuthority.swift");
    let capture_protection_source = helper_root
        .join("Sources")
        .join("FacetsRecoveryPhraseHelper")
        .join("FacetsRecoveryPhraseCaptureProtection.swift");
    let manual_verification_source = helper_root
        .join("Sources")
        .join("FacetsRecoveryPhraseHelper")
        .join("FacetsManualVerificationWindow.swift");
    let device_link_source = helper_root
        .join("Sources")
        .join("FacetsRecoveryPhraseHelper")
        .join("FacetsDeviceLinkWindow.swift");
    let output_dir = Path::new(&env::var("OUT_DIR").expect("OUT_DIR should be set"))
        .join("native-recovery-phrase");
    let output_path = output_dir.join("libFacetsNativeRecoveryPhrase.a");

    println!("cargo:rerun-if-changed={}", recovery_source.display());
    println!(
        "cargo:rerun-if-changed={}",
        recovery_authority_source.display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        capture_protection_source.display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        manual_verification_source.display()
    );
    println!("cargo:rerun-if-changed={}", device_link_source.display());

    std::fs::create_dir_all(&output_dir)
        .expect("failed to create FacetsNativeRecoveryPhrase build directory");

    let status = Command::new("swiftc")
        .args([
            "-emit-library",
            "-static",
            "-parse-as-library",
            recovery_authority_source
                .to_str()
                .expect("native recovery ceremony authority source path should be UTF-8"),
            recovery_source
                .to_str()
                .expect("native recovery phrase source path should be UTF-8"),
            capture_protection_source
                .to_str()
                .expect("native recovery phrase capture protection source path should be UTF-8"),
            manual_verification_source
                .to_str()
                .expect("native manual verification source path should be UTF-8"),
            device_link_source
                .to_str()
                .expect("native device link source path should be UTF-8"),
            "-module-name",
            "FacetsNativeRecoveryPhrase",
            "-framework",
            "AppKit",
            "-framework",
            "AVFoundation",
            "-framework",
            "CoreImage",
            "-framework",
            "CoreMedia",
            "-framework",
            "CoreText",
            "-framework",
            "CoreVideo",
            "-framework",
            "PDFKit",
            "-framework",
            "UniformTypeIdentifiers",
            "-framework",
            "VideoToolbox",
            "-framework",
            "Vision",
            "-o",
            output_path
                .to_str()
                .expect("native recovery phrase output path should be UTF-8"),
        ])
        .status()
        .expect("failed to invoke swiftc for FacetsNativeRecoveryPhrase");

    if !status.success() {
        panic!("FacetsNativeRecoveryPhrase build failed with status {status}");
    }

    println!("cargo:rustc-link-search=native={}", output_dir.display());
    println!("cargo:rustc-link-lib=static=FacetsNativeRecoveryPhrase");
    println!("cargo:rustc-link-lib=framework=AppKit");
    println!("cargo:rustc-link-lib=framework=AVFoundation");
    println!("cargo:rustc-link-lib=framework=CoreImage");
    println!("cargo:rustc-link-lib=framework=CoreMedia");
    println!("cargo:rustc-link-lib=framework=CoreText");
    println!("cargo:rustc-link-lib=framework=CoreVideo");
    println!("cargo:rustc-link-lib=framework=Foundation");
    println!("cargo:rustc-link-lib=framework=PDFKit");
    println!("cargo:rustc-link-lib=framework=UniformTypeIdentifiers");
    println!("cargo:rustc-link-lib=framework=VideoToolbox");
    println!("cargo:rustc-link-lib=framework=Vision");
}

fn build_native_platform_unlock_key_library() {
    let helper_source =
        Path::new("../native/macos/platform-unlock-key").join("FacetsPlatformUnlockKey.swift");
    let output_dir = Path::new(&env::var("OUT_DIR").expect("OUT_DIR should be set"))
        .join("native-platform-unlock-key");
    let output_path = output_dir.join("libFacetsPlatformUnlockKey.a");

    println!("cargo:rerun-if-changed={}", helper_source.display());

    std::fs::create_dir_all(&output_dir)
        .expect("failed to create FacetsPlatformUnlockKey build directory");

    let status = Command::new("swiftc")
        .args([
            "-emit-library",
            "-static",
            "-parse-as-library",
            helper_source
                .to_str()
                .expect("native platform unlock key source path should be UTF-8"),
            "-module-name",
            "FacetsPlatformUnlockKey",
            "-framework",
            "CryptoKit",
            "-framework",
            "LocalAuthentication",
            "-framework",
            "Security",
            "-o",
            output_path
                .to_str()
                .expect("native platform unlock key output path should be UTF-8"),
        ])
        .status()
        .expect("failed to invoke swiftc for FacetsPlatformUnlockKey");

    if !status.success() {
        panic!("FacetsPlatformUnlockKey build failed with status {status}");
    }

    println!("cargo:rustc-link-search=native={}", output_dir.display());
    println!("cargo:rustc-link-lib=static=FacetsPlatformUnlockKey");
    println!("cargo:rustc-link-lib=framework=CryptoKit");
    println!("cargo:rustc-link-lib=framework=Foundation");
    println!("cargo:rustc-link-lib=framework=LocalAuthentication");
    println!("cargo:rustc-link-lib=framework=Security");
}

fn read_env_or_default(key: &str, default: &str) -> String {
    env::var(key)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| default.to_string())
}

fn refuse_relay_override_in_release() {
    let relay_base_url = read_env_or_default("FACETS_RELAY_URL", DEFAULT_RELAY_BASE_URL);
    if env::var("PROFILE").as_deref() == Ok("release") && relay_base_url != DEFAULT_RELAY_BASE_URL {
        panic!(
            "release desktop builds must use {DEFAULT_RELAY_BASE_URL}; unset FACETS_RELAY_URL before packaging"
        );
    }
}
