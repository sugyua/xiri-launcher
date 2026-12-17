//! Workspace tooling: `cargo xtask <command>`.
//!
//! Pure Rust (std only). External tools (`cargo`) are invoked through `std::process::Command`.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

mod icns;
mod ico;
mod local;
mod version;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const USAGE: &str = "\
usage: cargo xtask <command>

commands:
  ci              fmt --check, clippy -D warnings, test, wasm (stops at first failure)
  wasm            cargo check --target wasm32-unknown-unknown for the wasm-safe crates
  version [set X.Y.Z[-pre]]
                  print the workspace version, or set it (Cargo.toml + Cargo.lock)
  ico <out.ico> <in.png>...
                  pack square PNGs (<= 256 px) into a Windows .ico (see packaging/icons.sh)
  icns <out.icns> <in.png>...
                  pack square PNGs (16-1024 px) into a macOS .icns, on any OS
  local sync | serve | status
                  build the Craft apps from their checkouts and install them from this machine
                  (cargo xtask local help)
";

/// Packages that must build for wasm32-unknown-unknown: the pure core and the web app (which
/// pulls in the shared egui UI).
const WASM_PACKAGES: &[&str] = &["xiri-launcher-core", "xiri-launcher-web"];

#[derive(Debug, PartialEq, Eq)]
enum Action {
    Ci,
    Wasm,
    Version,
    Ico,
    Icns,
    Local,
    Help,
}

