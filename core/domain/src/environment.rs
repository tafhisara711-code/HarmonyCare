// Classification: SHARED_ENGINEERING
//! Deployment environment, used to make development-only adapters fail closed.

use std::fmt;

/// The environment a harmonyCare Core process runs in.
///
/// Only [`DeploymentEnvironment::Development`] can start in this slice.
/// [`DeploymentEnvironment::Production`] is representable so that the refusal
/// is explicit and testable: no production identity provider (K4) or policy
/// engine (K3, DG-POL-01) exists yet, so every development-only adapter
/// refuses to construct for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeploymentEnvironment {
    /// Local engineering use with synthetic data only.
    Development,
    /// Any institutional deployment. Not supported by this slice.
    Production,
}

impl DeploymentEnvironment {
    /// Parses the `HARMONYCARE_ENV` value. A missing or unknown value is an error,
    /// never a silent default.
    pub fn parse(value: Option<&str>) -> Result<Self, EnvironmentError> {
        match value.map(str::trim) {
            Some("development") => Ok(Self::Development),
            Some("production") => Ok(Self::Production),
            Some(other) => Err(EnvironmentError::Unknown(other.to_owned())),
            None => Err(EnvironmentError::Missing),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Development => "development",
            Self::Production => "production",
        }
    }

    pub fn is_development(self) -> bool {
        matches!(self, Self::Development)
    }
}

impl fmt::Display for DeploymentEnvironment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EnvironmentError {
    #[error("HARMONYCARE_ENV is not set; set it to \"development\" for local synthetic-data use")]
    Missing,
    #[error("HARMONYCARE_ENV has unknown value {0:?}; expected \"development\" or \"production\"")]
    Unknown(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_requires_an_explicit_known_value() {
        assert_eq!(
            DeploymentEnvironment::parse(Some("development")),
            Ok(DeploymentEnvironment::Development)
        );
        assert_eq!(
            DeploymentEnvironment::parse(Some("production")),
            Ok(DeploymentEnvironment::Production)
        );
        assert_eq!(
            DeploymentEnvironment::parse(None),
            Err(EnvironmentError::Missing)
        );
        assert!(matches!(
            DeploymentEnvironment::parse(Some("dev")),
            Err(EnvironmentError::Unknown(_))
        ));
        assert!(matches!(
            DeploymentEnvironment::parse(Some("Development")),
            Err(EnvironmentError::Unknown(_))
        ));
    }
}
