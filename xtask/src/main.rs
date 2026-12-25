//! Developer tasks for this workspace, run as `cargo xtask <task>` (alias in `.cargo/config.toml`).
//!
//! `cargo xtask check` runs the same gates as CI: formatting, clippy, tests, rustdoc with warnings
//! as errors, the crate naming rule, and the licence check when `cargo-deny` is installed. It needs
//! no bash, so it works in PowerShell.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{exit, Command};

fn main() {
    let task = env::args().nth(1);
    match task.as_deref() {
        Some("check") => exit(if check() { 0 } else { 1 }),
        _ => {
            eprintln!("usage: cargo xtask check");
            eprintln!("  runs fmt, clippy, test, rustdoc, naming and (if installed) cargo-deny");
            exit(2);
        }
    }
}

/// Runs every gate and prints a summary. Returns `true` when none failed.
fn check() -> bool {
    let cargo = env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let root = workspace_root();

    let mut results: Vec<(&str, Outcome)> = Vec::new();

    results.push(("fmt", run(&cargo, &root, &["fmt", "--all", "--", "--check"], &[])));
    results.push((
        "clippy",
        run(&cargo, &root, &["clippy", "--workspace", "--all-targets", "--", "-D", "warnings"], &[]),
    ));
    results.push(("test", run(&cargo, &root, &["test", "--workspace"], &[])));
    results.push((
        "rustdoc",
        run(&cargo, &root, &["doc", "--workspace", "--no-deps"], &[("RUSTDOCFLAGS", "-D warnings")]),
    ));
    results.push(("naming", if check_naming(&root) { Outcome::Passed } else { Outcome::Failed }));
    results.push(("deny", check_deny(&cargo, &root)));

    println!("\n== xtask check summary ==");
    let mut failed = false;
    for (name, outcome) in &results {
        let label = match outcome {
            Outcome::Passed => "ok",
            Outcome::Skipped(_) => "skipped",
            Outcome::Failed => {
                failed = true;
                "FAILED"
            }
        };
        match outcome {
            Outcome::Skipped(why) => println!("  {name:<8} {label} ({why})"),
            _ => println!("  {name:<8} {label}"),
        }
    }
    !failed
}

enum Outcome {
    Passed,
    Skipped(&'static str),
    Failed,
}

fn run(cargo: &str, root: &Path, args: &[&str], envs: &[(&str, &str)]) -> Outcome {
    println!("\n$ cargo {}", args.join(" "));
    let mut cmd = Command::new(cargo);
    cmd.args(args).current_dir(root);
    for (k, v) in envs {
        cmd.env(k, v);
    }
    match cmd.status() {
        Ok(status) if status.success() => Outcome::Passed,
        _ => Outcome::Failed,
    }
}

/// `cargo deny check licenses`, skipped with a note when `cargo-deny` is not installed.
fn check_deny(cargo: &str, root: &Path) -> Outcome {
    let installed = Command::new(cargo)
        .args(["deny", "--version"])
        .current_dir(root)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !installed {
        return Outcome::Skipped("cargo-deny not installed: cargo install cargo-deny");
    }
    run(cargo, root, &["deny", "check", "licenses"], &[])
}

/// Same rule as `scripts/check-naming.sh`: the facade is `tpt-nova-games`, and every crate under
/// `crates/` starts with `tpt-nova-games-`.
fn check_naming(root: &Path) -> bool {
    let mut ok = true;

    let facade = package_name(&root.join("Cargo.toml"));
    if facade.as_deref() != Some("tpt-nova-games") {
        eprintln!("error: root facade must be named tpt-nova-games, found {facade:?}");
        ok = false;
    }

    let crates_dir = root.join("crates");
    let entries = match fs::read_dir(&crates_dir) {
        Ok(entries) => entries,
        Err(e) => {
            eprintln!("error: cannot read {}: {e}", crates_dir.display());
            return false;
        }
    };
    for entry in entries.flatten() {
        let manifest = entry.path().join("Cargo.toml");
        if !manifest.is_file() {
            continue;
        }
        match package_name(&manifest) {
            Some(name) if name.starts_with("tpt-nova-games-") && name.len() > "tpt-nova-games-".len() => {}
            other => {
                eprintln!("error: {other:?} ({}) must start with tpt-nova-games-", manifest.display());
                ok = false;
            }
        }
    }
    ok
}

/// The first `name = "..."` line in a manifest, as the shell script reads it.
fn package_name(manifest: &Path) -> Option<String> {
    let text = fs::read_to_string(manifest).ok()?;
    text.lines().find_map(|line| {
        let rest = line.strip_prefix("name = \"")?;
        Some(rest.strip_suffix('"')?.to_string())
    })
}

/// The workspace root is the directory above this crate's manifest.
fn workspace_root() -> PathBuf {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    Path::new(manifest_dir).parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."))
}
