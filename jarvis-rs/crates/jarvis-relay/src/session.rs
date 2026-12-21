//! Session directory backed by the lance-graph intake owner.
//!
//! Session, membership and role facts are resident rows in one
//! [`lance_graph_intake::Table`]. Live WebSocket senders remain external
//! resources and are held only in the handle map below; the table is the only
//! session-fact population.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lance_graph_contract::pg_row::{AbsentAs, LaneEncoding, PgType};
use lance_graph_intake::{ColumnConfig, ShapeConfig, SourceProfile, Table};
use lance_graph_quack::{Cmp, Col, Filter};
use tokio::sync::mpsc;

/// Role of a connected client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Desktop,
    Mobile,
    Host,
    Spectator,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionKind {
    Bridge,
    Broadcast,
}

impl Role {
    pub fn session_kind(self) -> SessionKind {
        match self {
            Role::Desktop | Role::Mobile => SessionKind::Bridge,
            Role::Host | Role::Spectator => SessionKind::Broadcast,
        }
    }
}

pub struct BroadcastRegistration {
    pub host_connected: bool,
}

const STATE_REFUSAL: &str = "state refusal";

// A Jarvis-local DT64 source profile. It registers no OGAR concept and claims
// no desktop vocabulary.
const RELAY_SESSION_CLASS: u32 = 0x4A56_5201;
const IRI_RECORD: &str = "urn:jarvis-relay/session#record";
const IRI_SESSION: &str = "urn:jarvis-relay/session#session";
const IRI_RELATION: &str = "urn:jarvis-relay/session#relation";
const IRI_CREATED_UNIX_SECONDS: &str = "urn:jarvis-relay/session#created-ms";
const COLUMNS: [&str; 4] = ["record", "session", "relation", "created_unix_seconds"];

const COL_RECORD: usize = 0;
const COL_SESSION: usize = 1;
const COL_RELATION: usize = 2;

const REL_BRIDGE_SESSION: &str = "bridge:session";
const REL_BROADCAST_SESSION: &str = "broadcast:session";
const REL_BRIDGE_DESKTOP: &str = "bridge:desktop";
const REL_BRIDGE_MOBILE: &str = "bridge:mobile";
const REL_BROADCAST_HOST: &str = "broadcast:host";
const REL_BROADCAST_SPECTATOR: &str = "broadcast:spectator";
const ALL_RELATIONS: [&str; 6] = [
    REL_BRIDGE_SESSION,
    REL_BROADCAST_SESSION,
    REL_BRIDGE_DESKTOP,
    REL_BRIDGE_MOBILE,
    REL_BROADCAST_HOST,
    REL_BROADCAST_SPECTATOR,
];

/// Thread-safe session directory.
#[derive(Clone)]
pub struct SessionStore {
    inner: Arc<Mutex<SessionDirectory>>,
}

struct SessionDirectory {
    table: Table,
    handles: HashMap<u64, mpsc::Sender<String>>,
    next_record: u64,
}

#[derive(Debug)]
struct SessionFact {
    record: u64,
    session: String,
    relation: String,
    created_unix_seconds: u64,
}

