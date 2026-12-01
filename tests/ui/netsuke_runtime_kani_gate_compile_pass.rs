//! Compile-pass snippet for the Kani-excluded nested-message gate.

#![deny(unexpected_cfgs)]

#[cfg(all(netsuke_runtime, not(kani)))]
compile_error!("the runtime-only nested-message path must be excluded from Kani builds");

#[cfg(all(netsuke_runtime, not(kani)))]
fn runtime_only_nested_message() {}

#[cfg(all(netsuke_runtime, kani))]
fn kani_nested_message_stub() {}

fn main() {
    #[cfg(all(netsuke_runtime, kani))]
    kani_nested_message_stub();
}