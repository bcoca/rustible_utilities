//! Reading and parsing the arguments Ansible passes to a module.
//!
//! The controller serializes the module parameters as JSON, writes them to a
//! temporary file and executes the module with the path of that file as its
//! first and only argument or passes them via stdin.
//!
//! Every parameter prefixed with `_ansible_` is delivered by the controller,
//! not by the playbook author. Those are grouped in [`AnsibleArgs`], which the
//! [`ModuleArgs!`](crate::ModuleArgs) macro flattens into your own argument
//! struct.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{Error, Result};

/// Key of the envelope the controller sometimes wraps the module parameters in.
pub const MODULE_ARGS_KEY: &str = "ANSIBLE_MODULE_ARGS";

/// The internal `_ansible_*` parameters the controller passes to every module.
/// Any parameter this crate does not know about (including future `_ansible_*`
/// ones) is collected in [`extra`](Self::extra) so it is not lost.

/// Default values for internal parameters as per `ansible/module_utils/common/parameters.py`.
pub const DEFAULT_SELINUX_SPECIAL_FS: [&str; 6] = ["fuse", "nfs", "vboxsf", "ramfs", "9p", "vfat"];
pub const DEFAULT_SYSLOG_FACILITY: &str = "INFO";
pub const DEFAULT_SHELL_EXECUTABLE: &str = "/bin/sh";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnsibleArgs {
    /// `_ansible_check_mode`: run without making changes.
    #[serde(
        rename = "_ansible_check_mode",
        default,
        deserialize_with = "de::bool_lenient"
    )]
    pub check_mode: bool,

    /// `_ansible_debug`: enable debug output on stderr.
    #[serde(
        rename = "_ansible_debug",
        default,
        deserialize_with = "de::bool_lenient"
    )]
    pub debug: bool,

    /// `_ansible_diff`: return a `diff` in the result when something changes.
    #[serde(
        rename = "_ansible_diff",
        default,
        deserialize_with = "de::bool_lenient"
    )]
    pub diff: bool,

    /// `_ansible_keep_remote_files`: do not clean up the remote temporary files.
    #[serde(
        rename = "_ansible_keep_remote_files",
        default,
        deserialize_with = "de::bool_lenient"
    )]
    pub keep_remote_files: bool,

    /// `_ansible_ignore_unknown_opts`: tolerate parameters without a matching
    /// field instead of failing.
    #[serde(
        rename = "_ansible_ignore_unknown_opts",
        default,
        deserialize_with = "de::bool_lenient"
    )]
    pub ignore_unknown_opts: bool,

    /// `_ansible_inject_invocation`: include `invocation` in the result.
    #[serde(
        rename = "_ansible_inject_invocation",
        default,
        deserialize_with = "de::bool_lenient"
    )]
    pub inject_invocation: bool,

    /// `_ansible_module_name`: the name the module was invoked as.
    #[serde(rename = "_ansible_module_name", default)]
    pub module_name: Option<String>,

    /// `_ansible_no_log`: never log arguments or results.
    #[serde(
        rename = "_ansible_no_log",
        default,
        deserialize_with = "de::bool_lenient"
    )]
    pub no_log: bool,

    /// `_ansible_remote_tmp`: directory for temporary files on the target.
    #[serde(rename = "_ansible_remote_tmp", default)]
    pub remote_tmp: Option<String>,

    /// `_ansible_target_log_info`: where to send log messages on the target.
    #[serde(rename = "_ansible_target_log_info", default)]
    pub target_log_info: Option<String>,

    /// `_ansible_selinux_special_fs`: filesystems to label specially. Not
    /// consumed by this crate, exposed for modules that need it.
    #[serde(
        rename = "_ansible_selinux_special_fs",
        default = "default_selinux_special_fs"
    )]
    pub selinux_special_fs: Vec<String>,

    /// `_ansible_shell_executable`: shell used to run commands on the target.
    #[serde(
        rename = "_ansible_shell_executable",
        default = "default_shell_executable"
    )]
    pub shell_executable: String,

    /// `_ansible_socket`: socket used by persistent connections.
    #[serde(rename = "_ansible_socket", default)]
    pub socket: Option<String>,

    /// `_ansible_syslog_facility`: syslog facility for target logging.
    #[serde(
        rename = "_ansible_syslog_facility",
        default = "default_syslog_facility"
    )]
    pub syslog_facility: String,

    /// `_ansible_tmpdir`: directory for temporary files on the controller.
    #[serde(rename = "_ansible_tmpdir", default)]
    pub tmpdir: Option<String>,

    /// `_ansible_tracebacks_for`: which failures should carry a traceback.
    #[serde(rename = "_ansible_tracebacks_for", default)]
    pub tracebacks_for: Vec<String>,

    /// `_ansible_verbosity`: how verbose the run is (`0` to `6`).
    #[serde(
        rename = "_ansible_verbosity",
        default,
        deserialize_with = "de::u32_lenient"
    )]
    pub verbosity: u32,

    /// `_ansible_version`: version of Ansible running the module.
    #[serde(rename = "_ansible_version", default = "default_version")]
    pub version: String,

    /// Parameters that matched no field of your argument struct.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