impl SessionStore {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(SessionDirectory::new())),
        }
    }

    /// Ensure a session exists with the requested kind.
    pub async fn ensure_session(
        &self,
        session_id: &str,
        kind: SessionKind,
    ) -> Result<bool, &'static str> {
        let mut directory = self.inner.lock().map_err(|_| STATE_REFUSAL)?;
        let same_kind = directory
            .facts_by_relation(marker_relation(kind))?
            .into_iter()
            .any(|fact| fact.session == session_id);
        if same_kind {
            return Ok(false);
        }
        let other_kind = match kind {
            SessionKind::Bridge => REL_BROADCAST_SESSION,
            SessionKind::Broadcast => REL_BRIDGE_SESSION,
        };
        if directory
            .facts_by_relation(other_kind)?
            .into_iter()
            .any(|fact| fact.session == session_id)
        {
            return Err("session kind mismatch");
        }
        directory.append_fact(session_id, marker_relation(kind))?;
        Ok(true)
    }

    /// Register a bridge client's sender. Returns the peer's sender if already connected.
    pub async fn register_bridge(
        &self,
        session_id: &str,
        role: Role,
        tx: mpsc::Sender<String>,
    ) -> Result<Option<mpsc::Sender<String>>, &'static str> {
        let relation = match role {
            Role::Desktop => REL_BRIDGE_DESKTOP,
            Role::Mobile => REL_BRIDGE_MOBILE,
            _ => return Err("invalid role for bridge session"),
        };
        let peer_relation = match role {
            Role::Desktop => REL_BRIDGE_MOBILE,
            Role::Mobile => REL_BRIDGE_DESKTOP,
            _ => unreachable!(),
        };

        let mut directory = self.inner.lock().map_err(|_| STATE_REFUSAL)?;
        let facts = directory.facts(session_id, None)?;
        if session_kind(&facts) != Some(SessionKind::Bridge) {
            return Err(if session_kind(&facts).is_some() {
                "session kind mismatch"
            } else {
                "session not found"
            });
        }
        if !directory.facts(session_id, Some(relation))?.is_empty() {
            return Err(match role {
                Role::Desktop => "desktop already connected",
                Role::Mobile => "mobile already connected",
                _ => unreachable!(),
            });
        }

        let record = directory.append_fact(session_id, relation)?;
        directory.handles.insert(record, tx);
        let peer = directory
            .facts(session_id, Some(peer_relation))?
            .into_iter()
            .next()
            .and_then(|fact| directory.handles.get(&fact.record).cloned());
        Ok(peer)
    }

    pub async fn register_broadcast(
        &self,
        session_id: &str,
        role: Role,
        tx: mpsc::Sender<String>,
    ) -> Result<BroadcastRegistration, &'static str> {
        let relation = match role {
            Role::Host => REL_BROADCAST_HOST,
            Role::Spectator => REL_BROADCAST_SPECTATOR,
            _ => return Err("invalid role for broadcast session"),
        };

        let mut directory = self.inner.lock().map_err(|_| STATE_REFUSAL)?;
        let facts = directory.facts(session_id, None)?;
        if session_kind(&facts) != Some(SessionKind::Broadcast) {
            return Err(if session_kind(&facts).is_some() {
                "session kind mismatch"
            } else {
                "session not found"
            });
        }
        if role == Role::Host
            && !directory
                .facts(session_id, Some(REL_BROADCAST_HOST))?
                .is_empty()
        {
            return Err("host already connected");
        }

        let record = directory.append_fact(session_id, relation)?;
        directory.handles.insert(record, tx);
        Ok(BroadcastRegistration {
            host_connected: !directory
                .facts(session_id, Some(REL_BROADCAST_HOST))?
                .is_empty(),
        })
    }

    /// Get the peer's sender for forwarding.
    pub async fn get_peer_tx(
        &self,
        session_id: &str,
        role: Role,
    ) -> Result<Option<mpsc::Sender<String>>, &'static str> {
        let peer_relation = match role {
            Role::Desktop => REL_BRIDGE_MOBILE,
            Role::Mobile => REL_BRIDGE_DESKTOP,
            _ => return Ok(None),
        };
        let directory = self.inner.lock().map_err(|_| STATE_REFUSAL)?;
        Ok(directory
            .facts(session_id, Some(peer_relation))?
            .into_iter()
            .next()
            .and_then(|fact| directory.handles.get(&fact.record).cloned()))
    }

    pub async fn try_broadcast_targets(
        &self,
        session_id: &str,
    ) -> Result<Vec<mpsc::Sender<String>>, &'static str> {
        let directory = self.inner.lock().map_err(|_| STATE_REFUSAL)?;
        directory.targets(session_id, true)
    }

    pub async fn try_spectator_targets(
        &self,
        session_id: &str,
    ) -> Result<Vec<mpsc::Sender<String>>, &'static str> {
        let directory = self.inner.lock().map_err(|_| STATE_REFUSAL)?;
        directory.targets(session_id, false)
    }

    pub async fn try_viewer_count(&self, session_id: &str) -> Result<usize, &'static str> {
        if cfg!(feature = "disable-native-session-facts") {
            return Ok(0);
        }

        let directory = self.inner.lock().map_err(|_| STATE_REFUSAL)?;
        Ok(directory
            .facts(session_id, Some(REL_BROADCAST_SPECTATOR))?
            .len())
    }

    /// Unregister a client. Returns true if the session was removed.
    pub async fn unregister(&self, session_id: &str, role: Role) -> Result<bool, &'static str> {
        let mut directory = self.inner.lock().map_err(|_| STATE_REFUSAL)?;
        let facts = directory.facts(session_id, None)?;
        let Some(kind) = session_kind(&facts) else {
            return Ok(false);
        };

        match (kind, role) {
            (_, Role::Desktop) | (_, Role::Mobile) if kind == SessionKind::Bridge => {
                let relation = if role == Role::Desktop {
                    REL_BRIDGE_DESKTOP
                } else {
                    REL_BRIDGE_MOBILE
                };
                directory.remove_connection(session_id, relation)?;
            }
            (_, Role::Host) if kind == SessionKind::Broadcast => {
                directory.remove_connection(session_id, REL_BROADCAST_HOST)?;
            }
            (_, Role::Spectator) if kind == SessionKind::Broadcast => {
                for fact in directory.facts(session_id, Some(REL_BROADCAST_SPECTATOR))? {
                    let closed = directory
                        .handles
                        .get(&fact.record)
                        .is_none_or(mpsc::Sender::is_closed);
                    if closed {
                        directory
                            .table
                            .delete_key(fact.record)
                            .map_err(state_refusal)?;
                        directory.handles.remove(&fact.record);
                    }
                }
            }
            _ => return Ok(false),
        }

        if directory.connection_facts(session_id, kind)?.is_empty() {
            for fact in directory.facts(session_id, None)? {
                directory
                    .table
                    .delete_key(fact.record)
                    .map_err(state_refusal)?;
            }
            return Ok(true);
        }
        Ok(false)
    }

    /// Reap sessions older than `max_age` with no live peer.
    pub async fn reap_stale(&self, max_age: Duration) -> Result<(), &'static str> {
        let mut directory = self.inner.lock().map_err(|_| STATE_REFUSAL)?;
        let now = now_unix_seconds();
        let markers = [
            (REL_BRIDGE_SESSION, SessionKind::Bridge),
            (REL_BROADCAST_SESSION, SessionKind::Broadcast),
        ];
        for (relation, kind) in markers {
            for marker in directory.facts_by_relation(relation)? {
                let age = now.saturating_sub(marker.created_unix_seconds);
                if age > max_age.as_secs()
                    && directory
                        .connection_facts(&marker.session, kind)?
                        .is_empty()
                {
                    tracing::info!(session_id = %marker.session, "Reaping stale session");
                    directory
                        .table
                        .delete_key(marker.record)
                        .map_err(state_refusal)?;
                }
            }
        }
        Ok(())
    }

    /// Check if a session exists.
    pub async fn try_exists(&self, session_id: &str) -> Result<bool, &'static str> {
        let directory = self.inner.lock().map_err(|_| STATE_REFUSAL)?;
        ALL_RELATIONS.iter().try_fold(false, |found, relation| {
            if found {
                return Ok(true);
            }
            Ok(directory
                .facts_by_relation(relation)?
                .into_iter()
                .any(|fact| fact.session == session_id))
        })
    }

    /// Number of active sessions.
    pub async fn try_count(&self) -> Result<usize, &'static str> {
        let directory = self.inner.lock().map_err(|_| STATE_REFUSAL)?;
        Ok(directory.facts_by_relation(REL_BRIDGE_SESSION)?.len()
            + directory.facts_by_relation(REL_BROADCAST_SESSION)?.len())
    }

    pub async fn count(&self) -> usize {
        self.try_count().await.unwrap_or(0)
    }
}

