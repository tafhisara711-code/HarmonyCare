// Classification: SHARED_ENGINEERING
//! Integration-test harness.
//!
//! Each test gets its own throwaway database on the server named by
//! `HARMONYCARE_TEST_DATABASE_URL`, and drops it afterwards, even if the test
//! panics. The role in that URL must be allowed to create databases. All data
//! is synthetic; the institution and actors carry `synthetic` in their names
//! and the identifiers use the reserved `example.org` domain (RFC 2606).

#![allow(dead_code, clippy::unwrap_used)]

use std::str::FromStr;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{HeaderMap, Request, StatusCode, header};
use harmonycare_domain::DeploymentEnvironment;
use harmonycare_domain::journal::InstitutionId;
use harmonycare_runtime::config::{Config, DatabaseConfig};
use serde_json::{Value, json};
use sqlx::postgres::PgConnectOptions;
use sqlx::{AssertSqlSafe, Connection, PgConnection, Row};
use tower::ServiceExt;
use uuid::Uuid;

pub const ENV_TEST_DATABASE_URL: &str = "HARMONYCARE_TEST_DATABASE_URL";
pub const INSTITUTION: &str = "synthetic-hospital.example.org";
pub const EDITOR: &str = "dev-actor:synthetic-ops-coordinator";
pub const VIEWER: &str = "dev-actor:synthetic-ward-viewer";
pub const UNASSIGNED: &str = "dev-actor:synthetic-unassigned";

pub struct TestDb {
    admin: PgConnectOptions,
    pub options: PgConnectOptions,
    name: String,
}

impl TestDb {
    pub async fn create() -> Self {
        let url = std::env::var(ENV_TEST_DATABASE_URL).unwrap_or_else(|_| {
            panic!(
                "{ENV_TEST_DATABASE_URL} is not set. Integration tests need a PostgreSQL role \
                 that may CREATE DATABASE; see core/README.md"
            )
        });
        let admin = PgConnectOptions::from_str(&url)
            .unwrap_or_else(|_| panic!("{ENV_TEST_DATABASE_URL} is not a valid PostgreSQL URL"));
        let name = format!("harmonycare_test_{}", Uuid::new_v4().simple());
        let mut conn = PgConnection::connect_with(&admin)
            .await
            .expect("connect to the test PostgreSQL server");
        // `name` is generated above from a UUID, never from input.
        sqlx::raw_sql(AssertSqlSafe(format!("CREATE DATABASE {name}")))
            .execute(&mut conn)
            .await
            .expect("create the test database");
        let _ = conn.close().await;
        let options = admin.clone().database(&name);
        Self {
            admin,
            options,
            name,
        }
    }

    pub fn config(&self) -> Config {
        self.config_for(INSTITUTION)
    }

    pub fn config_for(&self, institution: &str) -> Config {
        let mut database = DatabaseConfig::from_options(self.options.clone());
        database.max_connections = 5;
        Config {
            environment: DeploymentEnvironment::Development,
            database,
            institution: InstitutionId::parse(institution).expect("institution id"),
            bind: "127.0.0.1:0".parse().expect("bind"),
        }
    }

    /// A direct connection for assertions and fault injection.
    pub async fn connect(&self) -> PgConnection {
        PgConnection::connect_with(&self.options)
            .await
            .expect("connect")
    }
}

impl Drop for TestDb {
    fn drop(&mut self) {
        let admin = self.admin.clone();
        let name = self.name.clone();
        // Drop may run during a panic and outside any async context, so the
        // database is dropped on a dedicated thread with its own runtime.
        let _ = std::thread::spawn(move || {
            let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            runtime.block_on(async move {
                if let Ok(mut conn) = PgConnection::connect_with(&admin).await {
                    let _ = sqlx::raw_sql(AssertSqlSafe(format!(
                        "DROP DATABASE IF EXISTS {name} WITH (FORCE)"
                    )))
                    .execute(&mut conn)
                    .await;
                    let _ = conn.close().await;
                }
            });
        })
        .join();
    }
}