fn default_selinux_special_fs() -> Vec<String> {
    DEFAULT_SELINUX_SPECIAL_FS
        .iter()
        .map(|fs| fs.to_string())
        .collect()
}

fn default_shell_executable() -> String {
    DEFAULT_SHELL_EXECUTABLE.to_string()
}

fn default_syslog_facility() -> String {
    DEFAULT_SYSLOG_FACILITY.to_string()
}

fn default_version() -> String {
    "0.0".to_string()
}

impl Default for AnsibleArgs {
    fn default() -> Self {
        AnsibleArgs {
            check_mode: false,
            debug: false,
            diff: false,
            keep_remote_files: false,
            ignore_unknown_opts: false,
            inject_invocation: false,
            module_name: None,
            no_log: false,
            remote_tmp: None,
            target_log_info: None,
            selinux_special_fs: default_selinux_special_fs(),
            shell_executable: default_shell_executable(),
            socket: None,
            syslog_facility: default_syslog_facility(),
            tmpdir: None,
            tracebacks_for: Vec::new(),
            verbosity: 0,
            version: default_version(),
            extra: BTreeMap::new(),
        }
    }
}

impl AnsibleArgs {
    /// `_ansible_check_mode`: the module must not change anything.
    pub fn check_mode(&self) -> bool {
        self.check_mode
    }

    /// `_ansible_diff`: collect `before`/`after` data in the result.
    pub fn diff(&self) -> bool {
        self.diff
    }

    /// `_ansible_no_log`: never log arguments or results.
    pub fn no_log(&self) -> bool {
        self.no_log
    }

    /// `_ansible_debug`: emit debug output on stderr.
    pub fn debug(&self) -> bool {
        self.debug
    }

    /// `_ansible_verbosity`, as a plain number.
    pub fn verbosity(&self) -> u32 {
        self.verbosity
    }

    /// `_ansible_module_name`, or an empty string when it was not provided.
    pub fn module_name(&self) -> &str {
        self.module_name.as_deref().unwrap_or("")
    }

    /// `_ansible_ignore_unknown_opts`: unknown parameters are not an error.
    pub fn ignore_unknown_opts(&self) -> bool {
        self.ignore_unknown_opts
    }

    /// Parameters that did not match any known or user defined field.
    ///
    /// Unknown `_ansible_*` parameters are filtered out: they come from the
    /// controller, and Ansible itself ignores the ones it does not know.
    pub fn unknown_params(&self) -> impl Iterator<Item = &str> {
        self.extra
            .keys()
            .map(String::as_str)
            .filter(|key| !key.starts_with("_ansible_"))
    }
}

/// Interpret a JSON value as a boolean the way Ansible's `boolean()` does.
///
/// Booleans, `0`/`1`, and the strings `y`, `yes`, `on`, `1`, `true`, `t` (and
/// their false counterparts) are accepted; `null` is `false`.
pub fn value_to_bool(value: &Value) -> std::result::Result<bool, String> {
    match value {
        Value::Bool(value) => Ok(*value),
        Value::Null => Ok(false),
        Value::Number(number) => match number.as_f64() {
            Some(number) => Ok(number == 1.0),
            None => Err(format!("{number} is not a valid boolean")),
        },
        Value::String(text) => match text.trim().to_ascii_lowercase().as_str() {
            "y" | "yes" | "on" | "1" | "true" | "t" => Ok(true),
            "n" | "no" | "off" | "0" | "false" | "f" | "" => Ok(false),
            other => Err(format!("{other:?} is not a valid boolean")),
        },
        other => Err(format!("{other} is not a valid boolean")),
    }
}