impl SessionDirectory {
    fn new() -> Self {
        let mut columns = BTreeMap::new();
        for (name, ty, encoding) in [
            ("record", PgType::Int8, LaneEncoding::Unsigned),
            ("session", PgType::Text, LaneEncoding::TextCode),
            ("relation", PgType::Text, LaneEncoding::TextCode),
            ("created_unix_seconds", PgType::Int8, LaneEncoding::Unsigned),
        ] {
            columns.insert(
                name.to_owned(),
                ColumnConfig {
                    ty: Some(ty),
                    encoding: Some(encoding),
                    absent: Some(AbsentAs::Null),
                },
            );
        }
        let config = ShapeConfig {
            columns,
            key: Some("record".to_owned()),
        };
        let profile = SourceProfile::new(
            RELAY_SESSION_CLASS,
            &[
                ("record", IRI_RECORD),
                ("session", IRI_SESSION),
                ("relation", IRI_RELATION),
                ("created_unix_seconds", IRI_CREATED_UNIX_SECONDS),
            ],
            config,
        )
        .expect("register relay session source profile");
        let mut table = Table::from_rows_in("jarvis_relay_sessions", &profile, &COLUMNS, &[])
            .expect("declare relay session fact table");
        let mut next_record = 1;
        for relation in ALL_RELATIONS {
            let record = next_record.to_string();
            let created = now_unix_seconds().to_string();
            let owned = [
                Some(record),
                Some("relation-vocabulary".to_owned()),
                Some((*relation).to_owned()),
                Some(created),
            ];
            let row: Vec<Option<&str>> = owned.iter().map(|cell| cell.as_deref()).collect();
            table
                .append(&[row])
                .expect("seed relay relation vocabulary");
            next_record += 1;
        }
        for record in 1..next_record {
            table.delete_key(record).expect("remove relation seed rows");
        }
        Self {
            table,
            handles: HashMap::new(),
            next_record,
        }
    }

