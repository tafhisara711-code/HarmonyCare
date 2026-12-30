// Classification: SHARED_ENGINEERING
//! Read-only routes of the registry, mounted on the Core API router.

use axum::extract::State;
use axum::http::HeaderMap;
use axum::routing::get;
use axum::{Json, Router};
use harmonycare_runtime::api::{ApiError, AppState, identify};
use serde_json::{Value, json};

use crate::{names, store};

pub(crate) fn router() -> Router<AppState> {
    Router::new().route(names::RESOURCES_PATH, get(list_resources))
}

/// `GET /v0/profiles/hospital/ops/resources`: the registry projection,
/// with the Journal sequence it reflects. Policy-checked and audited.
#[tracing::instrument(name = "query", skip_all, fields(query = names::LIST))]
async fn list_resources(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let actor = identify(&state, &headers)?;
    let policy = state.core.authorise_query(&actor, names::LIST).await?;
    let snapshot = store::snapshot(state.core.pool()).await?;
    state.core.audit_served(&actor, names::LIST, policy).await?;
    Ok(Json(json!(snapshot)))
}