/// A synthetic `profile.hospital.ops.resource.register` command.
pub fn register(command_id: Uuid, local_value: &str) -> Value {
    json!({
        "command_id": command_id,
        "type": "profile.hospital.ops.resource.register",
        "body": {
            "kind": "operating_room",
            "local_id": { "namespace": "synthetic.example.org", "value": local_value },
            "display_name": format!("Synthetic Operating Room {local_value}")
        }
    })
}

pub struct Reply {
    pub status: StatusCode,
    pub body: Value,
    pub headers: HeaderMap,
}

pub async fn send_bytes(
    router: &Router,
    method: &str,
    path: &str,
    authorization: Option<&str>,
    body: Option<Vec<u8>>,
) -> Reply {
    let mut builder = Request::builder().method(method).uri(path);
    if let Some(value) = authorization {
        builder = builder.header(header::AUTHORIZATION, value);
    }
    let body = match body {
        Some(bytes) => {
            builder = builder.header(header::CONTENT_TYPE, "application/json");
            Body::from(bytes)
        }
        None => Body::empty(),
    };
    let response = router
        .clone()
        .oneshot(builder.body(body).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    let body = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()))
    };
    Reply {
        status,
        body,
        headers,
    }
}

pub async fn post_command(router: &Router, credential: &str, command: &Value) -> Reply {
    send_bytes(
        router,
        "POST",
        "/v0/commands",
        Some(&format!("Bearer {credential}")),
        Some(serde_json::to_vec(command).unwrap()),
    )
    .await
}

pub async fn get(router: &Router, path: &str, credential: Option<&str>) -> Reply {
    let authorization = credential.map(|c| format!("Bearer {c}"));
    send_bytes(router, "GET", path, authorization.as_deref(), None).await
}

/// Row counts that make up institutional state, for no-change assertions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StateCounts {
    pub journal_events: i64,
    pub head_sequence: i64,
    pub resources: i64,
    pub receipts: i64,
    pub projection_checkpoint: i64,
}

impl StateCounts {
    pub const EMPTY: Self = Self {
        journal_events: 0,
        head_sequence: 0,
        resources: 0,
        receipts: 0,
        projection_checkpoint: 0,
    };

    pub fn with_events(n: i64) -> Self {
        Self {
            journal_events: n,
            head_sequence: n,
            resources: n,
            receipts: n,
            projection_checkpoint: n,
        }
    }
}

pub async fn counts(conn: &mut PgConnection) -> StateCounts {
    let row = sqlx::query(
        "SELECT (SELECT count(*) FROM journal_events) AS journal_events, \
                (SELECT last_sequence FROM journal_head) AS head_sequence, \
                (SELECT count(*) FROM hospital_ops_resources) AS resources, \
                (SELECT count(*) FROM command_receipts) AS receipts, \
                (SELECT last_sequence FROM projection_checkpoints WHERE projection = 'profile.hospital.ops.resources') \
                    AS projection_checkpoint",
    )
    .fetch_one(&mut *conn)
    .await
    .unwrap();
    StateCounts {
        journal_events: row.get("journal_events"),
        head_sequence: row.get("head_sequence"),
        resources: row.get("resources"),
        receipts: row.get("receipts"),
        projection_checkpoint: row.get("projection_checkpoint"),
    }
}

/// (action, outcome, reason_code, policy_decision) per audit record, in order.
pub async fn audit_trail(
    conn: &mut PgConnection,
) -> Vec<(String, String, Option<String>, Option<String>)> {
    sqlx::query(
        "SELECT action, outcome, reason_code, policy_decision FROM audit_records ORDER BY record_id",
    )
    .fetch_all(&mut *conn)
    .await
    .unwrap()
    .iter()
    .map(|r| {
        (
            r.get("action"),
            r.get("outcome"),
            r.get("reason_code"),
            r.get("policy_decision"),
        )
    })
    .collect()
}

pub fn error_code(reply: &Reply) -> &str {
    reply.body["error"]["code"].as_str().unwrap_or("<none>")
}
