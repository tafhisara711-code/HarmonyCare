// Classification: SHARED_ENGINEERING
//! End-to-end tests of the first vertical slice:
//! API → identification (K4) → policy (K3) → engine (K5) → Journal (K1) →
//! PostgreSQL → projection (K2) → API.
//!
//! Each test runs against its own throwaway PostgreSQL database
//! (see `common`). Requests go through the real router in process.

#![allow(clippy::unwrap_used)]

mod common;

use std::collections::BTreeSet;

use axum::http::StatusCode;
use common::*;
use harmonycare_domain::DeploymentEnvironment;
use harmonycare_domain::identity::AssuranceLevel;
use harmonycare_domain::journal::{ChainError, DataOrigin, InstitutionId, JournalEvent};
use harmonycare_domain::policy::JOURNAL_HEAD_READ;
use harmonycare_hospital_ops_registry::model::{RegistryState, ResourceRegistered};
use harmonycare_hospital_ops_registry::{names, store};
use harmonycare_node::node_spec;
use harmonycare_runtime::api::ENVIRONMENT_HEADER;
use harmonycare_runtime::app::{App, StartupError};
use harmonycare_runtime::config::{Config, DatabaseConfig};
use harmonycare_runtime::error::StoreError;
use harmonycare_runtime::{journal, projection};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, Row};
use uuid::Uuid;

fn institution() -> InstitutionId {
    InstitutionId::parse(INSTITUTION).unwrap()
}

// --- Acceptance criteria 1 to 6: an accepted command, end to end ----------

#[tokio::test]
async fn an_accepted_command_is_journaled_projected_and_queryable() {
    let db = TestDb::create().await;
    let app = App::start(&db.config(), node_spec()).await.unwrap();
    let router = app.router();
    let command_id = Uuid::new_v4();

    let reply = post_command(&router, EDITOR, &register(command_id, "OR-01")).await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.body);
    assert_eq!(reply.body["outcome"], "accepted");
    assert_eq!(reply.body["receipt"]["command_id"], json!(command_id));
    assert_eq!(reply.body["receipt"]["first_sequence"], 1);
    assert_eq!(reply.body["receipt"]["last_sequence"], 1);
    let resource_id = reply.body["receipt"]["result"]["resource_id"].clone();
    assert!(reply.headers.contains_key(ENVIRONMENT_HEADER));

    // The projection serves the new state.
    let list = get(&router, names::RESOURCES_PATH, Some(VIEWER)).await;
    assert_eq!(list.status, StatusCode::OK, "{}", list.body);
    assert_eq!(list.body["as_of_sequence"], 1);
    let resources = list.body["resources"].as_array().unwrap();
    assert_eq!(resources.len(), 1);
    assert_eq!(resources[0]["resource_id"], resource_id);
    assert_eq!(resources[0]["kind"], "operating_room");
    assert_eq!(resources[0]["local_id"]["value"], "OR-01");
    assert_eq!(resources[0]["registered_by"], "synthetic-ops-coordinator");
    assert_eq!(resources[0]["journal_sequence"], 1);

    // The Journal head is served and matches an independent verification.
    let verified = journal::verify(app.pool(), &institution()).await.unwrap();
    assert_eq!(verified.sequence, 1);
    let head = get(&router, "/v0/journal/head", Some(VIEWER)).await;
    assert_eq!(head.status, StatusCode::OK);
    assert_eq!(head.body["sequence"], 1);
    assert_eq!(head.body["hash"], verified.hash.to_hex());
    assert_eq!(head.body["institution_id"], INSTITUTION);

    // The hashed record carries provenance and labels (TPS §7.2, §7.3 R9, R11).
    let mut conn = db.connect().await;
    let canonical: Vec<u8> = sqlx::query("SELECT canonical FROM journal_events WHERE sequence = 1")
        .fetch_one(&mut conn)
        .await
        .unwrap()
        .get("canonical");
    let event = JournalEvent::from_canonical_bytes(&canonical).unwrap();
    assert_eq!(event.event_type, names::REGISTERED);
    assert_eq!(event.command_id, command_id);
    assert_eq!(event.institution_id, INSTITUTION);
    assert_eq!(event.provenance.actor_id, "synthetic-ops-coordinator");
    assert_eq!(
        event.provenance.assurance,
        AssuranceLevel::DevelopmentUnverified
    );
    assert_eq!(event.provenance.action_class, "A1");
    assert_eq!(event.provenance.policy_id, "dev-role-policy");
    assert_eq!(event.labels.data_origin, DataOrigin::Synthetic);

    // Every read and write was audited (WP-04).
    let trail = audit_trail(&mut conn).await;
    let outcomes: Vec<(&str, &str)> = trail.iter().map(|t| (t.0.as_str(), t.1.as_str())).collect();
    assert_eq!(
        outcomes,
        vec![
            (names::REGISTER, "accepted"),
            (names::LIST, "served"),
            (JOURNAL_HEAD_READ, "served"),
        ]
    );
    assert_eq!(counts(&mut conn).await, StateCounts::with_events(1));
    app.close().await;
}

