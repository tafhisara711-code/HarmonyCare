// Classification: SHARED_ENGINEERING
//! K1 Institutional Journal: event records, canonical encoding and the hash
//! chain (TPS §5.2, §21.1).
//!
//! Each institution's Journal is append-only. Its events have the elements
//! that §21.1 lists (with the meta-layer of §7.2), and every stored event is
//! linked to its predecessor by `h_n = H(h_{n-1} || enc(e_n))`, where `H` is
//! SHA-256 (§20) and `h_0` is 32 zero bytes.
//!
//! PROVISIONAL: `enc` below (field order, JSON with recursively sorted object
//! keys, the `format` marker) is this slice's own choice. TPS §21.1 does not
//! fix it and no admitted contract does. Events are not yet signed (the `sig`
//! element of §21.1), payloads are not encrypted per subject (§10.6), and
//! checkpoints are not registered with K9. See PDR-0003, PDR-0004 and OD-013.
//!
//! Schema versions are semantic, `major.minor` (§7.3 R4). Events written by
//! slice 1 in format [`LEGACY_FORMAT_V0`], whose schema version was a bare
//! integer, are upcast on read; their stored bytes, and so the chain, never
//! change.

use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, SecondsFormat, SubsecRound, Utc};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::engine::{ActionClass, CommandId};
use crate::identity::{Actor, ActorKind, AssuranceLevel};
use crate::policy::{PolicyRef, Purpose};

/// The current envelope format. Its own version is semantic too, so that a
/// later, approved encoding can be told apart and upcast (TPS §7.3 R4).
pub const EVENT_FORMAT: &str = "harmonycare.journal.event/1.0-provisional";

/// The envelope written by slice 1 (integer schema versions). Read-only.
pub const LEGACY_FORMAT_V0: &str = "harmonycare.journal.event/0-provisional";

/// A semantic schema version, `major.minor` (TPS §7.3 R4). Encoded as the
/// string `"major.minor"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SchemaVersion {
    pub major: u32,
    pub minor: u32,
}

impl SchemaVersion {
    pub const fn new(major: u32, minor: u32) -> Self {
        Self { major, minor }
    }

    /// Whether a reader at `self` must accept data written at `written`:
    /// same major version, and at most two minor versions older (§7.3 R4:
    /// upcasters cover the previous two minor versions). Newer data is not
    /// readable by an older reader.
    pub fn reads(self, written: Self) -> bool {
        self.major == written.major
            && written.minor <= self.minor
            && self.minor - written.minor <= 2
    }
}

impl fmt::Display for SchemaVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

impl FromStr for SchemaVersion {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let (major, minor) = s
            .split_once('.')
            .ok_or_else(|| format!("schema version {s:?} is not major.minor"))?;
        let part = |p: &str| {
            if p.is_empty()
                || !p.bytes().all(|b| b.is_ascii_digit())
                || (p.len() > 1 && p.starts_with('0'))
            {
                return Err(format!("schema version {s:?} is not major.minor"));
            }
            p.parse::<u32>()
                .map_err(|_| format!("schema version {s:?} is out of range"))
        };
        Ok(Self::new(part(major)?, part(minor)?))
    }
}

