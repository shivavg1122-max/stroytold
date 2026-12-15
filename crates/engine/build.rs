//! Give the engine the exact target triple Cargo builds it for, so a Cargo.toml's literal
//! `[target.<triple>]` table can be compared with it. A direct `rustc` build leaves `TARGET`
//! unset; `outputs` then treats no literal target table as matching, while `cfg(…)` tables still
//! work.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=TARGET");
    let target = std::env::var("TARGET").unwrap_or_default();
    println!("cargo:rustc-env=BUILD_TARGET={target}");
}