#[tokio::test]
async fn health_endpoint_needs_no_credential_and_labels_the_environment() {
    let db = TestDb::create().await;
    let app = App::start(&db.config(), node_spec()).await.unwrap();
    let reply = get(&app.router(), "/healthz", None).await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.body["environment"], "development");
    assert_eq!(reply.body["database"], "reachable");
    let label = reply.headers[ENVIRONMENT_HEADER].to_str().unwrap();
    assert!(label.contains("synthetic data only"), "{label}");
    app.close().await;
}

// --- Acceptance criterion 8: refused commands change nothing --------------

#[tokio::test]
async fn requests_without_an_identified_actor_change_nothing() {
    let db = TestDb::create().await;
    let app = App::start(&db.config(), node_spec()).await.unwrap();
    let router = app.router();
    let body = serde_json::to_vec(&register(Uuid::new_v4(), "OR-01")).unwrap();

    let cases: [(Option<&str>, &str); 4] = [
        (None, "auth.missing_credential"),
        (
            Some("Basic c3ludGhldGljOnVzZXI="),
            "auth.malformed_credential",
        ),
        (
            Some("Bearer synthetic-ops-coordinator"),
            "auth.malformed_credential",
        ),
        (
            Some("Bearer dev-actor:synthetic-nobody"),
            "auth.unknown_actor",
        ),
    ];
    for (authorization, code) in cases {
        let reply = send_bytes(
            &router,
            "POST",
            "/v0/commands",
            authorization,
            Some(body.clone()),
        )
        .await;
        assert_eq!(reply.status, StatusCode::UNAUTHORIZED, "{authorization:?}");
        assert_eq!(error_code(&reply), code, "{authorization:?}");
        assert_eq!(reply.headers["www-authenticate"], "Bearer");
    }
    assert_eq!(
        get(&router, names::RESOURCES_PATH, None).await.status,
        StatusCode::UNAUTHORIZED
    );

    let mut conn = db.connect().await;
    assert_eq!(counts(&mut conn).await, StateCounts::EMPTY);
    // Requests with no identified actor are logged by tracing, not audited.
    assert!(audit_trail(&mut conn).await.is_empty());
    app.close().await;
}

#[tokio::test]
async fn commands_denied_by_policy_change_nothing_and_are_audited() {
    let db = TestDb::create().await;
    let app = App::start(&db.config(), node_spec()).await.unwrap();
    let router = app.router();

    for credential in [VIEWER, UNASSIGNED] {
        let reply = post_command(&router, credential, &register(Uuid::new_v4(), "OR-01")).await;
        assert_eq!(reply.status, StatusCode::FORBIDDEN, "{credential}");
        assert_eq!(error_code(&reply), "policy.missing_role");
    }
    let read = get(&router, names::RESOURCES_PATH, Some(UNASSIGNED)).await;
    assert_eq!(read.status, StatusCode::FORBIDDEN);

    let mut conn = db.connect().await;
    assert_eq!(counts(&mut conn).await, StateCounts::EMPTY);
    let trail = audit_trail(&mut conn).await;
    assert_eq!(trail.len(), 3);
    for (_, outcome, reason, decision) in &trail {
        assert_eq!(outcome, "denied");
        assert_eq!(reason.as_deref(), Some("policy.missing_role"));
        assert_eq!(decision.as_deref(), Some("deny"));
    }
    app.close().await;
}

