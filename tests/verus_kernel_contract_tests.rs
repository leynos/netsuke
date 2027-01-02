//! Audit the trusted surface of standalone Verus kernels.

use anyhow::{Context, Result, ensure};
use makefile::repo_root;
use regex::Regex;
use rstest::rstest;

#[path = "support/makefile.rs"]
mod makefile;

#[rstest]
#[case("assume(false);", false)]
#[case(r#""//"; assume(false);"#, false)]
#[case("/* assume(false) */ // admit()", true)]
#[case("broadcast use vstd::seq::group_seq_axioms;", true)]
#[case("#[verifier::external_body]", false)]
#[case("proof fn missing() {}", false)]
#[case("/// Establish the result.\n#[inline]\nproof fn documented() {}", true)]
#[case("/* unterminated", false)]
#[case("/* outer /* nested */ admit() */", true)]
#[case("/* outer /* nested */ admit() */ unsafe {}", false)]
fn checks_proof_surface(#[case] body: &str, #[case] valid: bool) {
    let result = audit(&format!("//! Example kernel.\n{body}"));
    assert_eq!(
        result.is_ok(),
        valid,
        "audit of {body:?} returned {result:?}"
    );
}

#[test]
fn rejects_oversized_kernel() {
    let source = format!("//! Example kernel.\n{}", "x\n".repeat(400));
    assert!(
        audit(&source).is_err(),
        "401 lines must exceed the kernel limit"
    );
}

/// Check the kernel's layout and trusted surface.
fn audit(source: &str) -> Result<()> {
    ensure!(source.starts_with("//!"), "missing module documentation");
    ensure!(source.lines().count() <= 400, "kernel exceeds 400 lines");
    let code = strip_comments(source)?;
    let forbidden = Regex::new(concat!(
        r"\b(?:assume|admit)\s*\(|\baxiom\s+fn\b|",
        r"\bverifier\s*(?:::|\()\s*(?:external|trusted)\b|",
        r"\b(?:external_body|external_fn_specification|external_type_specification|",
        r"assume_specification|uninterp|exec_allows_no_decreases_clause|rlimit|unsafe|",
        r"HashMap|IrHashMap|Utf8PathBuf|camino|BuildGraph|BuildEdge|minijinja)\b|",
        r"\bstd\s*::\s*(?:fs|process)\b",
    ))?;
    if let Some(found) = forbidden.find(&code) {
        anyhow::bail!("forbidden kernel construct: {}", found.as_str());
    }
    let function = Regex::new(r"\bfn\s+\w+")?;
    let mut documented = false;
    for (raw, stripped) in source.lines().zip(code.lines()) {
        let line = stripped.trim();
        if raw.trim_start().starts_with("///") {
            documented = true;
        } else if function.is_match(line) {
            ensure!(documented, "undocumented function: {line}");
            documented = false;
        } else if !line.is_empty() && !line.starts_with("#[") {
            documented = false;
        }
    }
    Ok(())
}

/// Copy a quoted string so comment markers inside it cannot hide later code.
fn copy_string(chars: &mut impl Iterator<Item = char>, output: &mut String) {
    output.push('"');
    while let Some(ch) = chars.next() {
        output.push(ch);
        match ch {
            '"' => break,
            '\\' => output.extend(chars.next()),
            _ => {}
        }
    }
}

/// Consume a nested block comment after its opening delimiter.
///
/// # Errors
///
/// Fail if the outer comment is still open at end of input.
fn skip_block(
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    output: &mut String,
) -> Result<()> {
    let mut depth = 1_usize;
    output.push(' ');
    while depth > 0 {
        let c = chars.next().context("unterminated block comment")?;
        match c {
            '/' if chars.next_if_eq(&'*').is_some() => depth += 1,
            '*' if chars.next_if_eq(&'/').is_some() => depth -= 1,
            '\n' => output.push(c),
            _ => {}
        }
    }
    Ok(())
}

/// Preserve line boundaries so function declarations align with raw doc comments.
fn strip_comments(source: &str) -> Result<String> {
    let mut output = String::new();
    let mut chars = source.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '/' if chars.next_if_eq(&'*').is_some() => skip_block(&mut chars, &mut output)?,
            '/' if chars.next_if_eq(&'/').is_some() => output.extend(chars.find(|ch| *ch == '\n')),
            '"' => copy_string(&mut chars, &mut output),
            _ => output.push(c),
        }
    }
    Ok(output)
}

#[test]
fn every_kernel_has_a_documented_and_audited_surface() -> Result<()> {
    let root = repo_root()?;
    let mut audited = 0;
    for result in root.read_dir("verus")? {
        let entry = result?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let path = format!("verus/{}/main.rs", entry.file_name()?);
        if root.try_exists(&path)? {
            audit(&root.read_to_string(&path)?).with_context(|| format!("audit {path}"))?;
            audited += 1;
        }
    }
    ensure!(audited > 0, "expected at least one Verus kernel");
    Ok(())
}

#[test]
fn cargo_manifests_exclude_verus_sources() -> Result<()> {
    let root = repo_root()?;
    let mut dirs = vec![String::from(".")];
    while let Some(dir) = dirs.pop() {
        for result in root.read_dir(&dir)? {
            let entry = result?;
            let name = entry.file_name()?;
            let path = format!("{dir}/{name}");
            if name == "Cargo.toml" {
                ensure!(
                    !root.read_to_string(&path)?.contains("verus/"),
                    "{path} references Verus sources"
                );
            } else if entry.file_type()?.is_dir()
                && !matches!(
                    name.as_str(),
                    ".git"
                        | "target"
                        | ".uv-cache"
                        | ".uv-tools"
                        | ".verus"
                        | "node_modules"
                        | ".venv"
                )
            {
                dirs.push(path);
            }
        }
    }
    Ok(())
}
