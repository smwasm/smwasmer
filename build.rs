#[cfg(feature = "cranelift")]
#[path = "src/backend/pulley_interpreter/opcode_spec.rs"]
mod pulley_ops;

#[cfg(feature = "cranelift")]
#[path = "src/backend/codegen_shared/lib.rs"]
mod cranelift_codegen_shared;

#[cfg(feature = "cranelift")]
#[path = "src/support/cranelift/codegen/meta/src/lib.rs"]
mod cranelift_codegen_meta;

#[cfg(feature = "cranelift")]
#[path = "src/support/cranelift/assembler-x64/meta/src/lib.rs"]
mod cranelift_assembler_x64_meta;

#[cfg(feature = "cranelift")]
#[path = "src/support/cranelift/isle/isle/src/lib.rs"]
mod cranelift_isle;

#[cfg(feature = "cranelift")]
#[path = "src/support/cranelift/srcgen/src/lib.rs"]
mod cranelift_srcgen;

#[cfg(feature = "cranelift")]
#[path = "src/backend/generate.rs"]
mod cranelift_generate;

use std::str;

fn main() {
    println!("cargo:rustc-check-cfg=cfg(arc_try_new)");
    println!("cargo:rustc-check-cfg=cfg(pulley_disable_interp_simd)");
    println!("cargo:rustc-check-cfg=cfg(pulley_tail_calls)");
    println!("cargo:rustc-check-cfg=cfg(pulley_assume_llvm_makes_tail_calls)");
    for arch in ["x86", "arm64", "s390x", "riscv64"] {
        println!("cargo:rustc-check-cfg=cfg(clif_{arch})");
    }
    #[cfg(feature = "cranelift")]
    cranelift_generate::generate(std::path::Path::new("src/backend/codegen"));
    let version = env!("CARGO_PKG_VERSION");
    let suffix: String = version
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let suffix = format!("_{suffix}");
    println!("cargo:rustc-env=SMWASMER_SYMBOL_SUFFIX={suffix}");

    println!("cargo:rerun-if-changed=build.rs");

    // NB: duplicating a workaround in the wasmtime-fiber build script.
    custom_cfg("asan", cfg_is("sanitize", "address"));

    let unix = cfg("unix");
    let windows = cfg("windows");
    let miri = cfg("miri");

    // A boolean indicating whether there's a `sys` module for this platform.
    // This is true for `unix` or `windows`, but both of those require the `std`
    // feature to also be active so check that too.
    let supported_os = (unix || windows) && cfg!(feature = "std");

    let target_arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap();

    // Determine if the current host architecture is supported by Cranelift
    // meaning that we might be executing native code.
    let has_host_compiler_backend = match target_arch.as_str() {
        "x86_64" | "riscv64" | "s390x" | "aarch64" => true,
        _ => false,
    };

    let has_native_signals = !miri
        && (supported_os || cfg!(feature = "custom-native-signals"))
        && has_host_compiler_backend
        && !is_buggy_s390x_qemu_emulation();
    let has_virtual_memory = supported_os || cfg!(feature = "custom-virtual-memory");
    let has_custom_sync = !cfg!(feature = "std")
        && cfg!(feature = "custom-sync-primitives")
        && cfg!(feature = "runtime");

    custom_cfg("has_native_signals", has_native_signals);
    custom_cfg("has_virtual_memory", has_virtual_memory);
    custom_cfg("has_custom_sync", has_custom_sync);
    custom_cfg("has_host_compiler_backend", has_host_compiler_backend);
    custom_cfg("gc_zeal", cfg("fuzzing"));

    #[cfg(feature = "runtime")]
    if has_host_compiler_backend && supported_os {
        build_c_helpers(&suffix);
    }

    // Figure out what to do about Pulley.
    //
    // If the target platform does not have any Cranelift support then Pulley
    // will be used by default. That means that the pulley feature is "enabled"
    // here and the default target is pulley. Note that by enabling the feature
    // here it doesn't actually enable the Cargo feature, it just passes a cfg
    // to rustc. That means that conditional dependencies enabled in
    // `Cargo.toml` (or other features) by `pulley` aren't activated, which is
    // why the `pulley` feature of this crate depends on nothing else.
    let default_target_pulley = !has_host_compiler_backend || miri;
    custom_cfg("default_target_pulley", default_target_pulley);
    if default_target_pulley {
        println!("cargo:rustc-cfg=feature=\"pulley\"");
    }
}

// Attempts to detect if we're running in Wasmtime's CI, testing s390x, and
// testing s390x under QEMU. In this situation we're experiencing flaky
// failures, more info in #10000, and current LLM-based analysis seems to point
// to the signal handler state being corrupted in emulation. We're seeing
// many spurious failures per week so this is a bit of a last-ditch attempt to
// work around the issue. In this situation we pretend that native signals are
// not available for s390x which forces disabling signals-based-traps which in
// theory means we don't rely on signal handlers...
fn is_buggy_s390x_qemu_emulation() -> bool {
    std::env::var("CI").is_ok()
        && std::env::var("WASMTIME_TEST_NO_HOG_MEMORY").is_ok()
        && std::env::var("QEMU_BUILD_VERSION").is_ok()
        && std::env::var("CARGO_CFG_TARGET_ARCH").unwrap() == "s390x"
}

fn cfg(key: &str) -> bool {
    std::env::var(&format!("CARGO_CFG_{}", key.to_uppercase())).is_ok()
}

fn cfg_is(key: &str, val: &str) -> bool {
    std::env::var(&format!("CARGO_CFG_{}", key.to_uppercase()))
        .ok()
        .as_deref()
        == Some(val)
}

fn custom_cfg(key: &str, enabled: bool) {
    println!("cargo:rustc-check-cfg=cfg({key})");
    if enabled {
        println!("cargo:rustc-cfg={key}");
    }
}

#[cfg(feature = "runtime")]
fn build_c_helpers(suffix: &str) {
    let mut build = cc::Build::new();
    build.warnings(true);
    let arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap();
    build.define(&format!("CFG_TARGET_OS_{os}"), None);
    build.define(&format!("CFG_TARGET_ARCH_{arch}"), None);
    build.define("VERSIONED_SUFFIX", Some(suffix));
    if std::env::var("CARGO_FEATURE_DEBUG_BUILTINS").is_ok() {
        build.define("FEATURE_DEBUG_BUILTINS", None);
    } else if cfg("windows") {
        // If debug builtins are disabled and this target is for Windows then
        // there's no need to build the C helpers file.
        //
        // TODO: should skip this on Unix targets as well but needs a solution
        // for `wasmtime_using_libunwind`.
        return;
    }

    println!("cargo:rerun-if-changed=src/runtime/vm/helpers.c");
    build.file("src/runtime/vm/helpers.c");
    build.compile("wasmtime-helpers");
}
