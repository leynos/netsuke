//! Compile-pass snippet for the accepted `cfg(netsuke_runtime)` name.

#![deny(unexpected_cfgs)]

#[cfg(netsuke_runtime)]
fn netsuke_runtime_only_item() {}

fn main() {
    #[cfg(netsuke_runtime)]
    netsuke_runtime_only_item();
}