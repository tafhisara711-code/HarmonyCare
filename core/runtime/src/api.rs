// Classification: SHARED_ENGINEERING
//! Local HTTP API.
//!
//! PROVISIONAL and platform-internal: the paths, envelope and error codes
//! are not an admitted contract (`harmonycare-engineering/integration/
//! api-contracts/CONTRACT_MODEL.md`; OD-008, OD-015). The `/v0/` prefix
//! marks them as pre-contract. The full reference is
//! `docs/api/local-api-v0.md`.
//!
//! Core routes:
//!
//! | Method and path | Purpose |
//! | :--- | :--- |
//! | `GET /healthz` | Liveness and database reachability. No credential. |
//! | `POST /v0/commands` | Submit a command to K5, for any profile. |
//! | `GET /v0/journal/head` | Read the Journal head: sequence and chain hash (K1). |
//!
//! Profiles mount their read routes under `/v0/profiles/<profile>/...`.

use std::sync::Arc;

use axum::extract::rejection::JsonRejection;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router, middleware};
use harmonycare_domain::engine::Rejection;
use harmonycare_domain::identity::{Actor, AuthenticationError, Authenticator};
use serde::Deserialize;
use serde_json::{Value, json};
use tracing::{error, warn};
use uuid::Uuid;

use crate::error::StoreError;
use crate::execution::{CommandError, CommandRequest, Core, SubmitOutcome};
use crate::query::QueryError;

/// Every response carries this header, so no screen or log can mistake the
/// slice for an institutional system (TPS Appendix E.1, demonstration honesty).
pub const ENVIRONMENT_HEADER: &str = "x-harmonycare-environment";
pub const ENVIRONMENT_LABEL: &str =
    "development; synthetic data only; not for clinical or production use";
const MAX_BODY_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone)]
pub struct AppState {
    pub core: Core,
    pub authenticator: Arc<dyn Authenticator>,
}

/// The Core routes plus every profile's routes, with the shared layers.
pub fn router(state: AppState, profile_routes: Vec<Router<AppState>>) -> Router {
    let mut routes = Router::new()
        .route("/healthz", get(healthz))
        .route("/v0/commands", post(submit_command))
        .route("/v0/journal/head", get(journal_head));
    for extra in profile_routes {
        routes = routes.merge(extra);
    }
    routes
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .layer(middleware::map_response(label_environment))
        .with_state(state)
}

async fn label_environment(mut response: Response) -> Response {
    response.headers_mut().insert(
        ENVIRONMENT_HEADER,
        HeaderValue::from_static(ENVIRONMENT_LABEL),
    );
    response
}

/// The error body every failure uses: `{"error": {"code", "message"}}`.
#[derive(Debug)]
pub struct ApiError {
    status: StatusCode,
    code: &'static str,
    message: String,
}

impl ApiError {
    pub fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
        }
    }

    pub fn internal(err: &dyn std::fmt::Display) -> Self {
        error!(error = %err, "request failed on a storage error");
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal.store_error",
            "the request could not be completed; no partial change was committed",
        )
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = Json(json!({ "error": { "code": self.code, "message": self.message } }));
        let mut response = (self.status, body).into_response();
        if self.status == StatusCode::UNAUTHORIZED {
            response
                .headers_mut()
                .insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
        }
        response
    }
}

impl From<AuthenticationError> for ApiError {
    fn from(err: AuthenticationError) -> Self {
        Self::new(StatusCode::UNAUTHORIZED, err.code(), err.to_string())
    }
}

impl From<StoreError> for ApiError {
    fn from(err: StoreError) -> Self {
        Self::internal(&err)
    }
}

impl From<CommandError> for ApiError {
    fn from(err: CommandError) -> Self {
        match &err {
            CommandError::Rejected(rejection) => {
                let status = match rejection {
                    Rejection::PreconditionFailed { .. } => StatusCode::CONFLICT,
                    Rejection::Invalid { .. } | Rejection::ApprovalUnavailable { .. } => {
                        StatusCode::UNPROCESSABLE_ENTITY
                    }
                };
                Self::new(status, rejection.code(), rejection.to_string())
            }
            CommandError::Denied { reason, .. } => {
                Self::new(StatusCode::FORBIDDEN, reason.code(), err.to_string())
            }
            CommandError::IdempotencyConflict(_) => Self::new(
                StatusCode::CONFLICT,
                "command.idempotency_key_reused",
                err.to_string(),
            ),
            CommandError::Store(store) => Self::internal(store),
        }
    }
}

impl From<QueryError> for ApiError {
    fn from(err: QueryError) -> Self {
        match &err {
            QueryError::Denied { reason, .. } => {
                Self::new(StatusCode::FORBIDDEN, reason.code(), err.to_string())
            }
            QueryError::Store(store) => Self::internal(store),
        }
    }
}

/// Identifies the actor from `Authorization: Bearer <credential>`.
pub fn identify(state: &AppState, headers: &HeaderMap) -> Result<Actor, ApiError> {
    let credential = match headers.get(header::AUTHORIZATION) {
        None => None,
        Some(value) => Some(
            value
                .to_str()
                .ok()
                .and_then(|v| v.strip_prefix("Bearer "))
                .ok_or(AuthenticationError::MalformedCredential)?,
        ),
    };
    state.authenticator.authenticate(credential).map_err(|err| {
        warn!(
            code = err.code(),
            "request without an identified actor refused"
        );
        ApiError::from(err)
    })
}

async fn healthz(State(state): State<AppState>) -> Response {
    let reachable = sqlx::query("SELECT 1")
        .execute(state.core.pool())
        .await
        .is_ok();
    let status = if reachable {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    let body = json!({
        "status": if reachable { "ok" } else { "degraded" },
        "database": if reachable { "reachable" } else { "unreachable" },
        "environment": "development",
        "institution_id": state.core.institution().as_str(),
    });
    (status, Json(body)).into_response()
}

/// The command envelope (provisional).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CommandEnvelope {
    command_id: Uuid,
    #[serde(rename = "type")]
    command_type: String,
    body: Value,
}

async fn submit_command(
    State(state): State<AppState>,
    headers: HeaderMap,
    envelope: Result<Json<CommandEnvelope>, JsonRejection>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let actor = identify(&state, &headers)?;
    let Json(envelope) = match envelope {
        Ok(envelope) => envelope,
        Err(rejection) => {
            let code = if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE {
                "request.too_large"
            } else {
                "request.malformed_envelope"
            };
            state
                .core
                .record_unreadable_command(&actor, code)
                .await
                .map_err(|e| ApiError::internal(&e))?;
            return Err(ApiError::new(
                rejection.status(),
                code,
                rejection.body_text(),
            ));
        }
    };
    let request = CommandRequest {
        command_id: envelope.command_id,
        command_type: envelope.command_type,
        body: envelope.body,
    };
    match state.core.submit(&actor, request).await? {
        SubmitOutcome::Accepted(receipt) => Ok((
            StatusCode::CREATED,
            Json(json!({ "outcome": "accepted", "receipt": receipt })),
        )),
        SubmitOutcome::Replayed(receipt) => Ok((
            StatusCode::OK,
            Json(json!({ "outcome": "replayed", "receipt": receipt })),
        )),
    }
}

async fn journal_head(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let actor = identify(&state, &headers)?;
    let head = state.core.journal_head(&actor).await?;
    Ok(Json(json!(head)))
}
