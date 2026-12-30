// Classification: SHARED_ENGINEERING
//! End-to-end tests of the Milestone 1 review corrections (PDR-0004):
//! F-1 (profile separation and namespacing), F-2 (A1 compensation and
//! reversibility window), F-4 (semantic schema versions, legacy upcast), and
//! the upgrade of a Journal written by slice 1.

#![allow(clippy::unwrap_used)]

mod common;

use std::time::Duration;

use axum::http::StatusCode;
use chrono::{SubsecRound, Utc};
use common::*;
use harmonycare_domain::journal::{
    ChainHash, EVENT_FORMAT, GENESIS_HASH, InstitutionId, JournalEvent, LEGACY_FORMAT_V0,
    SchemaVersion, chain_hash, format_time,
};
use harmonycare_domain::naming::namespace_of;
use harmonycare_hospital_ops_registry::{HospitalOpsRegistry, names, store};
use harmonycare_node::{node_spec, node_spec_with};
use harmonycare_runtime::app::App;
use harmonycare_runtime::{db, journal, projection};
use serde_json::{Value, json};
use sqlx::Row;
use sqlx::postgres::PgPoolOptions;
use uuid::Uuid;

fn institution() -> InstitutionId {
    InstitutionId::parse(INSTITUTION).unwrap()
}

fn retract(command_id: Uuid, resource_id: &Value, reason: &str) -> Value {
    json!({
        "command_id": command_id,
        "type": names::RETRACT,
        "body": { "resource_id": resource_id, "reason": reason }
    })
}

async fn resources(router: &axum::Router) -> Vec<Value> {
    let reply = get(router, names::RESOURCES_PATH, Some(VIEWER)).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
    reply.body["resources"].as_array().unwrap().clone()
}

// --- F-2: A1 registration is reversible by a declared compensation ---------

#[tokio::test]
async fn a_registration_is_compensated_by_retraction_within_its_window() {
    let db = TestDb::create().await;
    let app = App::start(&db.config(), node_spec()).await.unwrap();
    let router = app.router();

    let registered = post_command(&router, EDITOR, &register(Uuid::new_v4(), "OR-01")).await;
    assert_eq!(
        registered.status,
        StatusCode::CREATED,
        "{}",
        registered.body
    );
    let resource_id = registered.body["receipt"]["result"]["resource_id"].clone();
    assert_eq!(registered.body["receipt"]["result"]["status"], "active");

    let retracted = post_command(
        &router,
        EDITOR,
        &retract(Uuid::new_v4(), &resource_id, "entered_in_error"),
    )
    .await;
    assert_eq!(retracted.status, StatusCode::CREATED, "{}", retracted.body);
    assert_eq!(retracted.body["receipt"]["first_sequence"], 2);
    assert_eq!(retracted.body["receipt"]["result"]["status"], "retracted");

    let list = resources(&router).await;
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["resource_id"], resource_id);
    assert_eq!(list[0]["status"], "retracted");
    assert_eq!(list[0]["retraction"]["reason"], "entered_in_error");
    assert_eq!(list[0]["retraction"]["journal_sequence"], 2);
    assert_eq!(
        list[0]["retraction"]["retracted_by"],
        "synthetic-ops-coordinator"
    );

    // The compensation freed the local identifier: registering it again works.
    let again = post_command(&router, EDITOR, &register(Uuid::new_v4(), "OR-01")).await;
    assert_eq!(again.status, StatusCode::CREATED, "{}", again.body);
    assert_ne!(again.body["receipt"]["result"]["resource_id"], resource_id);
    let list = resources(&router).await;
    let active: Vec<_> = list.iter().filter(|r| r["status"] == "active").collect();
    assert_eq!(active.len(), 1);

    assert_eq!(
        journal::verify(app.pool(), &institution())
            .await
            .unwrap()
            .sequence,
        3
    );
    let mut conn = db.connect().await;
    let trail: Vec<(String, String)> = audit_trail(&mut conn)
        .await
        .into_iter()
        .filter(|t| t.0 != names::LIST)
        .map(|t| (t.0, t.1))
        .collect();
    assert_eq!(
        trail,
        vec![
            (names::REGISTER.to_owned(), "accepted".to_owned()),
            (names::RETRACT.to_owned(), "accepted".to_owned()),
            (names::REGISTER.to_owned(), "accepted".to_owned()),
        ]
    );
    app.close().await;
}

