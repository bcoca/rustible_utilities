//! The result a module returns to Ansible.
//!
//! A module must write exactly one JSON object to standard output and exit
//! with `0` on success or `1` on failure. [`ModuleResult`] builds that object
//! and [`ModuleResult::exit_json`] / [`ModuleResult::fail_json`] write it and
//! exit, so a module body reads like the Python equivalent:
//!
//! ```
//! use ansible_utils::ModuleResult;
//!
//! let mut result = ModuleResult::new();
//! result.set("name", "World");
//! if !std::env::var("DRY_RUN").is_ok() {
//!     result.set_changed(true);
//! }
//! result.deprecate(ansible_utils::Deprecation::new("use greetings instead"));
//! // result.exit_json(None);   // prints the JSON and exits 0
//! ```

use std::collections::BTreeMap;
use std::io::Write;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::args::AnsibleArgs;
use crate::deprecation::Deprecation;
use crate::logging;

/// Outcome of a module run, serialized as the result JSON.
///
/// The common fields Ansible understands (`msg`, `changed`, `failed`,
/// `warnings`, `deprecations`, `diff`, `traceback`) have dedicated slots;
/// everything else set through [`ModuleResult::set`] is serialized alongside
/// them at the top level, just like extra `exit_json(**kwargs)` keywords in a
/// Python module.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModuleResult {
    /// Human readable message for the user.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub msg: Option<String>,

    /// Whether the module changed the target.
    #[serde(default)]
    pub changed: bool,

    /// Whether the task failed. [`ModuleResult::fail_json`] sets this.
    #[serde(default)]
    pub failed: bool,

    /// Non fatal problems, shown by the controller.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,

    /// Deprecation notices, shown by the controller.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deprecations: Vec<Deprecation>,

    /// `before`/`after` data, used with `--diff`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff: Option<Value>,

    /// Traceback to report when the module fails unexpectedly.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub traceback: Option<String>,

    /// Any additional top level key of the result.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,

    /// Internal parameters of this run, used for logging decisions. Not part
    /// of the result JSON.
    #[serde(skip)]
    args: Option<AnsibleArgs>,
}

impl ModuleResult {
    /// An empty, successful result.
    pub fn new() -> Self {
        Self::default()
    }

    /// An empty result that remembers the internal parameters of the run, so
    /// [`debug`](Self::debug) honours `_ansible_debug` and `_ansible_no_log`.
    pub fn for_args(args: &AnsibleArgs) -> Self {
        ModuleResult {
            args: Some(args.clone()),
            ..Self::default()
        }
    }

    /// The internal parameters attached to this result, if any.
    pub fn args(&self) -> Option<&AnsibleArgs> {
        self.args.as_ref()
    }

    /// Attach the internal parameters of the run.
    pub fn set_args(&mut self, args: &AnsibleArgs) -> &mut Self {
        self.args = Some(args.clone());
        self
    }

    /// Set the user facing message.
    pub fn set_msg(&mut self, msg: impl Into<String>) -> &mut Self {
        self.msg = Some(msg.into());
        self
    }

    /// Set whether the module changed the target.
    pub fn set_changed(&mut self, changed: bool) -> &mut Self {
        self.changed = changed;
        self
    }

    /// Set whether the task failed.
    pub fn set_failed(&mut self, failed: bool) -> &mut Self {
        self.failed = failed;
        self
    }

    /// Add a top level key to the result.
    ///
    /// Any [`Serialize`] value is accepted, which avoids needing
    /// `serde_json::json!` (and therefore a `serde_json` dependency) in the
    /// module itself.
    pub fn set(&mut self, key: impl Into<String>, value: impl Serialize) -> &mut Self {
        let key = key.into();
        match serde_json::to_value(value) {
            Ok(value) => {
                self.extra.insert(key, value);
            }
            Err(err) => {
                self.extra.insert(key.clone(), Value::Null);
                self.warn(format!("could not serialize result key {key:?}: {err}"));
            }
        }
        self
    }

    /// Remove a top level key from the result.
    pub fn remove(&mut self, key: &str) -> &mut Self {
        self.extra.remove(key);
        self
    }

    /// Record a warning. Duplicate warnings are collapsed.
    pub fn warn(&mut self, warning: impl Into<String>) -> &mut Self {
        let warning = warning.into();
        if !self.warnings.contains(&warning) {
            self.warnings.push(warning);
        }
        self
    }

    /// Record a deprecation notice. Duplicate notices are collapsed.
    pub fn deprecate(&mut self, deprecation: impl Into<Deprecation>) -> &mut Self {
        let deprecation = deprecation.into();
        if !self.deprecations.contains(&deprecation) {
            self.deprecations.push(deprecation);
        }
        self
    }

    /// Set the `diff` key from a `before` and an `after` document.
    pub fn set_diff(&mut self, before: impl Serialize, after: impl Serialize) -> &mut Self {
        let before = serde_json::to_value(before).unwrap_or(Value::Null);
        let after = serde_json::to_value(after).unwrap_or(Value::Null);
        self.diff = Some(serde_json::json!({ "before": before, "after": after }));
        self
    }

    /// Set a raw `diff` document.
    pub fn set_raw_diff(&mut self, diff: impl Serialize) -> &mut Self {
        self.diff = Some(serde_json::to_value(diff).unwrap_or(Value::Null));
        self
    }

    /// Record a traceback to report if the module fails.
    pub fn set_traceback(&mut self, traceback: impl Into<String>) -> &mut Self {
        self.traceback = Some(traceback.into());
        self
    }