#[tokio::test]
async fn invalid_commands_change_nothing_and_are_audited() {
    let db = TestDb::create().await;
    let app = App::start(&db.config(), node_spec()).await.unwrap();
    let router = app.router();

    let mut unknown_type = register(Uuid::new_v4(), "OR-01");
    unknown_type["type"] = json!("ops.resource.delete");
    let mut extra_field = register(Uuid::new_v4(), "OR-01");
    extra_field["body"]["patient_id"] = json!("synthetic-1");
    let mut bad_kind = register(Uuid::new_v4(), "OR-01");
    bad_kind["body"]["kind"] = json!("ventilator");
    let mut empty_name = register(Uuid::new_v4(), "OR-01");
    empty_name["body"]["display_name"] = json!("");
    let mut bad_namespace = register(Uuid::new_v4(), "OR-01");
    bad_namespace["body"]["local_id"]["namespace"] = json!("Not Valid");
    let nil_id = register(Uuid::nil(), "OR-01");

    let cases: Vec<(Value, StatusCode, &str)> = vec![
        (
            unknown_type,
            StatusCode::UNPROCESSABLE_ENTITY,
            "command.unknown_type",
        ),
        (
            extra_field,
            StatusCode::UNPROCESSABLE_ENTITY,
            "command.malformed_body",
        ),
        (
            bad_kind,
            StatusCode::UNPROCESSABLE_ENTITY,
            "command.malformed_body",
        ),
        (
            empty_name,
            StatusCode::UNPROCESSABLE_ENTITY,
            "command.invalid_display_name",
        ),
        (
            bad_namespace,
            StatusCode::UNPROCESSABLE_ENTITY,
            "command.invalid_local_id_namespace",
        ),
        (
            nil_id,
            StatusCode::UNPROCESSABLE_ENTITY,
            "command.invalid_command_id",
        ),
    ];
    let case_count = cases.len();
    for (command, status, code) in cases {
        let reply = post_command(&router, EDITOR, &command).await;
        assert_eq!(reply.status, status, "{command}");
        assert_eq!(error_code(&reply), code, "{command}");
    }

    let authorization = Some(format!("Bearer {EDITOR}"));
    let malformed = send_bytes(
        &router,
        "POST",
        "/v0/commands",
        authorization.as_deref(),
        Some(b"{not json".to_vec()),
    )
    .await;
    assert_eq!(malformed.status, StatusCode::BAD_REQUEST);
    assert_eq!(error_code(&malformed), "request.malformed_envelope");

    let oversized = send_bytes(
        &router,
        "POST",
        "/v0/commands",
        authorization.as_deref(),
        Some(vec![b' '; 128 * 1024]),
    )
    .await;
    assert_eq!(oversized.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(error_code(&oversized), "request.too_large");

    let mut conn = db.connect().await;
    assert_eq!(counts(&mut conn).await, StateCounts::EMPTY);
    let trail = audit_trail(&mut conn).await;
    assert_eq!(trail.len(), case_count + 2);
    assert!(trail.iter().all(|(_, outcome, _, _)| outcome == "invalid"));
    // Raw client input never reaches the audit trail.
    assert!(
        trail
            .iter()
            .all(|(action, ..)| action != "ops.resource.delete")
    );
    app.close().await;
}

#[tokio::test]
async fn a_failed_precondition_changes_nothing_and_does_not_consume_the_command_id() {
    let db = TestDb::create().await;
    let app = App::start(&db.config(), node_spec()).await.unwrap();
    let router = app.router();

    assert_eq!(
        post_command(&router, EDITOR, &register(Uuid::new_v4(), "OR-01"))
            .await
            .status,
        StatusCode::CREATED
    );
    let second = Uuid::new_v4();
    let reply = post_command(&router, EDITOR, &register(second, "OR-01")).await;
    assert_eq!(reply.status, StatusCode::CONFLICT);
    assert_eq!(error_code(&reply), "precondition.local_id_in_use");

    let mut conn = db.connect().await;
    assert_eq!(counts(&mut conn).await, StateCounts::with_events(1));

    // The refused command left no receipt, so its id can still be used.
    let reply = post_command(&router, EDITOR, &register(second, "OR-02")).await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.body);
    assert_eq!(counts(&mut conn).await, StateCounts::with_events(2));
    app.close().await;
}

