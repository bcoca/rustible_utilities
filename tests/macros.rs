//! The macros must be usable from a crate that does not depend on `serde` or
//! `serde_json`: nothing in this file imports either of them.

use ansible_utils::prelude::*;

ModuleArgs! {
    #[derive(Debug)]
    pub struct TestArgs {
        /// Required parameter.
        pub name: String,
        /// Optional parameter with a default.
        #[serde(default)]
        pub greeting: Option<String>,
        /// Boolean parameters default to false when the field asks for it.
        #[serde(default)]
        pub force: bool,
        /// Serde attributes on fields keep working.
        #[serde(alias = "old_name")]
        pub new_name: Option<String>,
    }
}

ModuleResult! {
    #[derive(Debug)]
    pub struct TestResult {
        pub message: String,
    }
}

ModuleArgs! {
    pub struct EmptyArgs {}
}

ModuleResult! {
    pub struct EmptyResult {}
}

#[test]
fn empty_argument_structs_work() {
    let args = EmptyArgs::from_json_str(r#"{"_ansible_check_mode": true}"#).unwrap();
    assert!(args.check_mode());
    assert!(!args.diff());
    assert_eq!(args.verbosity(), 0);
    assert!(args.unknown_params().is_empty());
    assert_eq!(EmptyArgs::new().module_name(), "");
}

#[test]
fn empty_result_structs_work() {
    let mut result = EmptyResult::new();
    result.set("path", "/tmp/x");
    let json = result.json_string();
    assert!(json.contains(r#""path":"/tmp/x""#), "{json}");
    assert!(json.contains(r#""changed":false"#), "{json}");
}

#[test]
fn parses_the_controller_envelope() {
    let args = TestArgs::from_json_str(
        r#"{
            "ANSIBLE_MODULE_ARGS": {
                "name": "World",
                "_ansible_check_mode": true,
                "_ansible_verbosity": 4,
                "_ansible_module_name": "test",
                "_ansible_diff": true,
                "_ansible_no_log": false
            }
        }"#,
    )
    .unwrap();

    assert_eq!(args.name, "World");
    assert_eq!(args.greeting, None);
    assert!(!args.force);
    assert!(args.check_mode());
    assert!(args.diff());
    assert!(!args.no_log());
    assert_eq!(args.verbosity(), 4);
    assert_eq!(args.module_name(), "test");
    assert!(args.unknown_params().is_empty());
}

#[test]
fn accepts_legacy_unwrapped_arguments() {
    let args = TestArgs::from_json_str(r#"{"name": "World"}"#).unwrap();
    assert_eq!(args.name, "World");
}

#[test]
fn missing_required_parameter_is_an_error() {
    let error = TestArgs::from_json_str(r#"{"greeting": "Hi"}"#).unwrap_err();
    assert!(error.to_string().contains("name"), "{error}");
}

#[test]
fn bool_parameters_accept_string_spellings() {
    let args =
        TestArgs::from_json_str(r#"{"name": "World", "_ansible_check_mode": "yes"}"#).unwrap();
    assert!(args.check_mode());
}

#[test]
fn field_aliases_and_unknown_parameters_work() {
    let args =
        TestArgs::from_json_str(r#"{"name": "World", "old_name": "legacy", "bogus": 1}"#).unwrap();
    assert_eq!(args.new_name.as_deref(), Some("legacy"));
    assert_eq!(args.unknown_params(), vec!["bogus"]);
}

#[test]
fn typed_results_include_base_and_declared_fields() {
    let mut result = TestResult::new("hello".to_string());
    result.set_changed(true);
    result.warn("careful");

    let json = result.json_string();
    assert!(json.contains(r#""message":"hello""#), "{json}");
    assert!(json.contains(r#""changed":true"#), "{json}");
    assert!(json.contains(r#""warnings":["careful"]"#), "{json}");
}

#[test]
fn typed_results_serialize_declared_fields_too() {
    let mut result = TestResult::new("hello".to_string());
    result.set("extra_key", 42);
    result.set_diff("before", "after");

    let json = result.json_string();
    assert!(json.contains(r#""message":"hello""#), "{json}");
    assert!(json.contains(r#""extra_key":42"#), "{json}");
    assert!(json.contains(r#""before":"before""#), "{json}");
    assert!(json.contains(r#""after":"after""#), "{json}");
}

#[test]
fn internal_parameters_never_become_module_parameters() {
    let args = TestArgs::from_json_str(
        r#"{"name": "World", "_ansible_tmpdir": "/tmp", "_ansible_socket": "/tmp/s"}"#,
    )
    .unwrap();
    assert_eq!(args.ansible().tmpdir.as_deref(), Some("/tmp"));
    assert_eq!(args.ansible().socket.as_deref(), Some("/tmp/s"));
    assert!(args.unknown_params().is_empty());
}
