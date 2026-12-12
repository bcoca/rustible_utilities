//! Deprecation notices returned to Ansible with the module result.

use serde::{Deserialize, Serialize};

/// A deprecation notice, serialized into the `deprecations` list of a result.
///
/// Ansible expects at least `msg`; `version` (the release that removes the
/// functionality) or `date` (`YYYY-MM-DD`), and `collection_name` are
/// optional. Specify `version` or `date`, but not both.
///
/// ```
/// use ansible_utils::Deprecation;
///
/// let deprecation = Deprecation::new("the 'foo' option is deprecated")
///     .with_version("2.0.0")
///     .with_collection_name("example.general");
///
/// assert_eq!(deprecation.msg, "the 'foo' option is deprecated");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Deprecation {
    /// Why the functionality is deprecated. Serialized as `msg` because that
    /// is the key Ansible reads; `why` is accepted as an alias when parsing.
    #[serde(alias = "why")]
    pub msg: String,

    /// Release that removes the functionality.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,

    /// Date (`YYYY-MM-DD`) the functionality is removed on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,

    /// Collection the deprecated functionality lives in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collection_name: Option<String>,
}

impl Deprecation {
    /// Create a deprecation notice with the given explanation.
    pub fn new(msg: impl Into<String>) -> Self {
        Deprecation {
            msg: msg.into(),
            version: None,
            date: None,
            collection_name: None,
        }
    }

    /// Set the release that removes the functionality.
    pub fn with_version(mut self, version: impl Into<String>) -> Self {
        self.version = Some(version.into());
        self
    }

    /// Set the date (`YYYY-MM-DD`) the functionality is removed on.
    pub fn with_date(mut self, date: impl Into<String>) -> Self {
        self.date = Some(date.into());
        self
    }

    /// Set the collection the deprecated functionality lives in.
    pub fn with_collection_name(mut self, collection_name: impl Into<String>) -> Self {
        self.collection_name = Some(collection_name.into());
        self
    }
}

impl From<&str> for Deprecation {
    fn from(msg: &str) -> Self {
        Deprecation::new(msg)
    }
}

impl From<String> for Deprecation {
    fn from(msg: String) -> Self {
        Deprecation::new(msg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_the_ansible_contract() {
        let deprecation = Deprecation::new("use bar instead")
            .with_version("2.0.0")
            .with_collection_name("example.general");
        let json = serde_json::to_value(&deprecation).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "msg": "use bar instead",
                "version": "2.0.0",
                "collection_name": "example.general",
            })
        );
    }

    #[test]
    fn accepts_why_as_an_alias() {
        let deprecation: Deprecation = serde_json::from_str(r#"{"why": "old spelling"}"#).unwrap();
        assert_eq!(deprecation.msg, "old spelling");
    }
}