// --- Idempotency (TPS §9.4, §21.1) -----------------------------------------

#[tokio::test]
async fn a_retried_command_takes_effect_once() {
    let db = TestDb::create().await;
    let app = App::start(&db.config(), node_spec()).await.unwrap();
    let router = app.router();
    let command = register(Uuid::new_v4(), "OR-01");

    let first = post_command(&router, EDITOR, &command).await;
    assert_eq!(first.status, StatusCode::CREATED);
    for _ in 0..3 {
        let retry = post_command(&router, EDITOR, &command).await;
        assert_eq!(retry.status, StatusCode::OK, "{}", retry.body);
        assert_eq!(retry.body["outcome"], "replayed");
        assert_eq!(retry.body["receipt"], first.body["receipt"]);
    }

    let mut conn = db.connect().await;
    assert_eq!(counts(&mut conn).await, StateCounts::with_events(1));
    let outcomes: Vec<String> = audit_trail(&mut conn)
        .await
        .into_iter()
        .map(|t| t.1)
        .collect();
    assert_eq!(outcomes, ["accepted", "replayed", "replayed", "replayed"]);
    app.close().await;
}

#[tokio::test]
async fn a_reused_command_id_with_different_content_is_refused() {
    let db = TestDb::create().await;
    let app = App::start(&db.config(), node_spec()).await.unwrap();
    let router = app.router();
    let command_id = Uuid::new_v4();

    assert_eq!(
        post_command(&router, EDITOR, &register(command_id, "OR-01"))
            .await
            .status,
        StatusCode::CREATED
    );
    let reply = post_command(&router, EDITOR, &register(command_id, "OR-02")).await;
    assert_eq!(reply.status, StatusCode::CONFLICT);
    assert_eq!(error_code(&reply), "command.idempotency_key_reused");

    let mut conn = db.connect().await;
    assert_eq!(counts(&mut conn).await, StateCounts::with_events(1));
    app.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_retries_take_effect_once() {
    let db = TestDb::create().await;
    let app = App::start(&db.config(), node_spec()).await.unwrap();
    let router = app.router();
    let command = register(Uuid::new_v4(), "OR-01");

    let tasks: Vec<_> = (0..16)
        .map(|_| {
            let router = router.clone();
            let command = command.clone();
            tokio::spawn(async move { post_command(&router, EDITOR, &command).await })
        })
        .collect();
    let mut created = 0;
    let mut receipts = BTreeSet::new();
    for task in tasks {
        let reply = task.await.unwrap();
        match reply.status {
            StatusCode::CREATED => created += 1,
            StatusCode::OK => assert_eq!(reply.body["outcome"], "replayed"),
            other => panic!("unexpected status {other}: {}", reply.body),
        }
        receipts.insert(reply.body["receipt"].to_string());
    }
    assert_eq!(created, 1);
    assert_eq!(receipts.len(), 1, "every reply must carry the same receipt");

    let mut conn = db.connect().await;
    assert_eq!(counts(&mut conn).await, StateCounts::with_events(1));
    app.close().await;
}

// --- Transactional integrity -----------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_commands_form_a_gapless_verified_chain() {
    let db = TestDb::create().await;
    let app = App::start(&db.config(), node_spec()).await.unwrap();
    let router = app.router();
    let n = 24;

    let tasks: Vec<_> = (0..n)
        .map(|i| {
            let router = router.clone();
            tokio::spawn(async move {
                post_command(
                    &router,
                    EDITOR,
                    &register(Uuid::new_v4(), &format!("OR-{i:02}")),
                )
                .await
            })
        })
        .collect();
    let mut sequences = BTreeSet::new();
    for task in tasks {
        let reply = task.await.unwrap();
        assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.body);
        sequences.insert(reply.body["receipt"]["first_sequence"].as_u64().unwrap());
    }
    assert_eq!(sequences, (1..=n as u64).collect::<BTreeSet<_>>());

    let head = journal::verify(app.pool(), &institution()).await.unwrap();
    assert_eq!(head.sequence, n as u64);

    // The served projection equals the executable specification: an
    // in-memory fold of the Journal (TPS §21.1).
    let mut conn = db.connect().await;
    let events = journal::events_after(&mut conn, 0, 1000).await.unwrap();
    let mut fold = RegistryState::default();
    for stored in &events {
        let payload: ResourceRegistered =
            serde_json::from_value(stored.event.payload.clone()).unwrap();
        fold.apply_registered(&payload).unwrap();
    }
    let snapshot = store::snapshot(app.pool()).await.unwrap();
    assert_eq!(snapshot.as_of_sequence, n as u64);
    let served: BTreeSet<_> = snapshot
        .resources
        .iter()
        .map(|r| (r.resource_id, r.local_id.clone(), r.display_name.clone()))
        .collect();
    let folded: BTreeSet<_> = fold
        .resources()
        .map(|(r, _)| (r.resource_id.0, r.local_id.clone(), r.display_name.clone()))
        .collect();
    assert_eq!(served, folded);
    app.close().await;
}

