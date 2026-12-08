//! Fast tests for the scheduler's heartbeat cadence.
//!
//! The due decision takes an explicit instant, so the cadence is tested
//! without sleeping or starting the publication thread.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use anyhow::{Result, ensure};

use super::capture::Counters;
use super::heartbeat::Heartbeat;

#[test]
fn a_heartbeat_is_due_at_its_interval() -> Result<()> {
    let start = Instant::now();
    let mut heartbeat = Heartbeat::at(Duration::from_secs(60), start);

    ensure!(
        !heartbeat.is_due(start + Duration::from_secs(59)),
        "a heartbeat must not be due before its interval"
    );
    ensure!(
        heartbeat.is_due(start + Duration::from_secs(60)),
        "a heartbeat must be due at its interval"
    );
    let counters = Mutex::new(Counters::default());
    heartbeat.emit(&counters, start + Duration::from_secs(60));
    ensure!(
        !heartbeat.is_due(start + Duration::from_secs(61)),
        "emitting must restart the cadence"
    );
    Ok(())
}
