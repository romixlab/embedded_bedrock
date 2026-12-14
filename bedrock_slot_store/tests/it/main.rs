//! The store on a fake flash: uploads, errors, damaged images, and a power cut at every flash word.
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "tests"
)]

mod damage;
mod errors;
mod power_cut;
mod support;
mod upload;