    fn append_fact(&mut self, session: &str, relation: &str) -> Result<u64, &'static str> {
        let record = self.next_record;
        let created = now_unix_seconds().to_string();
        let owned = [
            Some(record.to_string()),
            Some(session.to_owned()),
            Some(relation.to_owned()),
            Some(created),
        ];
        let row: Vec<Option<&str>> = owned.iter().map(|cell| cell.as_deref()).collect();
        self.table.append(&[row]).map_err(state_refusal)?;
        self.next_record = self.next_record.checked_add(1).ok_or(STATE_REFUSAL)?;
        Ok(record)
    }

    fn facts(
        &self,
        session: &str,
        relation: Option<&str>,
    ) -> Result<Vec<SessionFact>, &'static str> {
        let frame = self.table.frame();
        let session_code = self
            .table
            .code_for(&frame, IRI_SESSION, session)
            .ok_or(STATE_REFUSAL)?;
        let filter = match relation {
            Some(relation) => {
                let relation_code = self
                    .table
                    .code_for(&frame, IRI_RELATION, relation)
                    .ok_or(STATE_REFUSAL)?;
                Filter::and([
                    Filter::cmp(Col(COL_SESSION as u16), Cmp::EqU32(session_code)),
                    Filter::cmp(Col(COL_RELATION as u16), Cmp::EqU32(relation_code)),
                ])
            }
            None => Filter::cmp(Col(COL_SESSION as u16), Cmp::EqU32(session_code)),
        };
        let rows = self.table.select_where(&filter).map_err(state_refusal)?;
        rows.rows
            .iter()
            .map(|row| {
                Ok(SessionFact {
                    record: row[COL_RECORD]
                        .as_deref()
                        .and_then(|v| v.parse().ok())
                        .ok_or(STATE_REFUSAL)?,
                    session: row[COL_SESSION].clone().ok_or(STATE_REFUSAL)?,
                    relation: row[COL_RELATION].clone().ok_or(STATE_REFUSAL)?,
                    created_unix_seconds: row[3]
                        .as_deref()
                        .and_then(|v| v.parse().ok())
                        .ok_or(STATE_REFUSAL)?,
                })
            })
            .collect()
    }

    fn facts_by_relation(&self, relation: &str) -> Result<Vec<SessionFact>, &'static str> {
        let frame = self.table.frame();
        let relation_code = self
            .table
            .code_for(&frame, IRI_RELATION, relation)
            .ok_or(STATE_REFUSAL)?;
        let filter = Filter::cmp(Col(COL_RELATION as u16), Cmp::EqU32(relation_code));
        let rows = self.table.select_where(&filter).map_err(state_refusal)?;
        rows.rows
            .iter()
            .map(|row| {
                Ok(SessionFact {
                    record: row[COL_RECORD]
                        .as_deref()
                        .and_then(|v| v.parse().ok())
                        .ok_or(STATE_REFUSAL)?,
                    session: row[COL_SESSION].clone().ok_or(STATE_REFUSAL)?,
                    relation: row[COL_RELATION].clone().ok_or(STATE_REFUSAL)?,
                    created_unix_seconds: row[3]
                        .as_deref()
                        .and_then(|v| v.parse().ok())
                        .ok_or(STATE_REFUSAL)?,
                })
            })
            .collect()
    }

    fn connection_facts(
        &self,
        session: &str,
        kind: SessionKind,
    ) -> Result<Vec<SessionFact>, &'static str> {
        let relations: &[&str] = match kind {
            SessionKind::Bridge => &[REL_BRIDGE_DESKTOP, REL_BRIDGE_MOBILE],
            SessionKind::Broadcast => &[REL_BROADCAST_HOST, REL_BROADCAST_SPECTATOR],
        };
        let mut out = Vec::new();
        for relation in relations {
            out.extend(self.facts(session, Some(relation))?);
        }
        Ok(out)
    }

    fn remove_connection(&mut self, session: &str, relation: &str) -> Result<(), &'static str> {
        if let Some(fact) = self.facts(session, Some(relation))?.into_iter().next() {
            self.table.delete_key(fact.record).map_err(state_refusal)?;
            self.handles.remove(&fact.record);
        }
        Ok(())
    }

    fn targets(
        &self,
        session: &str,
        include_host: bool,
    ) -> Result<Vec<mpsc::Sender<String>>, &'static str> {
        if cfg!(feature = "disable-native-session-facts") {
            return Ok(Vec::new());
        }

        let mut out = Vec::new();
        if include_host {
            for fact in self.facts(session, Some(REL_BROADCAST_HOST))? {
                if let Some(tx) = self.handles.get(&fact.record) {
                    out.push(tx.clone());
                }
            }
        }
        for fact in self.facts(session, Some(REL_BROADCAST_SPECTATOR))? {
            if let Some(tx) = self.handles.get(&fact.record) {
                out.push(tx.clone());
            }
        }
        Ok(out)
    }
}