impl Serialize for SchemaVersion {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for SchemaVersion {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

/// A SHA-256 chain value.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChainHash(pub [u8; 32]);

/// `h_0`: the chain value before the first event.
pub const GENESIS_HASH: ChainHash = ChainHash([0; 32]);

impl ChainHash {
    pub fn from_slice(bytes: &[u8]) -> Option<Self> {
        <[u8; 32]>::try_from(bytes).ok().map(Self)
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    pub fn to_hex(&self) -> String {
        use fmt::Write;
        self.0.iter().fold(String::with_capacity(64), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
    }
}

impl fmt::Debug for ChainHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ChainHash({})", self.to_hex())
    }
}

impl fmt::Display for ChainHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

/// `h_n = SHA-256(h_{n-1} || enc(e_n))`.
pub fn chain_hash(prev: &ChainHash, canonical: &[u8]) -> ChainHash {
    let digest = Sha256::new()
        .chain_update(prev.as_bytes())
        .chain_update(canonical)
        .finalize();
    ChainHash(digest.into())
}

/// The institution that owns, and is the only writer of, a Journal (S1).
/// 3 to 128 characters of `a-z`, `0-9`, `.` and `-`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct InstitutionId(String);

impl InstitutionId {
    pub fn parse(value: &str) -> Option<Self> {
        let valid_len = (3..=128).contains(&value.len());
        let valid_chars = value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-');
        (valid_len && valid_chars).then(|| Self(value.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for InstitutionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Sensitivity label (TPS §7.3 R11). This slice only handles non-personal data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sensitivity {
    NonPersonal,
}

/// Where the data came from. Every event in this slice is synthetic
/// (OD-011 recommends a machine-readable synthetic-data label).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataOrigin {
    Synthetic,
}

/// Policy labels carried by every event (TPS §7.3 R11).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PolicyLabels {
    pub sensitivity: Sensitivity,
    pub purposes: Vec<Purpose>,
    pub data_origin: DataOrigin,
}

impl PolicyLabels {
    /// Labels for synthetic, non-personal operational data.
    pub fn synthetic_operational() -> Self {
        Self {
            sensitivity: Sensitivity::NonPersonal,
            purposes: vec![Purpose::Operations],
            data_origin: DataOrigin::Synthetic,
        }
    }
}

/// Who caused an event, how, and under which policy decision (TPS §7.2 R9).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Provenance {
    pub actor_id: String,
    pub actor_kind: ActorKind,
    pub assurance: AssuranceLevel,
    pub command_type: String,
    pub action_class: String,
    pub policy_id: String,
    pub policy_version: String,
    /// The software that wrote the event, as `name/version`.
    pub source: String,
}

impl Provenance {
    pub fn for_command(
        actor: &Actor,
        command_name: &str,
        class: ActionClass,
        policy: PolicyRef,
        source: &str,
    ) -> Self {
        Self {
            actor_id: actor.id.as_str().to_owned(),
            actor_kind: actor.kind,
            assurance: actor.assurance,
            command_type: command_name.to_owned(),
            action_class: class.as_str().to_owned(),
            policy_id: policy.id.to_owned(),
            policy_version: policy.version.to_owned(),
            source: source.to_owned(),
        }
    }
}

/// An event decided by the engine but not yet sealed into the Journal.
#[derive(Debug, Clone, PartialEq)]
pub struct EventDraft {
    /// Namespaced event type (TPS §7.3 R3).
    pub event_type: &'static str,
    pub schema_version: SchemaVersion,
    pub subject: String,
    pub payload: Value,
    pub valid_time: DateTime<Utc>,
    pub labels: PolicyLabels,
}

/// The canonical form of a Journal event. Field order is the encoding order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JournalEvent {
    pub format: String,
    pub institution_id: String,
    pub sequence: u64,
    pub event_id: Uuid,
    pub event_type: String,
    pub schema_version: SchemaVersion,
    pub subject: String,
    pub payload: Value,
    pub valid_time: String,
    pub record_time: String,
    pub command_id: Uuid,
    pub provenance: Provenance,
    pub labels: PolicyLabels,
}

/// The slice-1 envelope ([`LEGACY_FORMAT_V0`]): identical except that the
/// schema version was a bare integer.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyEventV0 {
    format: String,
    institution_id: String,
    sequence: u64,
    event_id: Uuid,
    event_type: String,
    schema_version: u32,
    subject: String,
    payload: Value,
    valid_time: String,
    record_time: String,
    command_id: Uuid,
    provenance: Provenance,
    labels: PolicyLabels,
}

impl LegacyEventV0 {
    /// Upcast: integer schema version `n` becomes `n.0`. The `format` field
    /// keeps the stored value, so readers can tell an upcast event apart.
    fn upcast(self) -> JournalEvent {
        JournalEvent {
            format: self.format,
            institution_id: self.institution_id,
            sequence: self.sequence,
            event_id: self.event_id,
            event_type: self.event_type,
            schema_version: SchemaVersion::new(self.schema_version, 0),
            subject: self.subject,
            payload: self.payload,
            valid_time: self.valid_time,
            record_time: self.record_time,
            command_id: self.command_id,
            provenance: self.provenance,
            labels: self.labels,
        }
    }
}

#[derive(Deserialize)]
struct FormatProbe {
    format: String,
}

impl JournalEvent {
    /// `enc(e)`: the exact bytes that are hashed and stored.
    pub fn canonical_bytes(&self) -> Vec<u8> {
        // Serializing a struct whose payload is already canonical cannot fail.
        serde_json::to_vec(self).unwrap_or_default()
    }