#[tokio::test]
async fn a_failed_transaction_leaves_no_partial_state() {
    let db = TestDb::create().await;
    let app = App::start(&db.config(), node_spec()).await.unwrap();
    let router = app.router();
    let mut conn = db.connect().await;

    // Fault injection, in this throwaway database only: the receipt insert
    // fails after the Journal append and the projection update have run in
    // the same transaction.
    sqlx::raw_sql(
        "CREATE FUNCTION test_inject_failure() RETURNS trigger LANGUAGE plpgsql AS \
         $$ BEGIN RAISE EXCEPTION 'injected failure for testing'; END $$; \
         CREATE TRIGGER test_inject_failure BEFORE INSERT ON command_receipts \
         FOR EACH ROW EXECUTE FUNCTION test_inject_failure();",
    )
    .execute(&mut conn)
    .await
    .unwrap();

    let command = register(Uuid::new_v4(), "OR-01");
    let reply = post_command(&router, EDITOR, &command).await;
    assert_eq!(
        reply.status,
        StatusCode::INTERNAL_SERVER_ERROR,
        "{}",
        reply.body
    );
    assert_eq!(error_code(&reply), "internal.store_error");
    assert_eq!(counts(&mut conn).await, StateCounts::EMPTY);
    assert!(audit_trail(&mut conn).await.is_empty());

    sqlx::raw_sql("DROP TRIGGER test_inject_failure ON command_receipts")
        .execute(&mut conn)
        .await
        .unwrap();

    // The same command now succeeds at sequence 1: nothing of the failed
    // attempt survived, not even its idempotency receipt.
    let reply = post_command(&router, EDITOR, &command).await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.body);
    assert_eq!(reply.body["receipt"]["first_sequence"], 1);
    assert_eq!(counts(&mut conn).await, StateCounts::with_events(1));
    journal::verify(app.pool(), &institution()).await.unwrap();
    app.close().await;
}