    /// Builder flavour of [`set_msg`](Self::set_msg).
    pub fn with_msg(mut self, msg: impl Into<String>) -> Self {
        self.set_msg(msg);
        self
    }

    /// Builder flavour of [`set_changed`](Self::set_changed).
    pub fn with_changed(mut self, changed: bool) -> Self {
        self.set_changed(changed);
        self
    }

    /// Builder flavour of [`set_failed`](Self::set_failed).
    pub fn with_failed(mut self, failed: bool) -> Self {
        self.set_failed(failed);
        self
    }

    /// Emit a debug message on stderr, if the run asked for it.
    pub fn debug(&self, msg: impl std::fmt::Display) {
        if let Some(args) = self.args.as_ref() {
            logging::debug(args, msg);
        }
    }

    /// The result serialized as a single line of JSON.
    pub fn json_string(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|err| {
            let msg = serde_json::to_string(&format!("failed to serialize module result: {err}"))
                .unwrap_or_else(|_| "\"serialization failed\"".to_string());
            format!(r#"{{"failed":true,"msg":{msg}}}"#)
        })
    }

    /// Write the result to standard output without exiting.
    pub fn to_stdout(&self) -> std::io::Result<()> {
        write_stdout(&self.json_string())
    }

    /// Write the result to standard output and exit with `code`.
    pub fn emit_json(&self, code: i32) -> ! {
        emit(self, code)
    }

    /// Write the result and exit successfully (`0`).
    pub fn exit_json(&mut self, msg: Option<String>) -> ! {
        if let Some(msg) = msg {
            self.msg = Some(msg);
        }
        emit(self, 0)
    }

    /// Mark the result failed, write it and exit with `1`.
    pub fn fail_json(&mut self, msg: impl Into<String>) -> ! {
        self.failed = true;
        self.msg = Some(msg.into());
        emit(self, 1)
    }
}

/// Serialize `value`, write it to standard output as one line of JSON and exit
/// with `code`.
///
/// If the value cannot be serialized a minimal failure result is written and
/// the exit code is `1`; a module must never leave the controller without
/// parseable output.
pub fn emit<T: Serialize + ?Sized>(value: &T, code: i32) -> ! {
    let (payload, code) = match serde_json::to_string(value) {
        Ok(payload) => (payload, code),
        Err(err) => {
            let msg = serde_json::to_string(&format!("failed to serialize module result: {err}"))
                .unwrap_or_else(|_| "\"serialization failed\"".to_string());
            (format!(r#"{{"failed":true,"msg":{msg}}}"#), 1)
        }
    };

    let _ = write_stdout(&payload);
    std::process::exit(code)
}

fn write_stdout(payload: &str) -> std::io::Result<()> {
    let stdout = std::io::stdout();
    let mut stdout = stdout.lock();
    stdout.write_all(payload.as_bytes())?;
    stdout.write_all(b"\n")?;
    stdout.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_the_ansible_contract() {
        let mut result = ModuleResult::new();
        result.set("path", "/tmp/foo");
        result.set_changed(true);
        result.warn("careful");
        result.deprecate(Deprecation::new("old option").with_version("2.0.0"));

        let json: Value = serde_json::from_str(&result.json_string()).unwrap();
        assert_eq!(json["path"], "/tmp/foo");
        assert_eq!(json["changed"], true);
        assert_eq!(json["failed"], false);
        assert_eq!(json["warnings"][0], "careful");
        assert_eq!(json["deprecations"][0]["msg"], "old option");
        assert!(json.get("msg").is_none(), "unset msg must be omitted");
    }

    #[test]
    fn duplicates_are_collapsed() {
        let mut result = ModuleResult::new();
        result.warn("same");
        result.warn("same");
        result.deprecate(Deprecation::new("same"));
        result.deprecate(Deprecation::new("same"));
        assert_eq!(result.warnings, vec!["same"]);
        assert_eq!(result.deprecations.len(), 1);
    }

    #[test]
    fn diff_uses_before_and_after() {
        let mut result = ModuleResult::new();
        result.set_diff("old", "new");
        let json: Value = serde_json::from_str(&result.json_string()).unwrap();
        assert_eq!(json["diff"]["before"], "old");
        assert_eq!(json["diff"]["after"], "new");
    }

    #[test]
    fn failures_carry_the_traceback() {
        let mut result = ModuleResult::new();
        result
            .set_failed(true)
            .set_msg("boom")
            .set_traceback("panicked at src/main.rs:1");

        let json: Value = serde_json::from_str(&result.json_string()).unwrap();
        assert_eq!(json["failed"], true);
        assert_eq!(json["msg"], "boom");
        assert_eq!(json["traceback"], "panicked at src/main.rs:1");
    }

    #[test]
    fn keys_can_be_removed() {
        let mut result = ModuleResult::new();
        result.set("temporary", 1);
        result.remove("temporary");
        assert!(!result.json_string().contains("temporary"));
    }

    #[test]
    fn builder_methods_are_chainable() {
        let result = ModuleResult::new()
            .with_msg("done")
            .with_changed(true)
            .with_failed(false);
        let json: Value = serde_json::from_str(&result.json_string()).unwrap();
        assert_eq!(json["msg"], "done");
        assert_eq!(json["changed"], true);
    }

    #[test]
    fn arguments_never_leak_into_the_result() {
        let args = crate::args::parse_str::<AnsibleArgs>(
            r#"{"ANSIBLE_MODULE_ARGS": {"_ansible_no_log": true, "secret": "x"}}"#,
        )
        .unwrap();
        let result = ModuleResult::for_args(&args);
        let json = result.json_string();
        assert!(!json.contains("_ansible"), "{json}");
        assert!(!json.contains("secret"), "{json}");
    }
}
