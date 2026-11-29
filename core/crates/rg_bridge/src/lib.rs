//! The `flutter_rust_bridge` surface of the core.
//!
//! This crate only converts types and forwards calls to `rg_session`: no domain logic lives
//! here. The API is in [`api`]; `flutter_rust_bridge_codegen` reads it and writes
//! `frb_generated.rs` and the Dart bindings (see `apps/desktop/README.md`).

// The generated bindings hand every argument over by value, so the API takes owned values.
#[allow(clippy::needless_pass_by_value)]
pub mod api;

// Written by `flutter_rust_bridge_codegen`; formatted by it, not by `cargo fmt`.
#[rustfmt::skip]
#[allow(
    unsafe_code,
    missing_docs,
    unused,
    non_snake_case,
    non_camel_case_types,
    clippy::all,
    clippy::pedantic
)]
mod frb_generated;