#[tokio::test]
async fn retraction_preconditions_and_policy_change_nothing_when_refused() {
    let db = TestDb::create().await;
    let app = App::start(&db.config(), node_spec()).await.unwrap();
    let router = app.router();

    let unknown = post_command(
        &router,
        EDITOR,
        &retract(
            Uuid::new_v4(),
            &json!(Uuid::new_v4()),
            "duplicate_registration",
        ),
    )
    .await;
    assert_eq!(unknown.status, StatusCode::CONFLICT);
    assert_eq!(error_code(&unknown), "precondition.resource_not_found");

    let registered = post_command(&router, EDITOR, &register(Uuid::new_v4(), "OR-01")).await;
    let resource_id = registered.body["receipt"]["result"]["resource_id"].clone();

    let by_viewer = post_command(
        &router,
        VIEWER,
        &retract(Uuid::new_v4(), &resource_id, "entered_in_error"),
    )
    .await;
    assert_eq!(by_viewer.status, StatusCode::FORBIDDEN);
    assert_eq!(error_code(&by_viewer), "policy.missing_role");

    let bad_reason = post_command(
        &router,
        EDITOR,
        &retract(Uuid::new_v4(), &resource_id, "because"),
    )
    .await;
    assert_eq!(bad_reason.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(error_code(&bad_reason), "command.malformed_body");

    let first = post_command(
        &router,
        EDITOR,
        &retract(Uuid::new_v4(), &resource_id, "entered_in_error"),
    )
    .await;
    assert_eq!(first.status, StatusCode::CREATED);
    let second = post_command(
        &router,
        EDITOR,
        &retract(Uuid::new_v4(), &resource_id, "entered_in_error"),
    )
    .await;
    assert_eq!(second.status, StatusCode::CONFLICT);
    assert_eq!(error_code(&second), "precondition.resource_not_active");

    let mut conn = db.connect().await;
    let events: i64 = sqlx::query("SELECT count(*) AS n FROM journal_events")
        .fetch_one(&mut conn)
        .await
        .unwrap()
        .get("n");
    assert_eq!(
        events, 2,
        "only the registration and one retraction were appended"
    );
    app.close().await;
}

#[tokio::test]
async fn retraction_after_the_reversibility_window_is_refused() {
    let db = TestDb::create().await;
    let spec = node_spec_with(HospitalOpsRegistry::with_reversal_window(
        Duration::from_millis(700),
    ));
    let app = App::start(&db.config(), spec).await.unwrap();
    let router = app.router();

    let registered = post_command(&router, EDITOR, &register(Uuid::new_v4(), "OR-01")).await;
    let resource_id = registered.body["receipt"]["result"]["resource_id"].clone();
    tokio::time::sleep(Duration::from_millis(900)).await;

    let late = post_command(
        &router,
        EDITOR,
        &retract(Uuid::new_v4(), &resource_id, "entered_in_error"),
    )
    .await;
    assert_eq!(late.status, StatusCode::CONFLICT, "{}", late.body);
    assert_eq!(error_code(&late), "precondition.reversal_window_closed");
    assert_eq!(resources(&router).await[0]["status"], "active");
    app.close().await;
}

#[tokio::test]
async fn every_a1_command_declares_a_resolvable_compensation() {
    let db = TestDb::create().await;
    let app = App::start(&db.config(), node_spec()).await.unwrap();
    let catalogue = app.core().catalogue();
    assert_eq!(
        catalogue.iter().map(|s| s.name).collect::<Vec<_>>(),
        vec![names::REGISTER, names::RETRACT]
    );
    for spec in &catalogue {
        assert!(namespace_of(spec.name).is_ok());
        let reversal = spec.reversal.unwrap();
        assert!(catalogue.iter().any(|c| c.name == reversal.compensated_by));
        assert_eq!(
            reversal.window,
            HospitalOpsRegistry::DEFAULT_REVERSAL_WINDOW
        );
    }
    app.close().await;
}

#[tokio::test]
async fn projection_rebuild_reproduces_retractions() {
    let db = TestDb::create().await;
    let app = App::start(&db.config(), node_spec()).await.unwrap();
    let router = app.router();
    let mut ids = Vec::new();
    for v in ["OR-01", "OR-02", "OR-03"] {
        let reply = post_command(&router, EDITOR, &register(Uuid::new_v4(), v)).await;
        ids.push(reply.body["receipt"]["result"]["resource_id"].clone());
    }
    let reply = post_command(
        &router,
        EDITOR,
        &retract(Uuid::new_v4(), &ids[1], "duplicate_registration"),
    )
    .await;
    assert_eq!(reply.status, StatusCode::CREATED);
    let original = store::snapshot(app.pool()).await.unwrap();
    assert_eq!(
        projection::rebuild(app.pool(), &store::ResourcesProjection)
            .await
            .unwrap(),
        4
    );
    assert_eq!(store::snapshot(app.pool()).await.unwrap(), original);
    app.close().await;
}

// --- F-1 and F-4: namespaced, semantically versioned events ---------------

#[tokio::test]
async fn events_are_namespaced_and_semantically_versioned() {
    let db = TestDb::create().await;
    let app = App::start(&db.config(), node_spec()).await.unwrap();
    let reply = post_command(&app.router(), EDITOR, &register(Uuid::new_v4(), "OR-01")).await;
    assert_eq!(reply.status, StatusCode::CREATED);

    let mut conn = db.connect().await;
    let row = sqlx::query(
        "SELECT canonical, schema_version, event_type FROM journal_events WHERE sequence = 1",
    )
    .fetch_one(&mut conn)
    .await
    .unwrap();
    let canonical: Vec<u8> = row.get("canonical");
    let event = JournalEvent::from_canonical_bytes(&canonical).unwrap();
    assert_eq!(event.format, EVENT_FORMAT);
    assert!(!event.is_upcast());
    assert_eq!(event.event_type, names::REGISTERED);
    assert_eq!(event.schema_version, SchemaVersion::new(1, 0));
    assert_eq!(event.provenance.command_type, names::REGISTER);
    assert!(event.subject.starts_with("profile.hospital.ops.resource/"));
    assert_eq!(row.get::<String, _>("schema_version"), "1.0");
    assert!(
        String::from_utf8(canonical)
            .unwrap()
            .contains(r#""schema_version":"1.0""#)
    );
    app.close().await;
}

// --- Upgrade: a Journal written by slice 1 ---------------------------------

/// A slice-1 registration event, in the legacy envelope, as slice 1 wrote it.
fn legacy_registration(sequence: u64, value: &str, at: &str) -> (Value, Uuid) {
    let resource_id = Uuid::new_v4();
    let event = json!({
        "format": LEGACY_FORMAT_V0,
        "institution_id": INSTITUTION,
        "sequence": sequence,
        "event_id": Uuid::new_v4(),
        "event_type": "ops.resource.registered",
        "schema_version": 1,
        "subject": format!("ops.resource/{resource_id}"),
        "payload": {
            "display_name": format!("Synthetic Operating Room {value}"),
            "kind": "operating_room",
            "local_id": {"namespace": "synthetic.example.org", "value": value},
            "resource_id": resource_id
        },
        "valid_time": at,
        "record_time": at,
        "command_id": Uuid::new_v4(),
        "provenance": {
            "actor_id": "synthetic-ops-coordinator",
            "actor_kind": "person",
            "assurance": "development_unverified",
            "command_type": "ops.resource.register",
            "action_class": "A1",
            "policy_id": "dev-role-policy",
            "policy_version": "0.1.0",
            "source": "harmonycare-runtime/0.0.1"
        },
        "labels": {"sensitivity": "non_personal", "purposes": ["operations"], "data_origin": "synthetic"}
    });
    (event, resource_id)
}

#[tokio::test]
async fn a_slice_1_journal_is_upgraded_verified_projected_and_extended() {
    let db = TestDb::create().await;

    // 1. The schema exactly as slice 1 left it: Core migrations 0001-0003.
    let pool = PgPoolOptions::new()
        .max_connections(2)
        .connect_with(db.options.clone())
        .await
        .unwrap();
    db::migrator(&node_spec().profiles)
        .unwrap()
        .run_to(3, &pool)
        .await
        .unwrap();

    // 2. Two legacy events, chained and stored as slice 1 stored them.
    let now = Utc::now().trunc_subsecs(6);
    let at = format_time(now);
    let mut prev: ChainHash = GENESIS_HASH;
    let mut legacy_ids = Vec::new();
    for (seq, value) in [(1u64, "OR-01"), (2u64, "OR-02")] {
        let (event, resource_id) = legacy_registration(seq, value, &at);
        legacy_ids.push(resource_id);
        let bytes = serde_json::to_vec(&event).unwrap();
        let hash = chain_hash(&prev, &bytes);
        sqlx::query(
            "INSERT INTO journal_events (sequence, event_id, event_type, schema_version, subject, \
             command_id, valid_time, record_time, payload, canonical, prev_hash, hash) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)",
        )
        .bind(seq as i64)
        .bind(Uuid::parse_str(event["event_id"].as_str().unwrap()).unwrap())
        .bind("ops.resource.registered")
        .bind(1i32)
        .bind(event["subject"].as_str().unwrap())
        .bind(Uuid::parse_str(event["command_id"].as_str().unwrap()).unwrap())
        .bind(now)
        .bind(now)
        .bind(&event["payload"])
        .bind(bytes.as_slice())
        .bind(prev.as_bytes().as_slice())
        .bind(hash.as_bytes().as_slice())
        .execute(&pool)
        .await
        .unwrap();
        prev = hash;
    }
    sqlx::query(
        "INSERT INTO journal_head (institution_id, last_sequence, last_hash) VALUES ($1, 2, $2)",
    )
    .bind(INSTITUTION)
    .bind(prev.as_bytes().as_slice())
    .execute(&pool)
    .await
    .unwrap();
    pool.close().await;

    // 3. The current node starts on it: migrations 0004 and 1001 apply, the
    //    legacy chain verifies, and the projection is caught up.
    let app = App::start(&db.config(), node_spec()).await.unwrap();
    assert_eq!(app.verified_head().sequence, 2);
    assert_eq!(app.verified_head().hash, prev);
    let router = app.router();
    let list = resources(&router).await;
    assert_eq!(list.len(), 2);
    for (resource, id) in list.iter().zip(&legacy_ids) {
        assert_eq!(resource["resource_id"], json!(id));
        assert_eq!(resource["status"], "active");
        assert_eq!(resource["registered_at"], at);
    }
    let mut conn = db.connect().await;
    let versions: Vec<String> =
        sqlx::query("SELECT schema_version FROM journal_events ORDER BY sequence")
            .fetch_all(&mut conn)
            .await
            .unwrap()
            .iter()
            .map(|r| r.get("schema_version"))
            .collect();
    assert_eq!(versions, ["1.0", "1.0"]);

    // 4. The chain continues in the current envelope.
    let reply = post_command(&router, EDITOR, &register(Uuid::new_v4(), "OR-03")).await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.body);
    assert_eq!(reply.body["receipt"]["first_sequence"], 3);
    let prev3: Vec<u8> = sqlx::query("SELECT prev_hash FROM journal_events WHERE sequence = 3")
        .fetch_one(&mut conn)
        .await
        .unwrap()
        .get("prev_hash");
    assert_eq!(prev3.as_slice(), prev.as_bytes().as_slice());

    // 5. A legacy registration is reversible like a new one.
    let reply = post_command(
        &router,
        EDITOR,
        &retract(Uuid::new_v4(), &json!(legacy_ids[0]), "entered_in_error"),
    )
    .await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.body);
    assert_eq!(
        journal::verify(app.pool(), &institution())
            .await
            .unwrap()
            .sequence,
        4
    );
    app.close().await;

    // 6. A restart re-verifies the mixed legacy and current chain.
    let restarted = App::start(&db.config(), node_spec()).await.unwrap();
    assert_eq!(restarted.verified_head().sequence, 4);
    restarted.close().await;
}
