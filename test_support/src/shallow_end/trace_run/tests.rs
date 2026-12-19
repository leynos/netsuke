//! Cases for the trace-run adapter.
//!
//! The reader logic is unit-tested in `syscall_trace`; this case is the
//! adapter's own wiring — that a real traced command produces the fields a caller
//! reads. It is skipped where the tracer cannot attach, under the same
//! requirement variable the acceptance suite honours.

use super::{TracedRunRequest, run_traced};
use crate::shallow_end::trace_findings::ensure_tracer_available;
use anyhow::{Result, ensure};
use camino::Utf8PathBuf;
use mockable::DefaultEnv;
use rstest::rstest;

#[expect(
    clippy::print_stderr,
    reason = "test harness: an unavailable tracer must report the skip in captured test output"
)]
#[rstest]
fn a_traced_run_records_the_program_it_started() -> Result<()> {
    match ensure_tracer_available(&DefaultEnv) {
        Ok(()) => {}
        Err(error) => {
            eprintln!("skipping traced run: {error}");
            return Ok(());
        }
    }
    let temp_root = tempfile::tempdir()?;
    let root = Utf8PathBuf::try_from(temp_root.path().to_path_buf())?;
    let workspace = root.join("workspace");
    let log = root.join("log");
    crate::fs::create_dir_all(workspace.as_std_path())?;

    let run = run_traced(TracedRunRequest {
        program: camino::Utf8Path::new("/bin/sh"),
        arguments: &["-c".to_owned(), "/bin/echo hi".to_owned()],
        environment: &[],
        working_directory: &workspace,
        log_directory: &log,
    })?;

    ensure!(
        run.status.success(),
        "the traced shell should succeed: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    ensure!(
        run.findings
            .programs
            .iter()
            .any(|program| program.program == "/bin/echo"),
        "the trace should record the echo the shell started, got {:?}",
        run.findings.programs
    );
    Ok(())
}
