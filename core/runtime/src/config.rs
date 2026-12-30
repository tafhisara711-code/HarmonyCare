// Classification: SHARED_ENGINEERING
//! Process configuration, read from the environment. Every value is
//! required or has a safe default, and anything else fails closed.

use std::fmt;
use std::net::SocketAddr;
use std::str::FromStr;

use harmonycare_domain::journal::InstitutionId;
use harmonycare_domain::{DeploymentEnvironment, EnvironmentError};
use sqlx::postgres::PgConnectOptions;

pub const ENV_ENVIRONMENT: &str = "HARMONYCARE_ENV";
pub const ENV_DATABASE_URL: &str = "HARMONYCARE_DATABASE_URL";
pub const ENV_INSTITUTION_ID: &str = "HARMONYCARE_INSTITUTION_ID";
pub const ENV_BIND: &str = "HARMONYCARE_BIND";
pub const DEFAULT_BIND: &str = "127.0.0.1:8080";

/// Database connection settings. They may contain a password, so `Debug`
/// never prints them.
#[derive(Clone)]
pub struct DatabaseConfig {
    options: PgConnectOptions,
    pub max_connections: u32,
}

impl DatabaseConfig {
    pub fn from_url(url: &str) -> Result<Self, ConfigError> {
        // The parse error may echo parts of the URL, so it is not kept.
        let options =
            PgConnectOptions::from_str(url).map_err(|_| ConfigError::InvalidDatabaseUrl)?;
        Ok(Self::from_options(options))
    }

    pub fn from_options(options: PgConnectOptions) -> Self {
        Self {
            options,
            max_connections: 10,
        }
    }

    pub fn options(&self) -> &PgConnectOptions {
        &self.options
    }
}

impl fmt::Debug for DatabaseConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DatabaseConfig")
            .field("options", &"<redacted>")
            .field("max_connections", &self.max_connections)
            .finish()
    }
}

#[derive(Debug, Clone)]
pub struct Config {
    pub environment: DeploymentEnvironment,
    pub database: DatabaseConfig,
    pub institution: InstitutionId,
    pub bind: SocketAddr,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ConfigError {
    #[error(transparent)]
    Environment(#[from] EnvironmentError),
    #[error(
        "the {0} environment is not supported: no production identity provider (K4) or \
         policy engine (K3, DG-POL-01) exists yet, so the service refuses to start"
    )]
    NoProductionAdapters(DeploymentEnvironment),
    #[error("{0} is not set")]
    Missing(&'static str),
    #[error("{ENV_DATABASE_URL} is not a valid PostgreSQL connection URL")]
    InvalidDatabaseUrl,
    #[error("{ENV_INSTITUTION_ID} must be 3 to 128 characters of a-z, 0-9, '.' or '-'")]
    InvalidInstitutionId,
    #[error("{ENV_BIND} is not a socket address such as {DEFAULT_BIND}")]
    InvalidBind,
    #[error(
        "{ENV_BIND} must be a loopback address in the development environment, because the \
         development identity adapter checks no secret"
    )]
    NonLoopbackBind,
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|key| std::env::var(key).ok())
    }

    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let environment = DeploymentEnvironment::parse(lookup(ENV_ENVIRONMENT).as_deref())?;
        if !environment.is_development() {
            return Err(ConfigError::NoProductionAdapters(environment));
        }
        let url = lookup(ENV_DATABASE_URL).ok_or(ConfigError::Missing(ENV_DATABASE_URL))?;
        let database = DatabaseConfig::from_url(&url)?;
        let institution = lookup(ENV_INSTITUTION_ID)
            .ok_or(ConfigError::Missing(ENV_INSTITUTION_ID))
            .and_then(|v| {
                InstitutionId::parse(v.trim()).ok_or(ConfigError::InvalidInstitutionId)
            })?;
        let bind: SocketAddr = lookup(ENV_BIND)
            .as_deref()
            .unwrap_or(DEFAULT_BIND)
            .parse()
            .map_err(|_| ConfigError::InvalidBind)?;
        if !bind.ip().is_loopback() {
            return Err(ConfigError::NonLoopbackBind);
        }
        Ok(Self {
            environment,
            database,
            institution,
            bind,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    const SECRET: &str = "not-a-real-password";

    fn lookup(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        move |key| map.get(key).cloned()
    }

    fn base() -> Vec<(&'static str, &'static str)> {
        vec![
            (ENV_ENVIRONMENT, "development"),
            (
                ENV_DATABASE_URL,
                "postgres://harmonycare:not-a-real-password@127.0.0.1:5432/harmonycare_dev",
            ),
            (ENV_INSTITUTION_ID, "synthetic-hospital.example.org"),
        ]
    }

    #[test]
    fn accepts_a_complete_development_configuration() {
        let config = Config::from_lookup(lookup(&base())).expect("valid");
        assert_eq!(config.environment, DeploymentEnvironment::Development);
        assert_eq!(config.bind.to_string(), DEFAULT_BIND);
    }

    #[test]
    fn fails_closed_outside_development() {
        let mut pairs = base();
        pairs[0] = (ENV_ENVIRONMENT, "production");
        assert_eq!(
            Config::from_lookup(lookup(&pairs)).expect_err("expected an error"),
            ConfigError::NoProductionAdapters(DeploymentEnvironment::Production)
        );
        pairs.remove(0);
        assert!(matches!(
            Config::from_lookup(lookup(&pairs)).expect_err("expected an error"),
            ConfigError::Environment(EnvironmentError::Missing)
        ));
    }

    #[test]
    fn refuses_non_loopback_bind_and_missing_values() {
        let mut pairs = base();
        pairs.push((ENV_BIND, "0.0.0.0:8080"));
        assert_eq!(
            Config::from_lookup(lookup(&pairs)).expect_err("expected an error"),
            ConfigError::NonLoopbackBind
        );

        let mut pairs = base();
        pairs.retain(|(k, _)| *k != ENV_INSTITUTION_ID);
        assert_eq!(
            Config::from_lookup(lookup(&pairs)).expect_err("expected an error"),
            ConfigError::Missing(ENV_INSTITUTION_ID)
        );
    }

    #[test]
    fn debug_output_never_contains_the_password() {
        let config = Config::from_lookup(lookup(&base())).expect("valid");
        let printed = format!("{config:?}");
        assert!(!printed.contains(SECRET), "{printed}");
        assert!(printed.contains("<redacted>"));
    }
}