    /// Decodes stored bytes in the current format, or upcasts a legacy one.
    /// An unknown format is an error, never a guess.
    pub fn from_canonical_bytes(bytes: &[u8]) -> Result<Self, serde_json::Error> {
        let probe: FormatProbe = serde_json::from_slice(bytes)?;
        match probe.format.as_str() {
            EVENT_FORMAT => serde_json::from_slice(bytes),
            LEGACY_FORMAT_V0 => {
                serde_json::from_slice::<LegacyEventV0>(bytes).map(LegacyEventV0::upcast)
            }
            other => Err(serde::de::Error::custom(format!(
                "unknown Journal event format {other:?}"
            ))),
        }
    }

    /// Whether this event was stored in a legacy format and upcast on read.
    pub fn is_upcast(&self) -> bool {
        self.format != EVENT_FORMAT
    }
}

/// A sealed event: positioned in the chain, encoded and hashed.
#[derive(Debug, Clone, PartialEq)]
pub struct SealedEvent {
    pub event: JournalEvent,
    pub canonical: Vec<u8>,
    pub prev_hash: ChainHash,
    pub hash: ChainHash,
    pub valid_time: DateTime<Utc>,
    pub record_time: DateTime<Utc>,
}

/// Everything needed to seal the events of one accepted command.
#[derive(Debug, Clone)]
pub struct SealContext<'a> {
    pub institution: &'a InstitutionId,
    pub head_sequence: u64,
    pub head_hash: ChainHash,
    pub record_time: DateTime<Utc>,
    pub command_id: CommandId,
    pub provenance: &'a Provenance,
}

/// Positions, encodes and hashes drafts after the current head. Times are
/// truncated to microseconds, the precision PostgreSQL stores.
pub fn seal(
    ctx: &SealContext<'_>,
    drafts: Vec<EventDraft>,
    mut next_event_id: impl FnMut() -> Uuid,
) -> Vec<SealedEvent> {
    let record_time = ctx.record_time.trunc_subsecs(6);
    let mut prev_hash = ctx.head_hash;
    let mut sequence = ctx.head_sequence;
    drafts
        .into_iter()
        .map(|draft| {
            sequence += 1;
            let valid_time = draft.valid_time.trunc_subsecs(6);
            let event = JournalEvent {
                format: EVENT_FORMAT.to_owned(),
                institution_id: ctx.institution.as_str().to_owned(),
                sequence,
                event_id: next_event_id(),
                event_type: draft.event_type.to_owned(),
                schema_version: draft.schema_version,
                subject: draft.subject,
                payload: canonical_json(&draft.payload),
                valid_time: format_time(valid_time),
                record_time: format_time(record_time),
                command_id: ctx.command_id.as_uuid(),
                provenance: ctx.provenance.clone(),
                labels: draft.labels,
            };
            let canonical = event.canonical_bytes();
            let hash = chain_hash(&prev_hash, &canonical);
            let sealed = SealedEvent {
                event,
                canonical,
                prev_hash,
                hash,
                valid_time,
                record_time,
            };
            prev_hash = hash;
            sealed
        })
        .collect()
}

pub fn format_time(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::Micros, true)
}

/// Returns a copy of `value` with every object's keys in sorted order,
/// whatever map implementation `serde_json` was built with.
pub fn canonical_json(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let mut sorted = Map::new();
            for key in keys {
                sorted.insert(key.clone(), canonical_json(&map[key]));
            }
            Value::Object(sorted)
        }
        Value::Array(items) => Value::Array(items.iter().map(canonical_json).collect()),
        other => other.clone(),
    }
}

/// Canonical JSON bytes of an arbitrary value.
pub fn canonical_json_bytes(value: &Value) -> Vec<u8> {
    serde_json::to_vec(&canonical_json(value)).unwrap_or_default()
}

