//! Compile-fail snippet for a misspelled `netsuke_runtime` cfg name.

#![deny(unexpected_cfgs)]

#[cfg(netsuke_runtim)]
fn misspelled_cfg_item() {}

fn main() {}