mod de {
    use super::value_to_bool;
    use serde::de::Error as _;
    use serde::{Deserialize, Deserializer};

    /// Accept JSON booleans as well as the string/number spellings Ansible
    /// tolerates (`"yes"`, `"True"`, `1`, ...).
    pub fn bool_lenient<'de, D: Deserializer<'de>>(deserializer: D) -> Result<bool, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        value_to_bool(&value).map_err(D::Error::custom)
    }

    /// Accept a number or its decimal string spelling.
    pub fn u32_lenient<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u32, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        match &value {
            serde_json::Value::Number(number) => number
                .as_u64()
                .and_then(|number| u32::try_from(number).ok())
                .ok_or_else(|| D::Error::custom(format!("{number} is not a verbosity level"))),
            serde_json::Value::String(text) => text
                .trim()
                .parse::<u32>()
                .map_err(|_| D::Error::custom(format!("{text:?} is not a verbosity level"))),
            serde_json::Value::Null => Ok(0),
            other => Err(D::Error::custom(format!(
                "{other} is not a verbosity level"
            ))),
        }
    }
}

/// Extract the parameter object from the JSON envelope Ansible sends.
///
/// Returns the `ANSIBLE_MODULE_ARGS` object when present and falls back to the
/// whole document when the parameters were sent unwrapped.
fn unwrap_envelope(document: Value) -> Result<Value> {
    match document {
        Value::Object(mut object) => match object.remove(MODULE_ARGS_KEY) {
            Some(Value::Object(args)) => Ok(Value::Object(args)),
            Some(other) => Err(Error::InvalidArgs(format!(
                "{MODULE_ARGS_KEY} must be an object, got {other}"
            ))),
            None => Ok(Value::Object(object)),
        },
        other => Err(Error::InvalidArgs(format!(
            "expected a JSON object of module arguments, got {other}"
        ))),
    }
}

/// Parse module arguments from JSON text, with or without the
/// `ANSIBLE_MODULE_ARGS` envelope.
pub fn parse_str<T: DeserializeOwned>(text: &str) -> Result<T> {
    parse_bytes(text.as_bytes())
}

/// Parse module arguments from raw JSON bytes, with or without the
/// `ANSIBLE_MODULE_ARGS` envelope.
pub fn parse_bytes<T: DeserializeOwned>(bytes: &[u8]) -> Result<T> {
    let document: Value = serde_json::from_slice(bytes)?;
    let args = unwrap_envelope(document)?;
    Ok(serde_json::from_value(args)?)
}

/// Parse module arguments from a reader.
pub fn parse_reader<T: DeserializeOwned, R: std::io::Read>(mut reader: R) -> Result<T> {
    let mut buffer = Vec::new();
    reader.read_to_end(&mut buffer)?;
    parse_bytes(&buffer)
}

/// Parse module arguments from a file, with or without the
/// `ANSIBLE_MODULE_ARGS` envelope.
pub fn parse_file<T: DeserializeOwned, P: AsRef<Path>>(path: P) -> Result<T> {
    let bytes = std::fs::read(path.as_ref())?;
    parse_bytes(&bytes)
}

/// Read the raw argument payload the way Ansible invokes a module.
///
/// Uses `argv[1]` when present: a path to a file if it points at one,
/// otherwise the JSON itself (this mirrors Ansible's own debug handling).
/// Without an argument, standard input is read to the end.
pub fn input_bytes() -> Result<Vec<u8>> {
    match std::env::args_os().nth(1) {
        Some(argument) => {
            let path = Path::new(&argument);
            if path.is_file() {
                Ok(std::fs::read(path)?)
            } else {
                Ok(argument.to_string_lossy().into_owned().into_bytes())
            }
        }
        None => {
            let mut buffer = Vec::new();
            std::io::stdin().read_to_end(&mut buffer)?;
            Ok(buffer)
        }
    }
}

