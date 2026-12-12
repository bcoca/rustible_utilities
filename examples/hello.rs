//! A complete, minimal Ansible module written with `ansible_utils`.
//!
//! Build it and use the binary as a module:
//!
//! ```text
//! cargo build --release --example hello
//! mkdir -p library && cp target/release/examples/hello library/
//! ANSIBLE_LIBRARY=./library ansible localhost -m hello -a 'name=World'
//! ```
//!
//! Or run it the way Ansible does, without Ansible:
//!
//! ```text
//! echo '{"ANSIBLE_MODULE_ARGS": {"name": "World"}}' | cargo run -q --example hello
//! cargo run -q --example hello -- '{"name": "World", "_ansible_check_mode": true}'
//! ```

use ansible_utils::prelude::*;

ModuleArgs! {
    #[derive(Debug)]
    pub struct HelloArgs {
        /// Who to greet.
        pub name: String,
        /// Greeting to use, defaults to `Hello`.
        #[serde(default)]
        pub greeting: Option<String>,
        /// End the greeting with an exclamation mark.
        #[serde(default)]
        pub punctuation: bool,
        /// How many times to repeat the greeting.
        #[serde(default, alias = "repeat")]
        pub times: u32,
    }
}

fn main() {
    // Reads `argv[1]` (a file or inline JSON) or standard input, validates
    // unsupported parameters, and exits with a proper failure result if the
    // parameters cannot be parsed.
    let args = HelloArgs::load_or_exit();

    let mut result = ModuleResult::for_args(args.ansible());
    result.debug(format!("greeting {:?}", args.name));

    let greeting = args.greeting.as_deref().unwrap_or("Hello");
    let mut base = format!("{greeting}, {}", args.name);
    if args.punctuation {
        base.push('!');
        result.deprecate(
            Deprecation::new("the 'punctuation' option is deprecated")
                .with_version("0.2.0")
                .with_collection_name("example.hello"),
        );
    }

    // `times` is aliased as `repeat`, so both spellings work.
    let times = args.times.max(1);
    let message = vec![base; times as usize].join(" ");

    if args.name.trim().is_empty() {
        result.warn("greeting an empty name");
    }

    result.set("message", &message);
    result.set("times", args.times);
    if args.diff() {
        // Only report a diff when the run asked for one.
        result.set_diff("", &message);
    }

    if args.check_mode() {
        // In check mode nothing is done, but the module still reports whether
        // it would have changed anything.
        result.set_changed(!args.name.trim().is_empty());
        result.set_msg(format!("would greet {times} time(s)"));
        result.exit_json(None);
    }

    result.set_changed(true);
    result.exit_json(Some(message));
}