// --- Acceptance criterion 7: restart does not lose committed events -------

#[tokio::test]
async fn committed_events_survive_a_restart() {
    let db = TestDb::create().await;
    let config = db.config();

    let first = App::start(&config, node_spec()).await.unwrap();
    let mut accepted = Vec::new();
    for value in ["OR-01", "OR-02", "OR-03"] {
        let reply = post_command(&first.router(), EDITOR, &register(Uuid::new_v4(), value)).await;
        assert_eq!(reply.status, StatusCode::CREATED);
        accepted.push(reply.body["receipt"]["result"]["resource_id"].clone());
    }
    let before = journal::verify(first.pool(), &institution()).await.unwrap();
    first.close().await;
    drop(first);

    // A new process start on the same database: migrations are already
    // applied, the chain is re-verified, and the state is served again.
    let second = App::start(&config, node_spec()).await.unwrap();
    assert_eq!(second.verified_head(), &before);
    let router = second.router();
    let list = get(&router, names::RESOURCES_PATH, Some(VIEWER)).await;
    let served: Vec<Value> = list.body["resources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["resource_id"].clone())
        .collect();
    assert_eq!(served, accepted);

    // The chain continues from the persisted head.
    let reply = post_command(&router, EDITOR, &register(Uuid::new_v4(), "OR-04")).await;
    assert_eq!(reply.body["receipt"]["first_sequence"], 4);
    let mut conn = db.connect().await;
    let prev: Vec<u8> = sqlx::query("SELECT prev_hash FROM journal_events WHERE sequence = 4")
        .fetch_one(&mut conn)
        .await
        .unwrap()
        .get("prev_hash");
    assert_eq!(prev.as_slice(), before.hash.as_bytes().as_slice());
    assert_eq!(
        journal::verify(second.pool(), &institution())
            .await
            .unwrap()
            .sequence,
        4
    );
    second.close().await;
}

#[tokio::test]
async fn the_projection_is_rebuilt_identically_from_the_journal() {
    let db = TestDb::create().await;
    let config = db.config();
    let app = App::start(&config, node_spec()).await.unwrap();
    for i in 0..5 {
        let reply = post_command(
            &app.router(),
            EDITOR,
            &register(Uuid::new_v4(), &format!("OR-{i}")),
        )
        .await;
        assert_eq!(reply.status, StatusCode::CREATED);
    }
    let original = store::snapshot(app.pool()).await.unwrap();
    assert_eq!(
        projection::rebuild(app.pool(), &store::ResourcesProjection)
            .await
            .unwrap(),
        5
    );
    assert_eq!(store::snapshot(app.pool()).await.unwrap(), original);
    app.close().await;

    // A projection that lost its rows is caught up from the Journal at startup.
    let mut conn = db.connect().await;
    sqlx::raw_sql(
        "DELETE FROM hospital_ops_resources; \
         UPDATE projection_checkpoints SET last_sequence = 0 WHERE projection = 'profile.hospital.ops.resources';",
    )
    .execute(&mut conn)
    .await
    .unwrap();
    let restarted = App::start(&config, node_spec()).await.unwrap();
    assert_eq!(store::snapshot(restarted.pool()).await.unwrap(), original);
    restarted.close().await;
}

// --- Journal integrity and sovereignty -------------------------------------

#[tokio::test]
async fn append_only_tables_refuse_updates_and_deletes() {
    let db = TestDb::create().await;
    let app = App::start(&db.config(), node_spec()).await.unwrap();
    let reply = post_command(&app.router(), EDITOR, &register(Uuid::new_v4(), "OR-01")).await;
    assert_eq!(reply.status, StatusCode::CREATED);
    let mut conn = db.connect().await;

    for statement in [
        "UPDATE journal_events SET subject = 'x'",
        "DELETE FROM journal_events",
        "TRUNCATE journal_events CASCADE",
        "UPDATE command_receipts SET actor_id = 'x'",
        "DELETE FROM command_receipts",
        "UPDATE audit_records SET outcome = 'served'",
        "DELETE FROM audit_records",
    ] {
        let err = sqlx::raw_sql(AssertSqlSafe(statement))
            .execute(&mut conn)
            .await
            .expect_err(statement);
        assert!(
            err.to_string().contains("append-only"),
            "{statement}: {err}"
        );
    }
    assert_eq!(counts(&mut conn).await, StateCounts::with_events(1));
    app.close().await;
}

#[tokio::test]
async fn tampering_is_detected_and_blocks_startup() {
    let db = TestDb::create().await;
    let config = db.config();
    let app = App::start(&config, node_spec()).await.unwrap();
    for value in ["OR-01", "OR-02", "OR-03"] {
        post_command(&app.router(), EDITOR, &register(Uuid::new_v4(), value)).await;
    }
    app.close().await;

    // An attacker with table-owner rights disables the trigger and edits rows.
    let mut conn = db.connect().await;
    sqlx::raw_sql(
        "ALTER TABLE journal_events DISABLE TRIGGER journal_events_append_only; \
         UPDATE journal_events SET payload = jsonb_set(payload, '{display_name}', '\"Edited\"') \
           WHERE sequence = 3; \
         ALTER TABLE journal_events ENABLE TRIGGER journal_events_append_only;",
    )
    .execute(&mut conn)
    .await
    .unwrap();
    match App::start(&config, node_spec()).await {
        Err(StartupError::Store(StoreError::Inconsistent(detail))) => {
            assert!(
                detail.contains("event 3") && detail.contains("payload"),
                "{detail}"
            );
        }
        other => panic!("startup must refuse an edited query column, got {other:?}"),
    }

    sqlx::raw_sql(
        "ALTER TABLE journal_events DISABLE TRIGGER journal_events_append_only; \
         UPDATE journal_events \
           SET canonical = convert_to(replace(convert_from(canonical, 'UTF8'), 'OR-02', 'OR-99'), 'UTF8') \
           WHERE sequence = 2; \
         ALTER TABLE journal_events ENABLE TRIGGER journal_events_append_only;",
    )
    .execute(&mut conn)
    .await
    .unwrap();
    match App::start(&config, node_spec()).await {
        Err(StartupError::Store(StoreError::Chain(ChainError::HashMismatch { sequence: 2 }))) => {}
        other => panic!("startup must refuse a broken hash chain, got {other:?}"),
    }
}

#[tokio::test]
async fn a_journal_owned_by_another_institution_is_refused() {
    let db = TestDb::create().await;
    let app = App::start(&db.config(), node_spec()).await.unwrap();
    post_command(&app.router(), EDITOR, &register(Uuid::new_v4(), "OR-01")).await;
    app.close().await;

    let other = db.config_for("other-synthetic-hospital.example.org");
    match App::start(&other, node_spec()).await {
        Err(StartupError::Store(StoreError::InstitutionMismatch {
            configured,
            recorded,
        })) => {
            assert_eq!(configured, "other-synthetic-hospital.example.org");
            assert_eq!(recorded, INSTITUTION);
        }
        other => panic!("S1: another institution must not write this Journal, got {other:?}"),
    }
    let mut conn = db.connect().await;
    assert_eq!(counts(&mut conn).await, StateCounts::with_events(1));
}

// --- Fail closed outside development ---------------------------------------

#[tokio::test]
async fn the_production_environment_cannot_start() {
    // No database is needed: the adapters refuse before any connection.
    let options = "postgres://synthetic@127.0.0.1:1/none".parse().unwrap();
    let config = Config {
        environment: DeploymentEnvironment::Production,
        database: DatabaseConfig::from_options(options),
        institution: institution(),
        bind: "127.0.0.1:0".parse().unwrap(),
    };
    assert!(matches!(
        App::start(&config, node_spec()).await,
        Err(StartupError::Adapter(_))
    ));
}
