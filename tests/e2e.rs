//! End to end checks of the module process contract: arguments in through
//! `argv[1]`/stdin, exactly one JSON object out on stdout, diagnostics on
//! stderr, and exit code `0`/`1`.
//!
//! Runs the `examples/hello.rs` module as a real process, the same way Ansible
//! would.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use serde_json::Value;

/// Path of the `hello` example binary.
///
/// Cargo builds examples for `cargo test` but does not expose them through
/// `CARGO_BIN_EXE_*` (that only covers binary targets), so it is located next
/// to this test binary's target directory.
fn hello() -> PathBuf {
    let binary_name = format!("hello{}", std::env::consts::EXE_SUFFIX);
    let mut directory = std::env::current_exe().expect("test binary path");

    // Cargo puts the test binary in `<target>/<profile>/deps`, and the example
    // in `<target>/<profile>/examples`; walk up until the example turns up so
    // custom target directories also work.
    while directory.pop() {
        let candidate = directory.join("examples").join(&binary_name);
        if candidate.is_file() {
            return candidate;
        }
    }

    let status = Command::new(env!("CARGO"))
        .args(["build", "--quiet", "--example", "hello"])
        .status()
        .expect("failed to run cargo");
    assert!(status.success(), "could not build the hello example");

    let fallback = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("debug")
        .join("examples")
        .join(&binary_name);
    assert!(
        fallback.is_file(),
        "could not locate the hello example at {fallback:?}"
    );
    fallback
}

struct Output {
    status: i32,
    stdout: String,
    stderr: String,
}

impl Output {
    fn json(&self) -> Value {
        serde_json::from_str(self.stdout.trim())
            .unwrap_or_else(|err| panic!("stdout is not JSON ({err}): {:?}", self.stdout))
    }
}

fn run(argument: Option<&str>, stdin: Option<&str>) -> Output {
    let mut command = Command::new(hello());
    command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        });
    if let Some(argument) = argument {
        command.arg(argument);
    }

    let mut child = command.spawn().expect("failed to start the module");
    if let Some(stdin) = stdin {
        child
            .stdin
            .as_mut()
            .expect("stdin is piped")
            .write_all(stdin.as_bytes())
            .expect("failed to write to the module");
    }
    let output = child.wait_with_output().expect("module did not finish");

    Output {
        status: output.status.code().expect("module was killed by a signal"),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

/// Exactly one line of JSON, and nothing else, on stdout.
fn assert_single_json_line(output: &Output) {
    assert_eq!(
        output.stdout.matches('\n').count(),
        1,
        "stdout must be a single line: {:?}",
        output.stdout
    );
    assert!(output.stdout.ends_with('\n'), "{:?}", output.stdout);
    let _: Value = output.json();
}

#[test]
fn reads_arguments_from_stdin() {
    let output = run(None, Some(r#"{"ANSIBLE_MODULE_ARGS": {"name": "World"}}"#));
    assert_eq!(output.status, 0, "{}", output.stderr);
    assert_single_json_line(&output);

    let json = output.json();
    assert_eq!(json["message"], "Hello, World");
    assert_eq!(json["changed"], true);
    assert_eq!(json["failed"], false);
}

#[test]
fn reads_arguments_from_argv() {
    let output = run(Some(r#"{"name": "World", "greeting": "Hi"}"#), None);
    assert_eq!(output.status, 0, "{}", output.stderr);
    assert_eq!(output.json()["message"], "Hi, World");
}

#[test]
fn reads_arguments_from_a_file() {
    let path = std::env::temp_dir().join(format!("ansible_utils_{}.json", std::process::id()));
    std::fs::write(&path, r#"{"ANSIBLE_MODULE_ARGS": {"name": "File"}}"#).unwrap();

    let output = run(Some(path.to_str().unwrap()), None);
    let _ = std::fs::remove_file(&path);

    assert_eq!(output.status, 0, "{}", output.stderr);
    assert_eq!(output.json()["message"], "Hello, File");
}

#[test]
fn unsupported_parameters_fail_like_ansible() {
    let output = run(Some(r#"{"name": "World", "bogus": 1}"#), None);
    assert_eq!(output.status, 1);
    assert_single_json_line(&output);

    let json = output.json();
    assert_eq!(json["failed"], true);
    assert_eq!(json["unsupported_parameters"], serde_json::json!(["bogus"]));
    assert!(
        json["msg"]
            .as_str()
            .unwrap()
            .contains("Unsupported parameters"),
        "{json}"
    );
}

#[test]
fn unsupported_parameters_can_be_ignored() {
    let output = run(
        Some(r#"{"name": "World", "bogus": 1, "_ansible_ignore_unknown_opts": true}"#),
        None,
    );
    assert_eq!(output.status, 0, "{}", output.stderr);
}

#[test]
fn missing_parameters_fail_cleanly() {
    let output = run(Some(r#"{"greeting": "Hi"}"#), None);
    assert_eq!(output.status, 1);
    assert_single_json_line(&output);

    let json = output.json();
    assert_eq!(json["failed"], true);
    assert!(
        json["msg"].as_str().unwrap().contains("name"),
        "message should name the missing parameter: {json}"
    );
}

#[test]
fn unparseable_arguments_fail_cleanly() {
    let output = run(Some("this is not json"), None);
    assert_eq!(output.status, 1);
    assert_single_json_line(&output);
    assert_eq!(output.json()["failed"], true);
}

#[test]
fn check_mode_changes_nothing_but_reports_change() {
    let output = run(
        Some(r#"{"name": "World", "_ansible_check_mode": true}"#),
        None,
    );
    assert_eq!(output.status, 0, "{}", output.stderr);

    let json = output.json();
    assert_eq!(json["changed"], true);
    assert_eq!(json["msg"], "would greet 1 time(s)");
}

#[test]
fn diff_is_only_returned_when_requested() {
    let without = run(Some(r#"{"name": "World"}"#), None).json();
    assert!(without.get("diff").is_none(), "{without}");

    let with = run(Some(r#"{"name": "World", "_ansible_diff": true}"#), None).json();
    assert_eq!(with["diff"]["after"], "Hello, World");
}

#[test]
fn debug_output_goes_to_stderr() {
    let output = run(
        Some(r#"{"name": "World", "_ansible_debug": true, "_ansible_module_name": "hello"}"#),
        None,
    );
    assert_eq!(output.status, 0);
    assert_single_json_line(&output);
    assert!(
        output.stderr.contains("[DEBUG] hello"),
        "debug output missing: {:?}",
        output.stderr
    );
    assert!(
        !output.stdout.contains("[DEBUG]"),
        "debug output leaked to stdout: {:?}",
        output.stdout
    );
}

#[test]
fn deprecations_and_warnings_are_reported() {
    let json = run(Some(r#"{"name": "World", "punctuation": true}"#), None).json();
    assert_eq!(json["message"], "Hello, World!");
    assert_eq!(
        json["deprecations"][0]["msg"],
        "the 'punctuation' option is deprecated"
    );
    assert_eq!(json["deprecations"][0]["version"], "0.2.0");
}

#[test]
fn no_debug_output_without_the_flag() {
    let output = run(Some(r#"{"name": "World"}"#), None);
    assert!(output.stderr.is_empty(), "{:?}", output.stderr);
}
