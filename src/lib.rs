//! Deterministic 48 kHz game audio shared by native Rust and WebAssembly.

pub const RATE: u32 = 48_000;
pub const TICK: u32 = RATE / 60;
pub const PROFILE: &str = "demolab.pcm.v1";