/// Load the module arguments for the current invocation.
///
/// This is what a module normally calls from `main()`. See [`input_bytes`]
/// for where the payload comes from.
pub fn load<T: DeserializeOwned>() -> Result<T> {
    parse_bytes(&input_bytes()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn unwraps_ansible_module_args() {
        let args: AnsibleArgs =
            parse_str(r#"{"ANSIBLE_MODULE_ARGS": {"_ansible_check_mode": true}}"#).unwrap();
        assert!(args.check_mode);
    }

    #[test]
    fn accepts_unwrapped_arguments() {
        let args: AnsibleArgs = parse_str(r#"{"_ansible_verbosity": 3}"#).unwrap();
        assert_eq!(args.verbosity, 3);
    }

    #[test]
    fn rejects_non_object_envelopes() {
        let error = parse_str::<AnsibleArgs>(r#"{"ANSIBLE_MODULE_ARGS": []}"#).unwrap_err();
        assert!(matches!(error, Error::InvalidArgs(_)), "{error}");
    }

    #[test]
    fn defaults_match_ansible() {
        let args: AnsibleArgs = parse_str("{}").unwrap();
        assert!(!args.check_mode);
        assert_eq!(args.shell_executable, "/bin/sh");
        assert_eq!(args.syslog_facility, "INFO");
        assert_eq!(args.version, "0.0");
        assert_eq!(
            args.selinux_special_fs.len(),
            DEFAULT_SELINUX_SPECIAL_FS.len()
        );
        assert!(args.unknown_params().next().is_none());
    }

    #[test]
    fn booleans_are_lenient() {
        for truthy in [json!(true), json!("yes"), json!("True"), json!(1)] {
            assert!(value_to_bool(&truthy).unwrap(), "{truthy}");
        }
        for falsy in [
            json!(false),
            json!("no"),
            json!("FALSE"),
            json!(0),
            json!(null),
        ] {
            assert!(!value_to_bool(&falsy).unwrap(), "{falsy}");
        }
        assert!(value_to_bool(&json!("maybe")).is_err());
    }

    #[test]
    fn verbosity_accepts_numbers_and_strings() {
        for spelling in [
            r#"{"_ansible_verbosity": 3}"#,
            r#"{"_ansible_verbosity": "3"}"#,
        ] {
            let args: AnsibleArgs = parse_str(spelling).unwrap();
            assert_eq!(args.verbosity, 3, "{spelling}");
        }

        let args: AnsibleArgs = parse_str(r#"{"_ansible_verbosity": null}"#).unwrap();
        assert_eq!(args.verbosity, 0);
    }

    #[test]
    fn verbosity_rejects_nonsense() {
        for spelling in [
            r#"{"_ansible_verbosity": "loud"}"#,
            r#"{"_ansible_verbosity": -1}"#,
            r#"{"_ansible_verbosity": 1.5}"#,
            r#"{"_ansible_verbosity": []}"#,
        ] {
            assert!(parse_str::<AnsibleArgs>(spelling).is_err(), "{spelling}");
        }
    }

    #[test]
    fn explicit_nulls_fall_back_to_defaults() {
        let args: AnsibleArgs = parse_str(
            r#"{"_ansible_tmpdir": null, "_ansible_module_name": null, "_ansible_diff": null}"#,
        )
        .unwrap();
        assert_eq!(args.tmpdir, None);
        assert_eq!(args.module_name(), "");
        assert!(!args.diff);
    }

    #[test]
    fn parses_from_a_reader() {
        let args: AnsibleArgs = parse_reader(r#"{"_ansible_diff": true}"#.as_bytes()).unwrap();
        assert!(args.diff);
    }

    #[test]
    fn missing_argument_file_is_an_io_error() {
        let error = parse_file::<AnsibleArgs, _>("/nonexistent/ansible_args.json").unwrap_err();
        assert!(matches!(error, Error::Io(_)), "{error}");
    }

    #[test]
    fn malformed_json_is_an_error() {
        let error = parse_str::<AnsibleArgs>("not json").unwrap_err();
        assert!(matches!(error, Error::Json(_)), "{error}");
    }

    #[test]
    fn unknown_params_are_kept_but_internal_ones_filtered() {
        let args: AnsibleArgs = parse_str(
            r#"{"_ansible_check_mode": false, "_ansible_future_thing": 1, "bogus": "x"}"#,
        )
        .unwrap();
        assert_eq!(args.unknown_params().collect::<Vec<_>>(), vec!["bogus"]);
        assert!(args.extra.contains_key("_ansible_future_thing"));
    }
}
