// Classification: SHARED_ENGINEERING
//! Namespaced wire names for commands, queries, events and roles
//! (TPS §7.3 R3: extensions live in namespaces and never collide).
//!
//! A name is lower-case dot-separated segments of `a-z`, `0-9` and `_`. The
//! first segment is the namespace layer:
//!
//! | Layer | Form | Example |
//! | :--- | :--- | :--- |
//! | Core | `core.<name>...` | `core.journal.head.read` |
//! | Profile | `profile.<profile>.<name>...` | `profile.hospital.ops.resource.register` |
//! | Jurisdiction | `jurisdiction.<pack>.<name>...` | (none yet) |
//! | Institution | `institution.<id>.<name>...` | (none yet) |

use std::fmt;

/// The namespace layer a wire name belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Namespace {
    Core,
    Profile(String),
    Jurisdiction(String),
    Institution(String),
}

impl fmt::Display for Namespace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Core => f.write_str("core"),
            Self::Profile(p) => write!(f, "profile.{p}"),
            Self::Jurisdiction(j) => write!(f, "jurisdiction.{j}"),
            Self::Institution(i) => write!(f, "institution.{i}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{name:?} is not a valid namespaced wire name: {reason}")]
pub struct NameError {
    pub name: String,
    pub reason: &'static str,
}

pub const MAX_NAME_LEN: usize = 128;

/// Checks a wire name and returns its namespace.
pub fn namespace_of(name: &str) -> Result<Namespace, NameError> {
    let fail = |reason| NameError {
        name: name.to_owned(),
        reason,
    };
    if name.len() > MAX_NAME_LEN {
        return Err(fail("longer than 128 characters"));
    }
    let segments: Vec<&str> = name.split('.').collect();
    let valid_segment = |s: &&str| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    };
    if !segments.iter().all(valid_segment) {
        return Err(fail("segments must be non-empty a-z, 0-9 or _"));
    }
    match segments.as_slice() {
        ["core", _, ..] => Ok(Namespace::Core),
        ["profile", owner, _, ..] => Ok(Namespace::Profile((*owner).to_owned())),
        ["jurisdiction", owner, _, ..] => Ok(Namespace::Jurisdiction((*owner).to_owned())),
        ["institution", owner, _, ..] => Ok(Namespace::Institution((*owner).to_owned())),
        _ => Err(fail(
            "must start with core.<name>, profile.<profile>.<name>, \
             jurisdiction.<pack>.<name> or institution.<id>.<name>",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_each_namespace_layer() {
        assert_eq!(namespace_of("core.journal.head.read"), Ok(Namespace::Core));
        assert_eq!(
            namespace_of("profile.hospital.ops.resource.register"),
            Ok(Namespace::Profile("hospital".to_owned()))
        );
        assert_eq!(
            namespace_of("jurisdiction.ma.report"),
            Ok(Namespace::Jurisdiction("ma".to_owned()))
        );
        assert_eq!(
            namespace_of("institution.synthetic_a.rule"),
            Ok(Namespace::Institution("synthetic_a".to_owned()))
        );
    }

    #[test]
    fn refuses_unnamespaced_or_malformed_names() {
        for bad in [
            "ops.resource.register",
            "core",
            "profile.hospital",
            "Core.journal",
            "core..journal",
            "core.journal-head",
            "",
        ] {
            assert!(namespace_of(bad).is_err(), "{bad:?}");
        }
    }
}