/// Which command `args` asks for. `ci`/`wasm` take no arguments: silently
/// ignoring one would let a mistyped invocation run the full pipeline and
/// still report success. The other commands validate their own arguments.
fn parse_action(args: &[String]) -> Result<Action, String> {
    let rest = &args[args.len().min(1)..];
    match args.first().map(String::as_str) {
        Some(cmd @ ("ci" | "wasm")) => match rest.first() {
            Some(extra) => Err(format!("unknown argument `{extra}` for `{cmd}`\n\n{USAGE}")),
            None if cmd == "ci" => Ok(Action::Ci),
            None => Ok(Action::Wasm),
        },
        Some("version") => Ok(Action::Version),
        Some("ico") => Ok(Action::Ico),
        Some("icns") => Ok(Action::Icns),
        Some("local") => Ok(Action::Local),
        Some("-h" | "--help" | "help") | None => Ok(Action::Help),
        Some(other) => Err(format!("unknown command `{other}`\n\n{USAGE}")),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rest: Vec<&str> = args.iter().skip(1).map(String::as_str).collect();
    let result = match parse_action(&args) {
        Ok(Action::Ci) => cmd_ci(),
        Ok(Action::Wasm) => cmd_wasm(),
        Ok(Action::Version) => version::run(&root(), &rest),
        Ok(Action::Ico) => ico::run(&rest),
        Ok(Action::Icns) => icns::run(&rest),
        Ok(Action::Local) => local::run(&rest),
        Ok(Action::Help) => {
            print!("{USAGE}");
            Ok(())
        }
        Err(e) => Err(e),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Workspace root (parent of the xtask crate).
pub fn root() -> PathBuf {
    root_from(Path::new(env!("CARGO_MANIFEST_DIR")))
}

fn root_from(manifest_dir: &Path) -> PathBuf {
    manifest_dir.parent().unwrap_or(manifest_dir).to_path_buf()
}

/// The cargo program to spawn: `$CARGO` when set to something, plain `cargo`
/// otherwise. An empty/blank `$CARGO` would fail every spawn with a bare
/// "failed to spawn" instead of running anything.
fn cargo_program(env: Option<String>) -> String {
    match env {
        Some(program) if !program.trim().is_empty() => program,
        _ => "cargo".into(),
    }
}

pub fn cargo() -> Command {
    let mut c = Command::new(cargo_program(std::env::var("CARGO").ok()));
    c.current_dir(root());
    c
}

fn run(mut cmd: Command, what: &str) -> Result<(), String> {
    eprintln!("$ {what}");
    let status = cmd.status().map_err(|e| format!("{what}: failed to spawn: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{what}: exited with {status}"))
    }
}

fn cargo_step(args: &[&str]) -> Result<(), String> {
    let mut c = cargo();
    c.args(args);
    run(c, &format!("cargo {}", args.join(" ")))
}

fn cmd_wasm() -> Result<(), String> {
    let mut results = Vec::new();
    for pkg in WASM_PACKAGES {
        let ok = cargo_step(&["check", "--target", "wasm32-unknown-unknown", "-p", pkg]).is_ok();
        results.push((*pkg, ok));
    }
    println!("{}", wasm_report(&results));
    match wasm_failure(&results) {
        None => Ok(()),
        Some(e) => Err(e),
    }
}

fn wasm_report(results: &[(&str, bool)]) -> String {
    let mut report = String::from("\nwasm32-unknown-unknown check:");
    for (p, ok) in results {
        report.push_str(&format!("\n  {:<6} {p}", if *ok { "ok" } else { "FAIL" }));
    }
    report
}

fn wasm_failure(results: &[(&str, bool)]) -> Option<String> {
    let failed = results.iter().filter(|r| !r.1).count();
    if failed == 0 {
        None
    } else {
        Some(format!("{failed} crate(s) failed the wasm check"))
    }
}

fn ci_failure_summary(done: &[&str], name: &str, error: &str, remaining: &[&str]) -> String {
    let mut summary = String::from("\nCI summary:");
    for d in done {
        summary.push_str(&format!("\n  ok    {d}"));
    }
    summary.push_str(&format!("\n  FAIL  {name}: {error}"));
    for n in remaining {
        summary.push_str(&format!("\n  skip  {n}"));
    }
    summary
}

fn ci_success_summary(done: &[&str]) -> String {
    format!("\nCI summary: all {} steps passed ({})", done.len(), done.join(", "))
}

fn cmd_ci() -> Result<(), String> {
    type Step = (&'static str, Box<dyn Fn() -> Result<(), String>>);
    let steps: Vec<Step> = vec![
        ("fmt", Box::new(|| cargo_step(&["fmt", "--all", "--", "--check"]))),
        ("clippy", Box::new(|| cargo_step(&["clippy", "--workspace", "--all-targets", "--", "-D", "warnings"]))),
        ("test", Box::new(|| cargo_step(&["test", "--workspace"]))),
        ("wasm", Box::new(cmd_wasm)),
    ];
    let mut done = Vec::new();
    for (name, f) in &steps {
        eprintln!("\n=== ci: {name} ===");
        if let Err(e) = f() {
            let remaining: Vec<&str> = steps.iter().skip(done.len().saturating_add(1)).map(|(n, _)| *n).collect();
            println!("{}", ci_failure_summary(&done, name, &e, &remaining));
            return Err(format!("ci failed at `{name}`"));
        }
        done.push(*name);
    }
    println!("{}", ci_success_summary(&done));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|a| a.to_string()).collect()
    }

    fn err_of(list: &[&str]) -> String {
        match parse_action(&args(list)) {
            Err(e) => e,
            Ok(a) => format!("unexpected Ok: {a:?}"),
        }
    }

    #[test]
    fn dispatch_and_help() {
        assert_eq!(parse_action(&args(&[])), Ok(Action::Help));
        for help in ["-h", "--help", "help"] {
            assert_eq!(parse_action(&args(&[help])), Ok(Action::Help), "{help}");
        }
        assert_eq!(parse_action(&args(&["ci"])), Ok(Action::Ci));
        assert_eq!(parse_action(&args(&["wasm"])), Ok(Action::Wasm));
        // Commands with their own arguments pass them through untouched;
        // each validates them itself.
        assert_eq!(parse_action(&args(&["version", "set", "1.2.3"])), Ok(Action::Version));
        assert_eq!(parse_action(&args(&["ico", "out.ico", "in.png"])), Ok(Action::Ico));
        assert_eq!(parse_action(&args(&["icns", "out.icns", "in.png"])), Ok(Action::Icns));
        assert_eq!(parse_action(&args(&["local", "sync"])), Ok(Action::Local));
        // Case and spelling are exact: no fuzzy dispatch.
        for unknown in ["CI", "check", "versions", "--version", ""] {
            let err = err_of(&[unknown]);
            assert!(err.starts_with(&format!("unknown command `{unknown}`\n\nusage:")), "{err}");
        }
        // The usage text names every dispatched command.
        for cmd in ["ci", "wasm", "version", "ico", "icns", "local"] {
            assert!(USAGE.contains(&format!("\n  {cmd}")), "{cmd} missing from usage");
        }
    }

    #[test]
    fn ci_and_wasm_reject_extra_arguments() {
        for cmd in ["ci", "wasm"] {
            for extra in ["--release", "test", "--"] {
                let err = err_of(&[cmd, extra]);
                assert!(err.starts_with(&format!("unknown argument `{extra}` for `{cmd}`\n\nusage:")), "{err}");
            }
        }
    }

    #[test]
    fn root_and_cargo_program() {
        assert_eq!(root_from(Path::new("/repo/xtask")), PathBuf::from("/repo"));
        assert_eq!(root_from(Path::new("xtask")), PathBuf::from(""));
        assert_eq!(root_from(Path::new("/")), PathBuf::from("/"));
        assert_eq!(cargo_program(None), "cargo");
        assert_eq!(cargo_program(Some(String::new())), "cargo");
        assert_eq!(cargo_program(Some("  ".into())), "cargo");
        assert_eq!(cargo_program(Some("/opt/rust/bin/cargo".into())), "/opt/rust/bin/cargo");
        assert_eq!(cargo_program(Some("cargo +nightly".into())), "cargo +nightly");
    }

    #[test]
    fn wasm_and_ci_summaries() {
        let all_ok = [("xiri-launcher-core", true), ("xiri-launcher-web", true)];
        assert_eq!(wasm_report(&all_ok), "\nwasm32-unknown-unknown check:\n  ok     xiri-launcher-core\n  ok     xiri-launcher-web");
        assert_eq!(wasm_failure(&all_ok), None);
        let one_bad = [("xiri-launcher-core", true), ("xiri-launcher-web", false)];
        assert!(wasm_report(&one_bad).ends_with("\n  FAIL   xiri-launcher-web"));
        assert_eq!(wasm_failure(&one_bad).as_deref(), Some("1 crate(s) failed the wasm check"));
        let both_bad = [("a", false), ("b", false)];
        assert_eq!(wasm_failure(&both_bad).as_deref(), Some("2 crate(s) failed the wasm check"));
        assert_eq!(wasm_report(&[]), "\nwasm32-unknown-unknown check:");
        assert_eq!(wasm_failure(&[]), None);
        // Every wasm package is a real workspace package name shape.
        assert_eq!(WASM_PACKAGES, ["xiri-launcher-core", "xiri-launcher-web"]);

        assert_eq!(
            ci_failure_summary(&["fmt"], "clippy", "cargo clippy: exited with exit status: 101", &["test", "wasm"]),
            "\nCI summary:\n  ok    fmt\n  FAIL  clippy: cargo clippy: exited with exit status: 101\n  skip  test\n  skip  wasm"
        );
        assert_eq!(ci_failure_summary(&[], "fmt", "boom", &[]), "\nCI summary:\n  FAIL  fmt: boom");
        assert_eq!(ci_success_summary(&["fmt", "clippy", "test", "wasm"]), "\nCI summary: all 4 steps passed (fmt, clippy, test, wasm)");
        assert_eq!(ci_success_summary(&[]), "\nCI summary: all 0 steps passed ()");
    }
}