/// One stored Journal row, as read back for verification.
#[derive(Debug, Clone, Copy)]
pub struct StoredLink<'a> {
    pub sequence: u64,
    pub event_id: Uuid,
    pub prev_hash: ChainHash,
    pub hash: ChainHash,
    pub canonical: &'a [u8],
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ChainError {
    #[error("sequence gap: expected {expected}, found {found}")]
    SequenceGap { expected: u64, found: u64 },
    #[error("event {sequence}: stored previous hash does not match the chain")]
    PrevHashMismatch { sequence: u64 },
    #[error("event {sequence}: stored hash does not match its content")]
    HashMismatch { sequence: u64 },
    #[error("event {sequence}: canonical bytes do not decode: {detail}")]
    Undecodable { sequence: u64, detail: String },
    #[error("event {sequence}: canonical record disagrees with stored column {field}")]
    RecordMismatch { sequence: u64, field: &'static str },
    #[error(
        "Journal head records sequence {head_sequence} but the chain ends at {chain_sequence}, \
         or the head hash differs"
    )]
    HeadMismatch {
        head_sequence: u64,
        chain_sequence: u64,
    },
}

/// Verifies a Journal from its first event, one stored row at a time.
#[derive(Debug)]
pub struct ChainVerifier<'a> {
    institution: &'a InstitutionId,
    last_sequence: u64,
    last_hash: ChainHash,
}

impl<'a> ChainVerifier<'a> {
    pub fn new(institution: &'a InstitutionId) -> Self {
        Self {
            institution,
            last_sequence: 0,
            last_hash: GENESIS_HASH,
        }
    }

    /// Checks the next row: position, link, content hash, and that the
    /// canonical record agrees with the stored columns.
    pub fn check(&mut self, link: StoredLink<'_>) -> Result<JournalEvent, ChainError> {
        let expected = self.last_sequence + 1;
        if link.sequence != expected {
            return Err(ChainError::SequenceGap {
                expected,
                found: link.sequence,
            });
        }
        if link.prev_hash != self.last_hash {
            return Err(ChainError::PrevHashMismatch {
                sequence: link.sequence,
            });
        }
        if chain_hash(&self.last_hash, link.canonical) != link.hash {
            return Err(ChainError::HashMismatch {
                sequence: link.sequence,
            });
        }
        let event = JournalEvent::from_canonical_bytes(link.canonical).map_err(|e| {
            ChainError::Undecodable {
                sequence: link.sequence,
                detail: e.to_string(),
            }
        })?;
        let mismatch = |field| ChainError::RecordMismatch {
            sequence: link.sequence,
            field,
        };
        if event.sequence != link.sequence {
            return Err(mismatch("sequence"));
        }
        if event.event_id != link.event_id {
            return Err(mismatch("event_id"));
        }
        if event.institution_id != self.institution.as_str() {
            return Err(mismatch("institution_id"));
        }
        self.last_sequence = link.sequence;
        self.last_hash = link.hash;
        Ok(event)
    }