fn session_kind(facts: &[SessionFact]) -> Option<SessionKind> {
    if facts.iter().any(|fact| fact.relation == REL_BRIDGE_SESSION) {
        Some(SessionKind::Bridge)
    } else if facts
        .iter()
        .any(|fact| fact.relation == REL_BROADCAST_SESSION)
    {
        Some(SessionKind::Broadcast)
    } else {
        None
    }
}

fn marker_relation(kind: SessionKind) -> &'static str {
    match kind {
        SessionKind::Bridge => REL_BRIDGE_SESSION,
        SessionKind::Broadcast => REL_BROADCAST_SESSION,
    }
}

fn now_unix_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn state_refusal(_: lance_graph_intake::IntakeRefusal) -> &'static str {
    STATE_REFUSAL
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channel() -> (mpsc::Sender<String>, mpsc::Receiver<String>) {
        mpsc::channel(8)
    }

    #[tokio::test]
    async fn bridge_pairing_and_peer_forwarding_match_the_old_decision() {
        let store = SessionStore::new();
        assert!(store
            .ensure_session("pair", SessionKind::Bridge)
            .await
            .unwrap());
        assert!(!store
            .ensure_session("pair", SessionKind::Bridge)
            .await
            .unwrap());
        assert_eq!(
            store.ensure_session("pair", SessionKind::Broadcast).await,
            Err("session kind mismatch")
        );

        let (desktop_tx, mut desktop_rx) = channel();
        let (mobile_tx, mut mobile_rx) = channel();
        assert!(matches!(
            store
                .register_bridge("pair", Role::Desktop, desktop_tx)
                .await,
            Ok(None)
        ));
        assert!(matches!(
            store
                .register_bridge("pair", Role::Desktop, channel().0)
                .await,
            Err("desktop already connected")
        ));
        let peer = store
            .register_bridge("pair", Role::Mobile, mobile_tx)
            .await
            .unwrap();
        assert!(peer.is_some());

        let peer = store
            .get_peer_tx("pair", Role::Mobile)
            .await
            .unwrap()
            .unwrap();
        peer.send("desktop message".to_owned()).await.unwrap();
        assert_eq!(desktop_rx.recv().await.as_deref(), Some("desktop message"));

        let peer = store
            .get_peer_tx("pair", Role::Desktop)
            .await
            .unwrap()
            .unwrap();
        peer.send("mobile message".to_owned()).await.unwrap();
        assert_eq!(mobile_rx.recv().await.as_deref(), Some("mobile message"));

        assert!(!store.unregister("pair", Role::Desktop).await.unwrap());
        assert!(matches!(
            store.get_peer_tx("pair", Role::Mobile).await,
            Ok(None)
        ));
        assert!(store.unregister("pair", Role::Mobile).await.unwrap());
        assert!(!store.try_exists("pair").await.unwrap());
    }

    #[tokio::test]
    async fn broadcast_targets_preserve_distinct_spectator_occurrences() {
        let store = SessionStore::new();
        store
            .ensure_session("show", SessionKind::Broadcast)
            .await
            .unwrap();
        let (host_tx, mut host_rx) = channel();
        let (spec_a_tx, mut spec_a_rx) = channel();
        let (spec_b_tx, mut spec_b_rx) = channel();

        let registration = store
            .register_broadcast("show", Role::Host, host_tx)
            .await
            .unwrap();
        assert!(registration.host_connected);
        let registration = store
            .register_broadcast("show", Role::Spectator, spec_a_tx)
            .await
            .unwrap();
        assert!(registration.host_connected);
        store
            .register_broadcast("show", Role::Spectator, spec_b_tx)
            .await
            .unwrap();

        assert_eq!(store.try_viewer_count("show").await, Ok(2));
        let targets = store.try_broadcast_targets("show").await.unwrap();
        assert_eq!(targets.len(), 3);
        for target in targets {
            target.send("frame".to_owned()).await.unwrap();
        }
        assert_eq!(host_rx.recv().await.as_deref(), Some("frame"));
        assert_eq!(spec_a_rx.recv().await.as_deref(), Some("frame"));
        assert_eq!(spec_b_rx.recv().await.as_deref(), Some("frame"));
    }

    #[tokio::test]
    async fn per_session_viewer_counts_change_while_total_stays_constant() {
        let store = SessionStore::new();
        store
            .ensure_session("a", SessionKind::Broadcast)
            .await
            .unwrap();
        store
            .ensure_session("b", SessionKind::Broadcast)
            .await
            .unwrap();
        store
            .register_broadcast("a", Role::Host, channel().0)
            .await
            .unwrap();
        store
            .register_broadcast("b", Role::Host, channel().0)
            .await
            .unwrap();
        let (a1_tx, a1_rx) = channel();
        let (_a2_tx, _a2_rx) = channel();
        let (_b1_tx, _b1_rx) = channel();
        store
            .register_broadcast("a", Role::Spectator, a1_tx)
            .await
            .unwrap();
        store
            .register_broadcast("a", Role::Spectator, _a2_tx)
            .await
            .unwrap();
        store
            .register_broadcast("b", Role::Spectator, _b1_tx)
            .await
            .unwrap();

        assert_eq!(store.try_viewer_count("a").await, Ok(2));
        assert_eq!(store.try_viewer_count("b").await, Ok(1));
        assert_eq!(store.try_count().await, Ok(2));

        drop(a1_rx);
        store.unregister("a", Role::Spectator).await.unwrap();
        assert_eq!(store.try_viewer_count("a").await, Ok(1));
        assert_eq!(store.try_viewer_count("b").await, Ok(1));
        assert_eq!(store.try_count().await, Ok(2));

        store
            .register_broadcast("b", Role::Spectator, channel().0)
            .await
            .unwrap();
        assert_eq!(store.try_viewer_count("a").await, Ok(1));
        assert_eq!(store.try_viewer_count("b").await, Ok(2));
        assert_eq!(
            store.try_viewer_count("a").await.unwrap() + store.try_viewer_count("b").await.unwrap(),
            3,
            "the total stayed constant while the per-session counts changed"
        );
    }

    #[tokio::test]
    async fn removing_last_broadcast_participant_removes_the_session_fact() {
        let store = SessionStore::new();
        store
            .ensure_session("gone", SessionKind::Broadcast)
            .await
            .unwrap();
        store
            .register_broadcast("gone", Role::Host, channel().0)
            .await
            .unwrap();
        let (spec_tx, spec_rx) = channel();
        store
            .register_broadcast("gone", Role::Spectator, spec_tx)
            .await
            .unwrap();
        drop(spec_rx);
        store.unregister("gone", Role::Spectator).await.unwrap();
        assert!(store.try_exists("gone").await.unwrap());
        assert!(store.unregister("gone", Role::Host).await.unwrap());
        assert!(!store.try_exists("gone").await.unwrap());
        assert_eq!(store.try_count().await, Ok(0));
    }

    #[tokio::test]
    async fn stale_empty_sessions_are_reaped_from_resident_facts() {
        let store = SessionStore::new();
        store
            .ensure_session("stale", SessionKind::Bridge)
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(1_100)).await;
        store.reap_stale(Duration::ZERO).await.unwrap();
        assert!(!store.try_exists("stale").await.unwrap());
        assert_eq!(store.try_count().await, Ok(0));
    }

    #[allow(unused_variables)]
    #[tokio::test]
    async fn native_facts_drive_broadcast_target_decisions() {
        let store = SessionStore::new();
        store
            .ensure_session("control", SessionKind::Broadcast)
            .await
            .unwrap();
        store
            .register_broadcast("control", Role::Host, channel().0)
            .await
            .unwrap();
        store
            .register_broadcast("control", Role::Spectator, channel().0)
            .await
            .unwrap();
        store
            .register_broadcast("control", Role::Spectator, channel().0)
            .await
            .unwrap();

        let targets = store
            .try_broadcast_targets("control")
            .await
            .expect("native fact read");
        #[cfg(not(feature = "disable-native-session-facts"))]
        {
            assert_eq!(
                targets.len(),
                3,
                "native facts must drive broadcast target decisions"
            );
            assert_eq!(store.try_viewer_count("control").await, Ok(2));
        }
        #[cfg(feature = "disable-native-session-facts")]
        panic!("native facts must drive broadcast target decisions");
    }
}
