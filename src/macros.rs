//! Macros that generate module argument and result types.
//!
//! Both macros are exported at the crate root, so `ansible_utils::ModuleArgs!`
//! and `ansible_utils::ModuleResult!` work, and are re-exported by the
//! [prelude](crate::prelude).
//!
//! Everything the generated code needs is referenced through `$crate`, so a
//! module crate only depends on `ansible_utils`; it does not need `serde` or
//! `serde_json` in its own dependencies.

/// Declare the parameters of an Ansible module.
///
/// Generates a struct that deserializes the parameters Ansible sends — both
/// the `_ansible_*` internals and your own fields — plus constructors and
/// accessors. Fields are plain Rust types; serde attributes such as
/// `#[serde(default)]` or `#[serde(alias = "old_name")]` can be put on them,
/// and a field that is not an `Option` is required.
///
/// ```text
/// ansible_utils::ModuleArgs! {
///     #[derive(Debug)]
///     pub struct GreetArgs {
///         /// Name to greet.
///         pub name: String,
///         /// Greeting to use.
///         #[serde(default)]
///         pub greeting: Option<String>,
///     }
/// }
/// ```
///
/// That expands to a `GreetArgs` with `name`, `greeting` and a public
/// `ansible: AnsibleArgs` field, plus:
///
/// * `GreetArgs::new(name, greeting)` — build arguments in code and in tests.
/// * `GreetArgs::load()` — read `argv[1]`/stdin and parse, returning
///   `Result<Self, Error>`.
/// * `GreetArgs::load_or_exit()` — same, but reports a parse failure or an
///   unsupported parameter as a module failure and exits, like Ansible's own
///   argument validation.
/// * `GreetArgs::from_args_file(path)` — parse a JSON arguments file.
/// * `check_mode()`, `diff()`, `no_log()`, `verbosity()`, `module_name()`,
///   `unknown_params()` — shortcuts to the internal parameters.
#[macro_export]
macro_rules! ModuleArgs {
    (
        $(#[$struct_meta:meta])*
        $vis:vis struct $name:ident {
            $(
                $(#[$field_meta:meta])*
                $fvis:vis $field:ident : $field_ty:ty
            ),* $(,)?
        }
    ) => {
        $(#[$struct_meta])*
        #[derive($crate::__private::serde::Deserialize, $crate::__private::serde::Serialize)]
        #[allow(dead_code)]
        $vis struct $name {
            /// The internal `_ansible_*` parameters of this invocation.
            #[serde(flatten)]
            pub ansible: $crate::AnsibleArgs,
            $(
                $(#[$field_meta])*
                $fvis $field : $field_ty,
            )*
        }

        impl $name {
            /// Build the arguments from explicit values, using the default
            /// internal parameters.
            #[allow(dead_code)]
            pub fn new($($field: $field_ty),*) -> Self {
                Self {
                    ansible: $crate::AnsibleArgs::default(),
                    $($field),*
                }
            }

            /// The internal `_ansible_*` parameters of this invocation.
            #[allow(dead_code)]
            pub fn ansible(&self) -> &$crate::AnsibleArgs {
                &self.ansible
            }

            /// `_ansible_check_mode`: do not change anything.
            #[allow(dead_code)]
            pub fn check_mode(&self) -> bool {
                self.ansible.check_mode()
            }

            /// `_ansible_diff`: collect `before`/`after` data.
            #[allow(dead_code)]
            pub fn diff(&self) -> bool {
                self.ansible.diff()
            }

            /// `_ansible_no_log`: never log arguments or results.
            #[allow(dead_code)]
            pub fn no_log(&self) -> bool {
                self.ansible.no_log()
            }

            /// `_ansible_verbosity`.
            #[allow(dead_code)]
            pub fn verbosity(&self) -> u32 {
                self.ansible.verbosity()
            }

            /// `_ansible_module_name`.
            #[allow(dead_code)]
            pub fn module_name(&self) -> &str {
                self.ansible.module_name()
            }

            /// `_ansible_ignore_unknown_opts`.
            #[allow(dead_code)]
            pub fn ignore_unknown_opts(&self) -> bool {
                self.ansible.ignore_unknown_opts()
            }

            /// Parameters that matched no field of this struct.
            #[allow(dead_code)]
            pub fn unknown_params(&self) -> Vec<&str> {
                self.ansible.unknown_params().collect()
            }

            /// Parse arguments from a JSON file, with or without the
            /// `ANSIBLE_MODULE_ARGS` envelope.
            #[allow(dead_code)]
            pub fn from_args_file<P: AsRef<std::path::Path>>(path: P) -> $crate::Result<Self> {
                $crate::args::parse_file(path)
            }

            /// Parse arguments from a JSON string.
            #[allow(dead_code)]
            pub fn from_json_str(text: &str) -> $crate::Result<Self> {
                $crate::args::parse_str(text)
            }

            /// Read and parse the arguments of the current invocation.
            #[allow(dead_code)]
            pub fn load() -> $crate::Result<Self> {
                $crate::args::load()
            }

            /// Successor of [`load`](Self::load) for `main()`: reports any
            /// problem as a module failure and exits instead of returning.
            ///
            /// Unknown parameters are rejected unless
            /// `_ansible_ignore_unknown_opts` is set, mirroring Ansible's
            /// argument validation.
            #[allow(dead_code)]
            pub fn load_or_exit() -> Self {
                let args = match Self::load() {
                    Ok(args) => args,
                    Err(err) => {
                        let mut result = $crate::ModuleResult::new();
                        result.fail_json(format!("unable to parse module arguments: {err}"))
                    }
                };

                let unknown: Vec<&str> = args.unknown_params();
                if !unknown.is_empty() && !args.ignore_unknown_opts() {
                    let mut result = $crate::ModuleResult::for_args(args.ansible());
                    result.set("unsupported_parameters", &unknown);
                    let name = match args.module_name() {
                        "" => "unknown",
                        name => name,
                    };
                    result.fail_json(format!(
                        "Unsupported parameters for ({}) module: {}.",
                        name,
                        unknown.join(", ")
                    ))
                }

                args
            }
        }
    };
}

/// Declare a typed module result.
///
/// Generates a struct that flattens a [`ModuleResult`](struct@crate::ModuleResult)
/// (so `msg`, `changed`, `failed`, `warnings`, `deprecations`, `diff` and
/// `traceback` are always available) and adds the fields you declare:
///
/// ```text
/// ansible_utils::ModuleResult! {
///     #[derive(Debug)]
///     pub struct GreetResult {
///         pub greeting: String,
///     }
/// }
/// ```
///
/// The generated type has `new(greeting)`, `set`, `warn`, `deprecate`,
/// `set_changed`, `set_msg`, `set_diff`, `debug`, `exit_json` and `fail_json`.
/// The last two serialize the whole struct, so declared fields are included in
/// the JSON Ansible receives.
#[macro_export]
macro_rules! ModuleResult {
    (
        $(#[$struct_meta:meta])*
        $vis:vis struct $name:ident {
            $(
                $(#[$field_meta:meta])*
                $fvis:vis $field:ident : $field_ty:ty
            ),* $(,)?
        }
    ) => {
        $(#[$struct_meta])*
        #[derive($crate::__private::serde::Serialize)]
        #[allow(dead_code)]
        $vis struct $name {
            /// The common result fields.
            #[serde(flatten)]
            pub base: $crate::ModuleResult,
            $(
                $(#[$field_meta])*
                $fvis $field : $field_ty,
            )*
        }

        impl $name {
            /// Build the result from the declared fields.
            #[allow(dead_code)]
            pub fn new($($field: $field_ty),*) -> Self {
                Self {
                    base: $crate::ModuleResult::new(),
                    $($field),*
                }
            }

            /// The common result fields.
            #[allow(dead_code)]
            pub fn base(&self) -> &$crate::ModuleResult {
                &self.base
            }

            /// The common result fields, mutably.
            #[allow(dead_code)]
            pub fn base_mut(&mut self) -> &mut $crate::ModuleResult {
                &mut self.base
            }

            /// Add a top level key to the result.
            #[allow(dead_code)]
            pub fn set(
                &mut self,
                key: impl Into<String>,
                value: impl $crate::__private::serde::Serialize,
            ) -> &mut Self {
                self.base.set(key, value);
                self
            }

            /// Set whether the module changed the target.
            #[allow(dead_code)]
            pub fn set_changed(&mut self, changed: bool) -> &mut Self {
                self.base.set_changed(changed);
                self
            }

            /// Set the user facing message.
            #[allow(dead_code)]
            pub fn set_msg(&mut self, msg: impl Into<String>) -> &mut Self {
                self.base.set_msg(msg);
                self
            }

            /// Record a warning.
            #[allow(dead_code)]
            pub fn warn(&mut self, warning: impl Into<String>) -> &mut Self {
                self.base.warn(warning);
                self
            }

            /// Record a deprecation notice.
            #[allow(dead_code)]
            pub fn deprecate(&mut self, deprecation: impl Into<$crate::Deprecation>) -> &mut Self {
                self.base.deprecate(deprecation);
                self
            }

            /// Set the `diff` key from a `before` and an `after` document.
            #[allow(dead_code)]
            pub fn set_diff(
                &mut self,
                before: impl $crate::__private::serde::Serialize,
                after: impl $crate::__private::serde::Serialize,
            ) -> &mut Self {
                self.base.set_diff(before, after);
                self
            }

            /// Emit a debug message on stderr, if the run asked for it.
            #[allow(dead_code)]
            pub fn debug(&self, msg: impl std::fmt::Display) {
                self.base.debug(msg);
            }

            /// This result serialized as a single line of JSON.
            #[allow(dead_code)]
            pub fn json_string(&self) -> String {
                $crate::__private::serde_json::to_string(self).unwrap_or_else(|err| {
                    format!(r#"{{"failed":true,"msg":"failed to serialize module result: {err}"}}"#)
                })
            }

            /// Write the result and exit successfully (`0`).
            #[allow(dead_code)]
            pub fn exit_json(&mut self, msg: Option<String>) -> ! {
                if let Some(msg) = msg {
                    self.base.msg = Some(msg);
                }
                $crate::result::emit(self, 0)
            }

            /// Mark the result failed, write it and exit with `1`.
            #[allow(dead_code)]
            pub fn fail_json(&mut self, msg: impl Into<String>) -> ! {
                self.base.failed = true;
                self.base.msg = Some(msg.into());
                $crate::result::emit(self, 1)
            }
        }
    };
}