    /// Confirms that the recorded head matches the end of the chain.
    pub fn finish(
        self,
        head_sequence: u64,
        head_hash: ChainHash,
    ) -> Result<(u64, ChainHash), ChainError> {
        if head_sequence != self.last_sequence || head_hash != self.last_hash {
            return Err(ChainError::HeadMismatch {
                head_sequence,
                chain_sequence: self.last_sequence,
            });
        }
        Ok((self.last_sequence, self.last_hash))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policy::PolicyRef;
    use chrono::TimeZone;
    use proptest::prelude::*;
    use serde_json::json;

    fn institution() -> InstitutionId {
        InstitutionId::parse("synthetic-hospital.example.org").expect("id")
    }

    fn provenance() -> Provenance {
        let actor = Actor::development(
            "synthetic-ops-coordinator",
            ActorKind::Person,
            &["profile.test.registry.editor"],
        )
        .expect("actor");
        Provenance::for_command(
            &actor,
            "profile.test.thing.create",
            ActionClass::A1,
            PolicyRef {
                id: "p",
                version: "1",
            },
            "test/0",
        )
    }

    fn draft(n: u64) -> EventDraft {
        EventDraft {
            event_type: "profile.test.thing.created",
            schema_version: SchemaVersion::new(1, 0),
            subject: format!("test/{n}"),
            payload: json!({"z": n, "a": {"y": 1, "b": [3, 2, 1]}}),
            valid_time: Utc
                .timestamp_opt(1_700_000_000, 123_456_789)
                .single()
                .expect("time"),
            labels: PolicyLabels::synthetic_operational(),
        }
    }

    fn sealed_chain(n: u64) -> Vec<SealedEvent> {
        let inst = institution();
        let prov = provenance();
        let mut head = (0u64, GENESIS_HASH);
        let mut out = Vec::new();
        for i in 0..n {
            let ctx = SealContext {
                institution: &inst,
                head_sequence: head.0,
                head_hash: head.1,
                record_time: Utc
                    .timestamp_opt(1_700_000_100 + i as i64, 987_654_321)
                    .single()
                    .expect("time"),
                command_id: CommandId::new(Uuid::from_u128(1000 + i as u128)).expect("id"),
                provenance: &prov,
            };
            let sealed = seal(&ctx, vec![draft(i)], || Uuid::from_u128(i as u128 + 1));
            head = (sealed[0].event.sequence, sealed[0].hash);
            out.extend(sealed);
        }
        out
    }

    fn verify(chain: &[SealedEvent]) -> Result<(u64, ChainHash), ChainError> {
        let inst = institution();
        let mut v = ChainVerifier::new(&inst);
        for s in chain {
            v.check(StoredLink {
                sequence: s.event.sequence,
                event_id: s.event.event_id,
                prev_hash: s.prev_hash,
                hash: s.hash,
                canonical: &s.canonical,
            })?;
        }
        let (seq, hash) = chain
            .last()
            .map_or((0, GENESIS_HASH), |s| (s.event.sequence, s.hash));
        v.finish(seq, hash)
    }

    #[test]
    fn encoding_is_deterministic_and_sorted() {
        let a = sealed_chain(3);
        let b = sealed_chain(3);
        assert_eq!(a, b);
        let text = String::from_utf8(a[0].canonical.clone()).expect("utf8");
        assert!(text.starts_with(r#"{"format":"harmonycare.journal.event/1.0-provisional","#));
        assert!(text.contains(r#""schema_version":"1.0""#), "{text}");
        assert!(
            text.contains(r#""payload":{"a":{"b":[3,2,1],"y":1},"z":0}"#),
            "{text}"
        );
        assert!(
            text.contains(r#""valid_time":"2023-11-14T22:13:20.123456Z""#),
            "{text}"
        );
    }

    #[test]
    fn canonical_bytes_round_trip() {
        for s in sealed_chain(2) {
            let decoded = JournalEvent::from_canonical_bytes(&s.canonical).expect("decode");
            assert_eq!(decoded, s.event);
            assert_eq!(decoded.canonical_bytes(), s.canonical);
        }
    }

    #[test]
    fn a_well_formed_chain_verifies() {
        let chain = sealed_chain(5);
        let (seq, hash) = verify(&chain).expect("valid chain");
        assert_eq!(seq, 5);
        assert_eq!(hash, chain[4].hash);
        assert_eq!(verify(&[]).expect("empty chain"), (0, GENESIS_HASH));
    }

    #[test]
    fn genesis_matches_the_documented_formula() {
        let chain = sealed_chain(1);
        let expected: [u8; 32] = Sha256::new()
            .chain_update([0u8; 32])
            .chain_update(&chain[0].canonical)
            .finalize()
            .into();
        assert_eq!(chain[0].hash.0, expected);
    }

    #[test]
    fn reordering_or_dropping_events_is_detected() {
        let mut chain = sealed_chain(4);
        chain.swap(1, 2);
        assert!(matches!(
            verify(&chain),
            Err(ChainError::SequenceGap { .. })
        ));
        let mut chain = sealed_chain(4);
        chain.remove(1);
        assert!(matches!(
            verify(&chain),
            Err(ChainError::SequenceGap { .. })
        ));
    }

    #[test]
    fn a_stale_head_is_detected() {
        let chain = sealed_chain(3);
        let inst = institution();
        let mut v = ChainVerifier::new(&inst);
        for s in &chain {
            v.check(StoredLink {
                sequence: s.event.sequence,
                event_id: s.event.event_id,
                prev_hash: s.prev_hash,
                hash: s.hash,
                canonical: &s.canonical,
            })
            .expect("link");
        }
        assert!(matches!(
            v.finish(2, chain[1].hash),
            Err(ChainError::HeadMismatch { .. })
        ));
    }

    proptest! {
        /// Changing any single byte of any stored event is detected.
        #[test]
        fn any_byte_mutation_is_detected(len in 1u64..6, pick in any::<prop::sample::Index>(), flip in 1u8..=255) {
            let mut chain = sealed_chain(len);
            let target = pick.index(chain.len());
            let pos = pick.index(chain[target].canonical.len());
            chain[target].canonical[pos] ^= flip;
            prop_assert!(verify(&chain).is_err());
        }
    }

    /// A slice-1 (format v0) event: integer schema version.
    fn legacy_v0_bytes() -> Vec<u8> {
        serde_json::to_vec(&json!({
            "format": LEGACY_FORMAT_V0,
            "institution_id": "synthetic-hospital.example.org",
            "sequence": 1,
            "event_id": "00000000-0000-0000-0000-000000000001",
            "event_type": "ops.resource.registered",
            "schema_version": 1,
            "subject": "ops.resource/00000000-0000-0000-0000-0000000000aa",
            "payload": {"x": 1},
            "valid_time": "2026-11-23T22:49:52.372398Z",
            "record_time": "2026-11-23T22:49:52.372398Z",
            "command_id": "00000000-0000-0000-0000-000000000002",
            "provenance": {
                "actor_id": "synthetic-ops-coordinator", "actor_kind": "person",
                "assurance": "development_unverified", "command_type": "ops.resource.register",
                "action_class": "A1", "policy_id": "dev-role-policy", "policy_version": "0.1.0",
                "source": "harmonycare-runtime/0.0.1"
            },
            "labels": {"sensitivity": "non_personal", "purposes": ["operations"], "data_origin": "synthetic"}
        }))
        .expect("json")
    }

    #[test]
    fn legacy_v0_events_are_upcast_and_still_verify() {
        let bytes = legacy_v0_bytes();
        let event = JournalEvent::from_canonical_bytes(&bytes).expect("upcast");
        assert_eq!(event.schema_version, SchemaVersion::new(1, 0));
        assert_eq!(event.format, LEGACY_FORMAT_V0);
        assert!(event.is_upcast());
        // The chain covers the stored bytes, so an upcast never breaks it.
        let inst = institution();
        let mut v = ChainVerifier::new(&inst);
        let hash = chain_hash(&GENESIS_HASH, &bytes);
        v.check(StoredLink {
            sequence: 1,
            event_id: event.event_id,
            prev_hash: GENESIS_HASH,
            hash,
            canonical: &bytes,
        })
        .expect("legacy link verifies");
        assert_eq!(v.finish(1, hash).expect("head"), (1, hash));
    }

    #[test]
    fn unknown_formats_are_refused() {
        let mut value: Value = serde_json::from_slice(&legacy_v0_bytes()).expect("json");
        value["format"] = json!("harmonycare.journal.event/9.9");
        assert!(
            JournalEvent::from_canonical_bytes(&serde_json::to_vec(&value).expect("json")).is_err()
        );
        // A current-format envelope with an integer schema version is invalid.
        value["format"] = json!(EVENT_FORMAT);
        assert!(
            JournalEvent::from_canonical_bytes(&serde_json::to_vec(&value).expect("json")).is_err()
        );
    }

    #[test]
    fn schema_versions_are_semantic() {
        let v: SchemaVersion = "1.2".parse().expect("parse");
        assert_eq!(v, SchemaVersion::new(1, 2));
        assert_eq!(v.to_string(), "1.2");
        assert_eq!(serde_json::to_string(&v).expect("json"), r#""1.2""#);
        for bad in ["1", "1.", ".1", "1.2.3", "01.0", "a.b", "-1.0", ""] {
            assert!(bad.parse::<SchemaVersion>().is_err(), "{bad:?}");
        }
        let reader = SchemaVersion::new(1, 3);
        assert!(reader.reads(SchemaVersion::new(1, 3)));
        assert!(reader.reads(SchemaVersion::new(1, 1)));
        assert!(
            !reader.reads(SchemaVersion::new(1, 0)),
            "older than two minors"
        );
        assert!(
            !reader.reads(SchemaVersion::new(1, 4)),
            "newer than the reader"
        );
        assert!(!reader.reads(SchemaVersion::new(2, 3)), "other major");
    }

    #[test]
    fn institution_ids_are_validated() {
        assert!(InstitutionId::parse("synthetic-hospital.example.org").is_some());
        for bad in ["", "ab", "Upper.example", "has space", &"a".repeat(129)] {
            assert!(InstitutionId::parse(bad).is_none(), "{bad:?}");
        }
    }
}
