mod graph;
pub mod object_cache;
pub mod operation;

use std::borrow::Borrow;
use std::collections::HashMap;
use std::collections::HashSet;
use std::collections::hash_map::Entry;
use std::sync::Arc;

use dashmap::DashMap;
use dashmap::mapref::one::Ref;
use dashmap::mapref::one::RefMut;
use diesel::QueryableByName;
use diesel::sql_query;
use diesel::sql_types::BigInt;
use diesel::sql_types::Double;
use diesel::sql_types::Integer;
use diesel::sql_types::Nullable;
use diesel::sql_types::Text;
#[expect(
    clippy::unused_trait_names,
    reason = "if not in scope, collides with `diesel::prelude::RunQueryDsl`"
)]
use diesel_async::RunQueryDsl;
use enum_map::EnumMap;
use geos::geojson::Geometry;
pub use graph::Graph;
use itertools::Itertools as _;
use schemas::infra::Crossing;
use schemas::infra::Direction;
use schemas::infra::DirectionalTrackRange;
use schemas::infra::DoubleSlipSwitch;
use schemas::infra::Electrification;
use schemas::infra::Endpoint;
use schemas::infra::LevelCrossingPart;
use schemas::infra::Link;
use schemas::infra::NeutralSection;
use schemas::infra::OperationalPointPart;
use schemas::infra::PointSwitch;
use schemas::infra::RailJson;
use schemas::infra::Route;
use schemas::infra::RoutePath;
use schemas::infra::SingleSlipSwitch;
use schemas::infra::SpeedSection;
use schemas::infra::SwitchDirection;
use schemas::infra::SwitchType;
use schemas::infra::TrackEndpoint;
use schemas::infra::Waypoint;
use schemas::primitives::OSRDIdentified;
use schemas::primitives::OSRDObject;
use schemas::primitives::ObjectRef;
use schemas::primitives::ObjectType;
use serde::Deserialize;
use serde::Serialize;
use std::ops::DerefMut as _;
use thiserror::Error;

use crate::infra_cache::object_cache::BufferStopCache;
use crate::infra_cache::object_cache::DetectorCache;
use crate::infra_cache::object_cache::LevelCrossingCache;
use crate::infra_cache::object_cache::OperationalPointCache;
use crate::infra_cache::object_cache::SignalCache;
use crate::infra_cache::object_cache::SwitchCache;
use crate::infra_cache::object_cache::TrackSectionCache;
use crate::infra_cache::operation::CacheOperation;
use cache::Client as ValkeyClient;
use database::DbConnection;
use models::Infra;
use models::railjson::find_all_schemas;
use schemas::infra::InfraObject;
use schemas::primitives::BoundingBox;

/// Contains infra cached data used to generate layers and errors
#[derive(Debug, Default, Clone)]
pub struct InfraCache {
    /// Map track section id to the list of objects that depend on it
    /// Contains all referenced track sections (not only existing ones)
    pub track_sections_refs: HashMap<String, HashSet<ObjectRef>>,

    /// Map reference to their cache object
    objects: EnumMap<ObjectType, HashMap<String, ObjectCache>>,

    /// Infra version of the current infra
    pub infra_version: i64,
}

pub trait Cache: OSRDObject {
    /// Return the list of track section ids referenced by the object
    fn get_track_referenced_id(&self) -> Vec<&String>;

    /// Build and return the cache object
    fn get_object_cache(&self) -> ObjectCache;
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub enum ObjectCache {
    TrackSection(TrackSectionCache),
    Signal(SignalCache),
    SpeedSection(SpeedSection),
    Switch(SwitchCache),
    Detector(DetectorCache),
    BufferStop(BufferStopCache),
    Route(Route),
    OperationalPoint(OperationalPointCache),
    SwitchType(SwitchType),
    Electrification(Electrification),
    NeutralSection(NeutralSection),
    LevelCrossing(LevelCrossingCache),
}

impl From<InfraObject> for ObjectCache {
    fn from(infra_object: InfraObject) -> Self {
        match infra_object {
            InfraObject::TrackSection { railjson } => ObjectCache::TrackSection(railjson.into()),
            InfraObject::Signal { railjson } => ObjectCache::Signal(railjson.into()),
            InfraObject::NeutralSection { railjson } => ObjectCache::NeutralSection(railjson),
            InfraObject::SpeedSection { railjson } => ObjectCache::SpeedSection(railjson),
            InfraObject::Switch { railjson } => ObjectCache::Switch(railjson.into()),
            InfraObject::SwitchType { railjson } => ObjectCache::SwitchType(railjson),
            InfraObject::Detector { railjson } => ObjectCache::Detector(railjson.into()),
            InfraObject::BufferStop { railjson } => ObjectCache::BufferStop(railjson.into()),
            InfraObject::Route { railjson } => ObjectCache::Route(railjson),
            InfraObject::OperationalPoint { railjson } => {
                ObjectCache::OperationalPoint(railjson.into())
            }
            InfraObject::Electrification { railjson } => ObjectCache::Electrification(railjson),
            InfraObject::LevelCrossing { railjson } => ObjectCache::LevelCrossing(railjson.into()),
        }
    }
}

impl<T: Cache> From<T> for ObjectCache {
    fn from(cache: T) -> Self {
        cache.get_object_cache()
    }
}

impl OSRDIdentified for ObjectCache {
    fn get_id(&self) -> &String {
        match self {
            ObjectCache::TrackSection(obj) => obj.get_id(),
            ObjectCache::Signal(obj) => obj.get_id(),
            ObjectCache::SpeedSection(obj) => obj.get_id(),
            ObjectCache::Switch(obj) => obj.get_id(),
            ObjectCache::Detector(obj) => obj.get_id(),
            ObjectCache::BufferStop(obj) => obj.get_id(),
            ObjectCache::Route(obj) => obj.get_id(),
            ObjectCache::OperationalPoint(obj) => obj.get_id(),
            ObjectCache::SwitchType(obj) => obj.get_id(),
            ObjectCache::Electrification(obj) => obj.get_id(),
            ObjectCache::NeutralSection(obj) => obj.get_id(),
            ObjectCache::LevelCrossing(obj) => obj.get_id(),
        }
    }
}

impl OSRDObject for ObjectCache {
    fn get_type(&self) -> ObjectType {
        match self {
            ObjectCache::TrackSection(_) => ObjectType::TrackSection,
            ObjectCache::Signal(_) => ObjectType::Signal,
            ObjectCache::SpeedSection(_) => ObjectType::SpeedSection,
            ObjectCache::Switch(_) => ObjectType::Switch,
            ObjectCache::Detector(_) => ObjectType::Detector,
            ObjectCache::BufferStop(_) => ObjectType::BufferStop,
            ObjectCache::Route(_) => ObjectType::Route,
            ObjectCache::OperationalPoint(_) => ObjectType::OperationalPoint,
            ObjectCache::SwitchType(_) => ObjectType::SwitchType,
            ObjectCache::Electrification(_) => ObjectType::Electrification,
            ObjectCache::NeutralSection(_) => ObjectType::NeutralSection,
            ObjectCache::LevelCrossing(_) => ObjectType::LevelCrossing,
        }
    }
}

impl ObjectCache {
    fn get_track_referenced_id(&self) -> Vec<&String> {
        match self {
            ObjectCache::TrackSection(track) => track.get_track_referenced_id(),
            ObjectCache::Signal(signal) => signal.get_track_referenced_id(),
            ObjectCache::SpeedSection(speed) => speed.get_track_referenced_id(),
            ObjectCache::Switch(switch) => switch.get_track_referenced_id(),
            ObjectCache::Detector(detector) => detector.get_track_referenced_id(),
            ObjectCache::BufferStop(buffer_stop) => buffer_stop.get_track_referenced_id(),
            ObjectCache::Route(route) => route.get_track_referenced_id(),
            ObjectCache::OperationalPoint(op) => op.get_track_referenced_id(),
            ObjectCache::SwitchType(switch_type) => switch_type.get_track_referenced_id(),
            ObjectCache::Electrification(electrification) => {
                electrification.get_track_referenced_id()
            }
            ObjectCache::NeutralSection(neutral_section) => {
                neutral_section.get_track_referenced_id()
            }
            ObjectCache::LevelCrossing(level_crossing) => level_crossing.get_track_referenced_id(),
        }
    }

    /// Unwrap a track section from the object cache
    pub fn unwrap_track_section(&self) -> &TrackSectionCache {
        match self {
            ObjectCache::TrackSection(track) => track,
            _ => panic!("ObjectCache is not a TrackSection"),
        }
    }

    /// Unwrap a signal from the object cache
    pub fn unwrap_signal(&self) -> &SignalCache {
        match self {
            ObjectCache::Signal(signal) => signal,
            _ => panic!("ObjectCache is not a Signal"),
        }
    }

    /// Unwrap a speed section from the object cache
    pub fn unwrap_speed_section(&self) -> &SpeedSection {
        match self {
            ObjectCache::SpeedSection(speed) => speed,
            _ => panic!("ObjectCache is not a SpeedSection"),
        }
    }

    /// Unwrap a switch from the object cache
    pub fn unwrap_switch(&self) -> &SwitchCache {
        match self {
            ObjectCache::Switch(switch) => switch,
            _ => panic!("ObjectCache is not a Switch"),
        }
    }

    /// Unwrap a detector from the object cache
    pub fn unwrap_detector(&self) -> &DetectorCache {
        match self {
            ObjectCache::Detector(detector) => detector,
            _ => panic!("ObjectCache is not a Detector"),
        }
    }

    /// Unwrap a buffer stop from the object cache
    pub fn unwrap_buffer_stop(&self) -> &BufferStopCache {
        match self {
            ObjectCache::BufferStop(buffer_stop) => buffer_stop,
            _ => panic!("ObjectCache is not a BufferStop"),
        }
    }

    /// Unwrap a route from the object cache
    pub fn unwrap_route(&self) -> &Route {
        match self {
            ObjectCache::Route(route) => route,
            _ => panic!("ObjectCache is not a Route"),
        }
    }

    /// Unwrap an operational point from the object cache
    pub fn unwrap_operational_point(&self) -> &OperationalPointCache {
        match self {
            ObjectCache::OperationalPoint(op) => op,
            _ => panic!("ObjectCache is not a OperationalPoint"),
        }
    }

    /// Unwrap a switch type from the object cache
    pub fn unwrap_switch_type(&self) -> &SwitchType {
        match self {
            ObjectCache::SwitchType(switch_type) => switch_type,
            _ => panic!("ObjectCache is not a SwitchType"),
        }
    }

    /// Unwrap a electrification from the object cache
    pub fn unwrap_electrification(&self) -> &Electrification {
        match self {
            ObjectCache::Electrification(electrification) => electrification,
            _ => panic!("ObjectCache is not a Electrification"),
        }
    }

    /// Unwrap a neutral section from the object cache
    pub fn unwrap_neutral_section(&self) -> &NeutralSection {
        match self {
            ObjectCache::NeutralSection(neutral_section) => neutral_section,
            _ => panic!("ObjectCache is not a NeutralSection"),
        }
    }

    /// Unwrap a level crossing from the object cache
    pub fn unwrap_level_crossing(&self) -> &LevelCrossingCache {
        match self {
            ObjectCache::LevelCrossing(lc) => lc,
            _ => panic!("ObjectCache is not a LevelCrossing"),
        }
    }
}

#[derive(QueryableByName, Debug, Clone)]
pub struct TrackQueryable {
    #[diesel(sql_type = Text)]
    pub obj_id: String,
    #[diesel(sql_type = Nullable<Integer>)]
    pub line_code: Option<i32>,
    #[diesel(sql_type = Double)]
    pub length: f64,
    #[diesel(sql_type = Text)]
    pub curves: String,
    #[diesel(sql_type = Text)]
    pub slopes: String,
    #[diesel(sql_type = Text)]
    pub geo: String,
}

impl From<TrackQueryable> for TrackSectionCache {
    fn from(track: TrackQueryable) -> Self {
        let geo: Geometry =
            serde_json::from_str(&track.geo).expect("invalid track section geometry");
        Self {
            obj_id: track.obj_id,
            length: track.length,
            curves: serde_json::from_str(&track.curves).unwrap(),
            slopes: serde_json::from_str(&track.slopes).unwrap(),
            line_code: track.line_code,
            bbox_geo: BoundingBox::from_geometry(geo)
                .expect("tracksections' geometry must be LineStrings"),
        }
    }
}

#[derive(QueryableByName, Debug, Clone)]
pub struct SwitchQueryable {
    #[diesel(sql_type = Text)]
    pub obj_id: String,
    #[diesel(sql_type = Text)]
    pub switch_type: String,
    #[diesel(sql_type = Text)]
    pub ports: String,
}

impl From<SwitchQueryable> for SwitchCache {
    fn from(switch: SwitchQueryable) -> Self {
        Self {
            obj_id: switch.obj_id,
            switch_type: switch.switch_type,
            ports: serde_json::from_str(&switch.ports).unwrap(),
        }
    }
}

#[derive(QueryableByName, Debug, Clone)]
pub struct OperationalPointQueryable {
    #[diesel(sql_type = Text)]
    pub obj_id: String,
    #[diesel(sql_type = Text)]
    pub parts: String,
}

impl From<OperationalPointQueryable> for OperationalPointCache {
    fn from(op: OperationalPointQueryable) -> Self {
        let parts: Vec<OperationalPointPart> = serde_json::from_str(&op.parts).unwrap();
        Self {
            obj_id: op.obj_id,
            parts: parts.into_iter().map_into().collect(),
        }
    }
}

#[derive(QueryableByName, Debug, Clone)]
struct LevelCrossingQueryable {
    #[diesel(sql_type = Text)]
    pub obj_id: String,
    #[diesel(sql_type = Text)]
    pub parts: String,
}

impl From<LevelCrossingQueryable> for LevelCrossingCache {
    fn from(lcq: LevelCrossingQueryable) -> Self {
        let parts: Vec<LevelCrossingPart> = serde_json::from_str(&lcq.parts).unwrap();
        Self {
            obj_id: lcq.obj_id,
            parts: parts.into_iter().map_into().collect(),
        }
    }
}

impl InfraCache {
    /// Add an object to the cache.
    /// If the object already exists, it will fail (without inserting).
    pub fn add<T: Cache>(&mut self, obj: &T) -> Result<(), CacheOperationError> {
        for track_id in obj.get_track_referenced_id() {
            self.track_sections_refs
                .entry(track_id.clone())
                .or_default()
                .insert(obj.get_ref());
        }

        let entry = self.objects[obj.get_type()].entry(obj.get_id().clone());
        match entry {
            Entry::Occupied(_) => Err(CacheOperationError::DuplicateIdsProvided {
                obj_type: obj.get_type().to_string(),
                obj_id: obj.get_id().clone(),
            }),
            Entry::Vacant(v) => {
                v.insert(obj.get_object_cache());
                Ok(())
            }
        }
    }

    /// Retrieve the cache of track sections
    pub fn track_sections(&self) -> &HashMap<String, ObjectCache> {
        &self.objects[ObjectType::TrackSection]
    }

    /// Retrieve the cache of detectors
    pub fn detectors(&self) -> &HashMap<String, ObjectCache> {
        &self.objects[ObjectType::Detector]
    }

    /// Retrieve the cache of buffer stops
    pub fn buffer_stops(&self) -> &HashMap<String, ObjectCache> {
        &self.objects[ObjectType::BufferStop]
    }

    /// Retrieve the cache of signals
    pub fn signals(&self) -> &HashMap<String, ObjectCache> {
        &self.objects[ObjectType::Signal]
    }

    /// Retrieve the cache of speed sections
    pub fn speed_sections(&self) -> &HashMap<String, ObjectCache> {
        &self.objects[ObjectType::SpeedSection]
    }

    /// Retrieve the cache of neutral sections
    pub fn neutral_sections(&self) -> &HashMap<String, ObjectCache> {
        &self.objects[ObjectType::NeutralSection]
    }

    /// Retrieve the cache of routes
    pub fn routes(&self) -> &HashMap<String, ObjectCache> {
        &self.objects[ObjectType::Route]
    }

    /// Retrieve the cache of switches
    pub fn switches(&self) -> &HashMap<String, ObjectCache> {
        &self.objects[ObjectType::Switch]
    }

    /// Retrieve the cache of switch types
    pub fn switch_types(&self) -> &HashMap<String, ObjectCache> {
        &self.objects[ObjectType::SwitchType]
    }

    /// Retrieve the cache of operational points
    pub fn operational_points(&self) -> &HashMap<String, ObjectCache> {
        &self.objects[ObjectType::OperationalPoint]
    }

    /// Retrieve the cache of electrifications
    pub fn electrifications(&self) -> &HashMap<String, ObjectCache> {
        &self.objects[ObjectType::Electrification]
    }

    /// Retrieve the cache of level_crossings
    pub fn level_crossings(&self) -> &HashMap<String, ObjectCache> {
        &self.objects[ObjectType::LevelCrossing]
    }

    pub fn get_objects_by_type(&self, object_type: ObjectType) -> &HashMap<String, ObjectCache> {
        &self.objects[object_type]
    }

    // TODO: `too_many_arguments` can probably be removed (but might need some refacto)
    #[expect(
        clippy::too_many_arguments,
        reason = "Infra does have a lot of different parts 🤷"
    )]
    fn from_objects(
        mut ts: impl Iterator<Item = impl Borrow<TrackSectionCache>>,
        mut s: impl Iterator<Item = impl Borrow<SignalCache>>,
        mut ss: impl Iterator<Item = impl Borrow<SpeedSection>>,
        mut ns: impl Iterator<Item = impl Borrow<NeutralSection>>,
        mut r: impl Iterator<Item = impl Borrow<Route>>,
        mut op: impl Iterator<Item = impl Borrow<OperationalPointCache>>,
        mut sw: impl Iterator<Item = impl Borrow<SwitchCache>>,
        mut st: impl Iterator<Item = impl Borrow<SwitchType>>,
        mut d: impl Iterator<Item = impl Borrow<DetectorCache>>,
        mut bs: impl Iterator<Item = impl Borrow<BufferStopCache>>,
        mut e: impl Iterator<Item = impl Borrow<Electrification>>,
        mut lc: impl Iterator<Item = impl Borrow<LevelCrossingCache>>,
    ) -> Result<InfraCache, CacheOperationError> {
        let mut infra_cache = Self::default();
        // Track sections
        ts.try_for_each(|obj| infra_cache.add(obj.borrow()))?;
        // Signals
        s.try_for_each(|obj| infra_cache.add(obj.borrow()))?;
        // Speed sections
        ss.try_for_each(|obj| infra_cache.add(obj.borrow()))?;
        // Neutral sections
        ns.try_for_each(|obj| infra_cache.add(obj.borrow()))?;
        // Routes
        r.try_for_each(|obj| infra_cache.add(obj.borrow()))?;
        // Operational points
        op.try_for_each(|obj| infra_cache.add(obj.borrow()))?;
        // Switches
        sw.try_for_each(|obj| infra_cache.add(obj.borrow()))?;
        // Switch types
        st.try_for_each(|obj| infra_cache.add(obj.borrow()))?;
        // Detectors
        d.try_for_each(|obj| infra_cache.add(obj.borrow()))?;
        // Buffer stops
        bs.try_for_each(|obj| infra_cache.add(obj.borrow()))?;
        // Electrifications
        e.try_for_each(|obj| infra_cache.add(obj.borrow()))?;
        // Level crossings
        lc.try_for_each(|obj| infra_cache.add(obj.borrow()))?;

        // Add builtin switch nodes
        infra_cache.add::<SwitchType>(&Link.into())?;
        infra_cache.add::<SwitchType>(&PointSwitch.into())?;
        infra_cache.add::<SwitchType>(&Crossing.into())?;
        infra_cache.add::<SwitchType>(&SingleSlipSwitch.into())?;
        infra_cache.add::<SwitchType>(&DoubleSlipSwitch.into())?;

        Ok(infra_cache)
    }

    /// Given an infra id load infra cache from database
    pub async fn load(
        conn: &mut DbConnection,
        infra: &Infra,
    ) -> Result<InfraCache, CacheOperationError> {
        let infra_id = infra.id;

        let ts = sql_query(
            "SELECT
                obj_id,
                (data->'extensions'->'sncf'->>'line_code')::integer as line_code,
                (data->>'length')::float as length,
                data->>'curves' as curves,
                data->>'slopes' as slopes,
                data->>'geo' as geo
            FROM infra_object_track_section WHERE infra_id = $1",
        )
        .bind::<BigInt, _>(infra_id)
        .load::<TrackQueryable>(conn.write().await.deref_mut())
        .await?
        .into_iter()
        .map_into::<TrackSectionCache>();

        let s = sql_query(
            "SELECT obj_id, data->>'track' AS track, (data->>'position')::float AS position, data->'logical_signals' as logical_signals FROM infra_object_signal WHERE infra_id = $1")
        .bind::<BigInt, _>(infra_id)
        .load::<SignalCache>(conn.write().await.deref_mut()).await?.into_iter();

        let ss = find_all_schemas::<SpeedSection, Vec<_>>(conn, infra_id)
            .await?
            .into_iter();

        let ns = find_all_schemas::<NeutralSection, Vec<_>>(conn, infra_id)
            .await?
            .into_iter();

        let r = find_all_schemas::<_, Vec<Route>>(conn, infra_id)
            .await?
            .into_iter();

        let op = sql_query(
            "SELECT obj_id, data->>'parts' AS parts FROM infra_object_operational_point WHERE infra_id = $1")
        .bind::<BigInt, _>(infra_id)
        .load::<OperationalPointQueryable>(&mut conn.write().await).await?.into_iter().map_into::<OperationalPointCache>();

        let sw= sql_query(
            "SELECT obj_id, data->>'switch_type' AS switch_type, data->>'ports' AS ports FROM infra_object_switch WHERE infra_id = $1")
        .bind::<BigInt, _>(infra_id)
        .load::<SwitchQueryable>(&mut conn.write().await).await?.into_iter().map_into::<SwitchCache>();

        let st = find_all_schemas::<_, Vec<SwitchType>>(&mut conn.clone(), infra_id)
            .await?
            .into_iter();

        let d = sql_query(
            "SELECT obj_id, data->>'track' AS track, (data->>'position')::float AS position FROM infra_object_detector WHERE infra_id = $1")
        .bind::<BigInt, _>(infra_id)
        .load::<DetectorCache>(&mut conn.write().await).await?.into_iter();

        let bs = sql_query(
            "SELECT obj_id, data->>'track' AS track, (data->>'position')::float AS position FROM infra_object_buffer_stop WHERE infra_id = $1")
        .bind::<BigInt, _>(infra_id)
        .load::<BufferStopCache>(&mut conn.write().await).await?.into_iter();

        // Load electrification tracks references
        let e = find_all_schemas::<_, Vec<Electrification>>(conn, infra_id)
            .await?
            .into_iter();

        let lc = sql_query(
            "SELECT obj_id, data->>'parts' AS parts FROM infra_object_level_crossing WHERE infra_id = $1")
            .bind::<BigInt, _>(infra_id)
            .load::<LevelCrossingQueryable>(&mut conn.write().await).await?.into_iter().map_into::<LevelCrossingCache>();

        Self::from_objects(ts, s, ss, ns, r, op, sw, st, d, bs, e, lc)
    }

    /// This function tries to get the infra from the cache, if it fails, it loads it from the database
    /// If the infra is not found in the database, it returns `None`
    pub async fn get_or_load<'a>(
        conn: &mut DbConnection,
        infra_caches: &'a DashMap<i64, InfraCache>,
        infra: &Infra,
        valkey: &Arc<ValkeyClient>,
        app_version: Option<&str>,
    ) -> Result<Ref<'a, i64, InfraCache>, CacheOperationError> {
        Self::get_or_load_mut(conn, infra_caches, infra, valkey, app_version)
            .await
            .map(|ref_mut| ref_mut.downgrade())
    }

    pub fn get_patch_key(infra_id: i64, app_version: Option<&str>) -> String {
        let osrd_version = app_version.unwrap_or_default();
        format!("infra_patches.{osrd_version}.{infra_id}")
    }

    /// This function tries to get the infra from the cache, if it fails, it loads it from the database
    /// If the infra is not found in the database, it returns `None`
    pub async fn get_or_load_mut<'a>(
        conn: &mut DbConnection,
        infra_caches: &'a DashMap<i64, InfraCache>,
        infra: &Infra,
        valkey: &Arc<ValkeyClient>,
        app_version: Option<&str>,
    ) -> Result<RefMut<'a, i64, InfraCache>, CacheOperationError> {
        let Some(mut infra_cache) = infra_caches.get_mut(&infra.id) else {
            // Cache miss
            let infra_cache = InfraCache::load(conn, infra).await?;
            return Ok(infra_caches.entry(infra.id).insert(infra_cache));
        };

        // Cache hit and up to date
        if infra.version <= infra_cache.infra_version {
            return Ok(infra_cache);
        }

        // Cache hit but outdated, we need to update it
        let expected_patch_count: usize = (infra.version - infra_cache.infra_version)
            .try_into()
            .expect("infra.version should be greater than infra_cache_mut.infra_version");

        let mut valkey_conn = valkey.get_connection().await?;
        let cache_operations = valkey_conn
            .json_zrangebyscore(
                Self::get_patch_key(infra.id, app_version),
                infra_cache.infra_version + 1,
                infra.version,
            )
            .await?
            .flatten()
            .collect_vec();

        if cache_operations.len() != expected_patch_count {
            // Something went wrong, reload the cache from the database
            *infra_cache = InfraCache::load(conn, infra).await?;
            return Ok(infra_cache);
        }

        infra_cache.apply_operations(&cache_operations)?;
        infra_cache.infra_version = infra.version;
        Ok(infra_cache)
    }

    /// Get all track sections references of a given track and type
    /// If the track is not found, it returns an empty vector
    pub fn get_track_refs_type(&self, track_id: &String, obj_type: ObjectType) -> Vec<&ObjectRef> {
        self.track_sections_refs
            .get(track_id)
            .map(|set| {
                set.iter()
                    .filter(|obj_ref| obj_ref.obj_type == obj_type)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Apply delete operation to the infra cache
    pub fn apply_delete(&mut self, object_ref: &ObjectRef) -> Result<(), CacheOperationError> {
        let obj_cache = self.objects[object_ref.obj_type]
            .remove(&object_ref.obj_id)
            .ok_or_else(|| CacheOperationError::ObjectNotFound {
                obj_type: object_ref.obj_type.to_string(),
                obj_id: object_ref.obj_id.clone(),
            })?;

        for track_id in obj_cache.get_track_referenced_id() {
            self.track_sections_refs
                .get_mut(track_id)
                .ok_or_else(|| CacheOperationError::ObjectNotFound {
                    obj_type: object_ref.obj_type.to_string(),
                    obj_id: object_ref.obj_id.clone(),
                })?
                .remove(object_ref);
        }
        Ok(())
    }

    /// Apply update operation to the infra cache
    fn apply_update(&mut self, object_cache: &ObjectCache) -> Result<(), CacheOperationError> {
        self.apply_delete(&object_cache.get_ref())?;
        self.apply_create(object_cache)?;
        Ok(())
    }

    /// Apply create operation to the infra cache
    fn apply_create(&mut self, object_cache: &ObjectCache) -> Result<(), CacheOperationError> {
        match object_cache {
            ObjectCache::TrackSection(track_section) => {
                self.add::<TrackSectionCache>(track_section)?;
            }
            ObjectCache::Signal(signal) => self.add::<SignalCache>(signal)?,
            ObjectCache::SpeedSection(speed_section) => self.add(speed_section)?,
            ObjectCache::Switch(switch) => self.add::<SwitchCache>(switch)?,
            ObjectCache::SwitchType(switch_type) => self.add::<SwitchType>(switch_type)?,
            ObjectCache::Detector(detector) => self.add::<DetectorCache>(detector)?,
            ObjectCache::BufferStop(buffer_stop) => self.add::<BufferStopCache>(buffer_stop)?,
            ObjectCache::Route(route) => self.add::<Route>(route)?,
            ObjectCache::OperationalPoint(operational_point) => {
                self.add::<OperationalPointCache>(operational_point)?;
            }
            ObjectCache::Electrification(electrification) => {
                self.add::<Electrification>(electrification)?
            }
            ObjectCache::NeutralSection(neutral_section) => {
                self.add::<NeutralSection>(neutral_section)?
            }
            ObjectCache::LevelCrossing(level_crossing) => {
                self.add::<LevelCrossingCache>(level_crossing)?
            }
        }
        Ok(())
    }

    /// Apply an operation to the infra cache
    pub fn apply_operations(
        &mut self,
        operations: &[CacheOperation],
    ) -> Result<(), CacheOperationError> {
        for op_res in operations {
            match op_res {
                CacheOperation::Delete(obj_ref) => self.apply_delete(obj_ref)?,
                CacheOperation::Update(object_cache) => self.apply_update(object_cache)?,
                CacheOperation::Create(object_cache) => self.apply_create(object_cache)?,
            }
        }
        Ok(())
    }

    pub fn get_track_section(
        &self,
        track_section_id: &str,
    ) -> Result<&TrackSectionCache, CacheOperationError> {
        Ok(self
            .track_sections()
            .get(track_section_id)
            .ok_or_else(|| CacheOperationError::ObjectNotFound {
                obj_type: ObjectType::TrackSection.to_string(),
                obj_id: track_section_id.to_string(),
            })?
            .unwrap_track_section())
    }

    pub fn get_signal(&self, signal_id: &str) -> Result<&SignalCache, CacheOperationError> {
        Ok(self
            .signals()
            .get(signal_id)
            .ok_or_else(|| CacheOperationError::ObjectNotFound {
                obj_type: ObjectType::Signal.to_string(),
                obj_id: signal_id.to_string(),
            })?
            .unwrap_signal())
    }

    pub fn get_speed_section(
        &self,
        speed_section_id: &str,
    ) -> Result<&SpeedSection, CacheOperationError> {
        Ok(self
            .speed_sections()
            .get(speed_section_id)
            .ok_or_else(|| CacheOperationError::ObjectNotFound {
                obj_type: ObjectType::SpeedSection.to_string(),
                obj_id: speed_section_id.to_string(),
            })?
            .unwrap_speed_section())
    }

    pub fn get_neutral_section(
        &self,
        neutral_section_id: &str,
    ) -> Result<&NeutralSection, CacheOperationError> {
        Ok(self
            .neutral_sections()
            .get(neutral_section_id)
            .ok_or_else(|| CacheOperationError::ObjectNotFound {
                obj_type: ObjectType::NeutralSection.to_string(),
                obj_id: neutral_section_id.to_string(),
            })?
            .unwrap_neutral_section())
    }

    pub fn get_detector(&self, detector_id: &str) -> Result<&DetectorCache, CacheOperationError> {
        Ok(self
            .detectors()
            .get(detector_id)
            .ok_or_else(|| CacheOperationError::ObjectNotFound {
                obj_type: ObjectType::Detector.to_string(),
                obj_id: detector_id.to_string(),
            })?
            .unwrap_detector())
    }

    pub fn get_switch(&self, switch_id: &str) -> Result<&SwitchCache, CacheOperationError> {
        Ok(self
            .switches()
            .get(switch_id)
            .ok_or_else(|| CacheOperationError::ObjectNotFound {
                obj_type: ObjectType::Switch.to_string(),
                obj_id: switch_id.to_string(),
            })?
            .unwrap_switch())
    }

    pub fn get_switch_type(
        &self,
        switch_type_id: &str,
    ) -> Result<&SwitchType, CacheOperationError> {
        Ok(self
            .switch_types()
            .get(switch_type_id)
            .ok_or_else(|| CacheOperationError::ObjectNotFound {
                obj_type: ObjectType::SwitchType.to_string(),
                obj_id: switch_type_id.to_string(),
            })?
            .unwrap_switch_type())
    }

    pub fn get_buffer_stop(
        &self,
        buffer_stop_id: &str,
    ) -> Result<&BufferStopCache, CacheOperationError> {
        Ok(self
            .buffer_stops()
            .get(buffer_stop_id)
            .ok_or_else(|| CacheOperationError::ObjectNotFound {
                obj_type: ObjectType::BufferStop.to_string(),
                obj_id: buffer_stop_id.to_string(),
            })?
            .unwrap_buffer_stop())
    }

    pub fn get_route(&self, route_id: &str) -> Result<&Route, CacheOperationError> {
        Ok(self
            .routes()
            .get(route_id)
            .ok_or_else(|| CacheOperationError::ObjectNotFound {
                obj_type: ObjectType::Route.to_string(),
                obj_id: route_id.to_string(),
            })?
            .unwrap_route())
    }

    pub fn get_operational_point(
        &self,
        operational_point_id: &str,
    ) -> Result<&OperationalPointCache, CacheOperationError> {
        Ok(self
            .operational_points()
            .get(operational_point_id)
            .ok_or_else(|| CacheOperationError::ObjectNotFound {
                obj_type: ObjectType::OperationalPoint.to_string(),
                obj_id: operational_point_id.to_string(),
            })?
            .unwrap_operational_point())
    }

    pub fn get_electrification(
        &self,
        electrification_id: &str,
    ) -> Result<&Electrification, CacheOperationError> {
        Ok(self
            .electrifications()
            .get(electrification_id)
            .ok_or_else(|| CacheOperationError::ObjectNotFound {
                obj_type: ObjectType::Electrification.to_string(),
                obj_id: electrification_id.to_string(),
            })?
            .unwrap_electrification())
    }

    /// Return the track and position of a waypoint
    fn get_waypoint_location(&self, waypoint: &Waypoint) -> Option<(&String, f64)> {
        if waypoint.is_detector() {
            let detector = self.detectors().get(waypoint.get_id())?;
            let detector = detector.unwrap_detector();
            Some((&detector.track, detector.position))
        } else {
            let bs = self.buffer_stops().get(waypoint.get_id())?;
            let bs = bs.unwrap_buffer_stop();
            Some((&bs.track, bs.position))
        }
    }

    pub fn get_level_crossing(
        &self,
        level_crossing_id: &str,
    ) -> Result<&LevelCrossingCache, CacheOperationError> {
        Ok(self
            .level_crossings()
            .get(level_crossing_id)
            .ok_or_else(|| CacheOperationError::ObjectNotFound {
                obj_type: ObjectType::LevelCrossing.to_string(),
                obj_id: level_crossing_id.to_string(),
            })?
            .unwrap_level_crossing())
    }

    /// Compute the track ranges through which the route passes.
    /// If the path cannot be computed (e.g. invalid topology), returns None.
    /// Route = start_waypoint + end_waypoint
    /// Waypoint = BufferStop || Detector
    pub fn compute_track_ranges_on_route(&self, route: &Route, graph: &Graph) -> Option<RoutePath> {
        // Check if entry and exit points are the same
        if route.entry_point == route.exit_point {
            return None;
        }

        let mut cur_dir = route.entry_point_direction;
        let (cur_track, mut cur_offset) = self.get_waypoint_location(&route.entry_point)?;
        let (exit_track, exit_offset) = self.get_waypoint_location(&route.exit_point)?;

        // Check that the track exists
        let mut cur_track = self.track_sections().get(cur_track)?.unwrap_track_section();

        // Save track ranges and used switches
        let mut track_ranges = vec![];
        let mut used_switches = vec![];

        // Check path validity
        loop {
            let cur_track_id = cur_track.get_id();

            // Add track range
            let end_offset = if cur_track_id == exit_track {
                exit_offset
            } else if cur_dir == Direction::StartToStop {
                cur_track.length
            } else {
                0.
            };
            let dir_track_range = DirectionalTrackRange::new(
                cur_track_id.clone(),
                cur_offset.min(end_offset),
                cur_offset.max(end_offset),
                cur_dir,
            );
            track_ranges.push(dir_track_range);

            // Search for the exit_point
            if cur_track_id == exit_track {
                if (cur_dir == Direction::StartToStop && cur_offset > exit_offset)
                    || (cur_dir == Direction::StopToStart && cur_offset < exit_offset)
                {
                    return None;
                }
                break;
            }

            // Search for the next track section
            let endpoint = TrackEndpoint::from_track_and_direction(cur_track_id, cur_dir);
            // No neighbor found
            if !graph.has_neighbor(&endpoint) {
                return None;
            }

            let switch = graph.get_switch(&endpoint)?;
            let switch_id = switch.get_id();
            let switch_type = self.get_switch_type(&switch.switch_type).ok()?;
            let group = if switch_type.groups.len() == 1 {
                // Check if switch has one group
                switch_type.groups.keys().next()?
            } else {
                // Check we found the switch in the route
                route.switches_directions.get(&switch_id.clone().into())?
            };
            used_switches.push(SwitchDirection {
                switch_id: switch_id.clone().into(),
                group_id: group.clone(),
            });
            let next_endpoint = graph.get_neighbor(&endpoint, group)?;

            // Update current track section, offset and direction
            cur_track = self
                .track_sections()
                .get(&next_endpoint.track.0)?
                .unwrap_track_section();
            (cur_dir, cur_offset) = match next_endpoint.endpoint {
                Endpoint::Begin => (Direction::StartToStop, 0.),
                Endpoint::End => (Direction::StopToStart, cur_track.length),
            };
        }
        Some(RoutePath {
            track_ranges,
            switches_directions: used_switches,
        })
    }
}

#[derive(Debug, Error)]
pub enum CacheOperationError {
    #[error("{obj_type} '{obj_id}', could not be found everywhere in the infrastructure cache")]
    ObjectNotFound { obj_type: String, obj_id: String },
    #[error("{obj_type} '{obj_id}', a duplicate already exists")]
    DuplicateIdsProvided { obj_type: String, obj_id: String },
    #[error(transparent)]
    DatabaseError(#[from] models::Error),
    #[error(transparent)]
    ValkeyPoolError(#[from] deadpool_redis::PoolError),
    #[error(transparent)]
    ValkeyError(#[from] cache::RedisError),
}

#[cfg(test)]
impl PartialEq for CacheOperationError {
    fn eq(&self, other: &Self) -> bool {
        // Good enough for tests
        self.to_string() == other.to_string()
    }
}

impl From<diesel::result::Error> for CacheOperationError {
    fn from(err: diesel::result::Error) -> Self {
        Self::DatabaseError(models::Error::from(err))
    }
}

impl From<database::DatabaseError> for CacheOperationError {
    fn from(err: database::DatabaseError) -> Self {
        Self::DatabaseError(models::Error::from(err))
    }
}

impl From<&RailJson> for InfraCache {
    fn from(railjson: &RailJson) -> Self {
        Self::from_objects(
            railjson
                .track_sections
                .iter()
                .cloned()
                .map_into::<TrackSectionCache>(),
            railjson.signals.iter().cloned().map_into::<SignalCache>(),
            railjson.speed_sections.iter(),
            railjson.neutral_sections.iter(),
            railjson.routes.iter(),
            railjson
                .operational_points
                .iter()
                .cloned()
                .map_into::<OperationalPointCache>(),
            railjson.switches.iter().cloned().map_into::<SwitchCache>(),
            railjson.extended_switch_types.iter(),
            railjson
                .detectors
                .iter()
                .cloned()
                .map_into::<DetectorCache>(),
            railjson
                .buffer_stops
                .iter()
                .cloned()
                .map_into::<BufferStopCache>(),
            railjson.electrifications.iter(),
            // TODO: implement real logic
            std::iter::empty::<LevelCrossingCache>(),
        )
        .expect("Failed to create InfraCache from RailJson")
    }
}

#[cfg(test)]
pub mod tests {
    use pretty_assertions::assert_eq;
    use std::collections::HashMap;
    use std::sync::Arc;

    use database::DbConnection;
    use database::DbConnectionPool;
    use models::Infra;
    use models::prelude::*;
    use schemas::infra::ApplicableDirections;
    use schemas::infra::ApplicableDirectionsTrackRange;
    use schemas::infra::BufferStop;
    use schemas::infra::Detector;
    use schemas::infra::Direction;
    use schemas::infra::Electrification;
    use schemas::infra::Endpoint;
    use schemas::infra::InfraObject;
    use schemas::infra::LevelCrossing;
    use schemas::infra::OperationalPoint;
    use schemas::infra::Route;
    use schemas::infra::Signal;
    use schemas::infra::SpeedSection;
    use schemas::infra::Switch;
    use schemas::infra::SwitchPortConnection;
    use schemas::infra::SwitchType;
    use schemas::infra::TrackEndpoint;
    use schemas::infra::TrackSection;
    use schemas::infra::Waypoint;
    use schemas::primitives::BoundingBox;
    use schemas::primitives::Identifier;
    use schemas::primitives::NonBlankString;
    use schemas::primitives::OSRDIdentified as _;
    use schemas::primitives::OSRDObject;

    use super::InfraCache;
    use super::LevelCrossingCache;
    use super::OperationalPointCache;
    use super::SwitchCache;
    use super::object_cache::BufferStopCache;
    use super::object_cache::DetectorCache;
    use super::object_cache::LevelCrossingPartCache;
    use super::object_cache::OperationalPointPartCache;
    use super::object_cache::SignalCache;
    use super::object_cache::TrackSectionCache;
    use super::operation::create::apply_create_operation;

    async fn create_empty_infra(conn: &mut DbConnection) -> Infra {
        Infra::changeset()
            .name("empty_infra".to_owned())
            .last_railjson_version()
            .create(conn)
            .await
            .expect("Failed to create empty infra")
    }

    async fn create_infra_object<T>(
        conn: &mut DbConnection,
        infra_id: i64,
        object: T,
    ) -> InfraObject
    where
        T: Into<InfraObject> + OSRDObject,
    {
        let object_type = object.get_type();
        let railjson_object: InfraObject = object.into();
        let result = apply_create_operation(&railjson_object, infra_id, conn).await;
        assert!(result.is_ok(), "Failed to create a {object_type}");
        railjson_object
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn load_infra_cache() {
        let db_pool = DbConnectionPool::for_tests();
        let infra = create_empty_infra(&mut db_pool.get_ok()).await;
        let infra_caches = dashmap::DashMap::new();
        let valkey_client = Arc::new(cache::Client::new(
            cache::Config::NoCache,
            "INFRA_CACHE_TEST",
        ));
        InfraCache::get_or_load(
            &mut db_pool.get_ok(),
            &infra_caches,
            &infra,
            &valkey_client,
            None,
        )
        .await
        .unwrap();
        assert_eq!(infra_caches.len(), 1);
        InfraCache::get_or_load(
            &mut db_pool.get_ok(),
            &infra_caches,
            &infra,
            &valkey_client,
            None,
        )
        .await
        .unwrap();
        assert_eq!(infra_caches.len(), 1);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn load_infra_cache_mut() {
        let db_pool = DbConnectionPool::for_tests();
        let infra = create_empty_infra(&mut db_pool.get_ok()).await;
        let infra_caches = dashmap::DashMap::new();
        let valkey_client = Arc::new(cache::Client::new(
            cache::Config::NoCache,
            "INFRA_CACHE_TEST",
        ));
        InfraCache::get_or_load_mut(
            &mut db_pool.get_ok(),
            &infra_caches,
            &infra,
            &valkey_client,
            None,
        )
        .await
        .unwrap();
        assert_eq!(infra_caches.len(), 1);
        InfraCache::get_or_load_mut(
            &mut db_pool.get_ok(),
            &infra_caches,
            &infra,
            &valkey_client,
            None,
        )
        .await
        .unwrap();
        assert_eq!(infra_caches.len(), 1);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn load_track_section() {
        let db_pool = DbConnectionPool::for_tests();
        let infra = create_empty_infra(&mut db_pool.get_ok()).await;
        let track =
            create_infra_object(&mut db_pool.get_ok(), infra.id, TrackSection::default()).await;
        let infra_cache = InfraCache::load(&mut db_pool.get_ok(), &infra)
            .await
            .unwrap();

        assert_eq!(infra_cache.track_sections().len(), 1);
        assert!(infra_cache.track_sections().contains_key(track.get_id()));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn load_signal() {
        let db_pool = DbConnectionPool::for_tests();
        let infra = create_empty_infra(&mut db_pool.get_ok()).await;
        let signal = create_infra_object(&mut db_pool.get_ok(), infra.id, Signal::default()).await;
        let infra_cache = InfraCache::load(&mut db_pool.get_ok(), &infra)
            .await
            .unwrap();

        assert!(infra_cache.signals().contains_key(signal.get_id()));
        let refs = infra_cache.track_sections_refs;
        assert_eq!(refs["InvalidRef"].len(), 1);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn load_speed_section() {
        let db_pool = DbConnectionPool::for_tests();
        let infra = create_empty_infra(&mut db_pool.get_ok()).await;
        let speed = create_infra_object(
            &mut db_pool.get_ok(),
            infra.id,
            SpeedSection {
                track_ranges: vec![Default::default()],
                ..Default::default()
            },
        )
        .await;
        let infra_cache = InfraCache::load(&mut db_pool.get_ok(), &infra)
            .await
            .unwrap();

        assert!(infra_cache.speed_sections().contains_key(speed.get_id()));
        let refs = infra_cache.track_sections_refs;
        assert_eq!(refs["InvalidRef"].len(), 1);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn load_route() {
        let db_pool = DbConnectionPool::for_tests();
        let infra = create_empty_infra(&mut db_pool.get_ok()).await;
        let route = create_infra_object(&mut db_pool.get_ok(), infra.id, Route::default()).await;
        let infra_cache = InfraCache::load(&mut db_pool.get_ok(), &infra)
            .await
            .unwrap();

        assert!(infra_cache.routes().contains_key(route.get_id()));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn load_operational_point() {
        let db_pool = DbConnectionPool::for_tests();
        let infra = create_empty_infra(&mut db_pool.get_ok()).await;
        let op = create_infra_object(
            &mut db_pool.get_ok(),
            infra.id,
            OperationalPoint {
                parts: vec![Default::default()],
                ..Default::default()
            },
        )
        .await;

        let infra_cache = InfraCache::load(&mut db_pool.get_ok(), &infra)
            .await
            .unwrap();

        assert!(infra_cache.operational_points().contains_key(op.get_id()));
        let refs = infra_cache.track_sections_refs;
        assert_eq!(refs["InvalidRef"].len(), 1);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn load_switch() {
        let db_pool = DbConnectionPool::for_tests();
        let infra = create_empty_infra(&mut db_pool.get_ok()).await;
        let switch = create_infra_object(
            &mut db_pool.get_ok(),
            infra.id,
            Switch {
                ports: HashMap::from([("port".into(), Default::default())]),
                ..Default::default()
            },
        )
        .await;
        let infra_cache = InfraCache::load(&mut db_pool.get_ok(), &infra)
            .await
            .unwrap();

        assert!(infra_cache.switches().contains_key(switch.get_id()));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn load_switch_type() {
        let db_pool = DbConnectionPool::for_tests();
        let infra = create_empty_infra(&mut db_pool.get_ok()).await;
        let s_type =
            create_infra_object(&mut db_pool.get_ok(), infra.id, SwitchType::default()).await;
        let infra_cache = InfraCache::load(&mut db_pool.get_ok(), &infra)
            .await
            .unwrap();

        assert!(infra_cache.switch_types().contains_key(s_type.get_id()));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn load_detector() {
        let db_pool = DbConnectionPool::for_tests();
        let infra = create_empty_infra(&mut db_pool.get_ok()).await;
        let detector =
            create_infra_object(&mut db_pool.get_ok(), infra.id, Detector::default()).await;
        let infra_cache = InfraCache::load(&mut db_pool.get_ok(), &infra)
            .await
            .unwrap();

        assert!(infra_cache.detectors().contains_key(detector.get_id()));
        let refs = infra_cache.track_sections_refs;
        assert_eq!(refs["InvalidRef"].len(), 1);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn load_buffer_stop() {
        let db_pool = DbConnectionPool::for_tests();
        let infra = create_empty_infra(&mut db_pool.get_ok()).await;
        let bs = create_infra_object(&mut db_pool.get_ok(), infra.id, BufferStop::default()).await;
        let infra_cache = InfraCache::load(&mut db_pool.get_ok(), &infra)
            .await
            .unwrap();

        assert!(infra_cache.buffer_stops().contains_key(bs.get_id()));
        let refs = infra_cache.track_sections_refs;
        assert_eq!(refs["InvalidRef"].len(), 1);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn load_electrification() {
        let db_pool = DbConnectionPool::for_tests();
        let infra = create_empty_infra(&mut db_pool.get_ok()).await;
        let electrification = create_infra_object(
            &mut db_pool.get_ok(),
            infra.id,
            Electrification {
                track_ranges: vec![Default::default()],
                ..Default::default()
            },
        )
        .await;

        let infra_cache = InfraCache::load(&mut db_pool.get_ok(), &infra)
            .await
            .unwrap();

        assert!(
            infra_cache
                .electrifications()
                .contains_key(electrification.get_id())
        );
        let refs = infra_cache.track_sections_refs;
        assert_eq!(refs["InvalidRef"].len(), 1);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn load_level_crossing() {
        let db_pool = DbConnectionPool::for_tests();
        let infra = create_empty_infra(&mut db_pool.get_ok()).await;
        let lc = create_infra_object(
            &mut db_pool.get_ok(),
            infra.id,
            LevelCrossing {
                parts: vec![Default::default()],
                ..Default::default()
            },
        )
        .await;

        let infra_cache = InfraCache::load(&mut db_pool.get_ok(), &infra)
            .await
            .unwrap();

        assert!(infra_cache.level_crossings().contains_key(lc.get_id()));
        let refs = infra_cache.track_sections_refs;
        assert_eq!(refs["InvalidRef"].len(), 1);
    }

    pub fn create_track_section_cache<T: AsRef<str>>(obj_id: T, length: f64) -> TrackSectionCache {
        TrackSectionCache {
            obj_id: obj_id.as_ref().into(),
            length,
            line_code: None,
            bbox_geo: BoundingBox::default(),
            ..Default::default()
        }
    }

    pub fn create_track_endpoint<T: AsRef<str>>(endpoint: Endpoint, obj_id: T) -> TrackEndpoint {
        TrackEndpoint {
            endpoint,
            track: obj_id.as_ref().into(),
        }
    }

    pub fn create_signal_cache<T: AsRef<str>>(obj_id: T, track: T, position: f64) -> SignalCache {
        SignalCache {
            obj_id: obj_id.as_ref().into(),
            track: track.as_ref().into(),
            position,
            logical_signals: Default::default(),
        }
    }

    pub fn create_detector_cache<T: AsRef<str>>(
        obj_id: T,
        track: T,
        position: f64,
    ) -> DetectorCache {
        DetectorCache {
            obj_id: obj_id.as_ref().into(),
            track: track.as_ref().into(),
            position,
        }
    }

    pub fn create_buffer_stop_cache<T: AsRef<str>>(
        obj_id: T,
        track: T,
        position: f64,
    ) -> BufferStopCache {
        BufferStopCache {
            obj_id: obj_id.as_ref().into(),
            track: track.as_ref().into(),
            position,
        }
    }

    pub fn create_operational_point_cache<T: AsRef<str>>(
        obj_id: T,
        track: T,
        position: f64,
    ) -> OperationalPointCache {
        OperationalPointCache {
            obj_id: obj_id.as_ref().into(),
            parts: vec![OperationalPointPartCache {
                track: track.as_ref().into(),
                position,
            }],
        }
    }

    pub fn create_speed_section_cache<T: AsRef<str>>(
        id: T,
        range_list: Vec<(T, f64, f64)>,
    ) -> SpeedSection {
        let mut track_ranges = vec![];
        for (obj_id, begin, end) in range_list {
            track_ranges.push(ApplicableDirectionsTrackRange::new(
                obj_id,
                begin,
                end,
                ApplicableDirections::Both,
            ));
        }
        SpeedSection {
            id: id.as_ref().into(),
            speed_limit: None,
            speed_limit_by_tag: HashMap::default(),
            track_ranges,
            ..Default::default()
        }
    }

    pub fn create_electrification_cache<T: AsRef<str>>(
        id: T,
        range_list: Vec<(T, f64, f64)>,
    ) -> Electrification {
        let mut track_ranges = vec![];
        for (obj_id, begin, end) in range_list {
            track_ranges.push(ApplicableDirectionsTrackRange::new(
                obj_id,
                begin,
                end,
                ApplicableDirections::Both,
            ));
        }
        Electrification {
            id: id.as_ref().into(),
            voltage: NonBlankString("1500V".to_string()),
            track_ranges,
            extras: HashMap::default(),
        }
    }

    pub fn create_route_cache<T: AsRef<str>>(
        id: T,
        entry_point: Waypoint,
        entry_point_direction: Direction,
        exit_point: Waypoint,
        release_detectors: Vec<Identifier>,
        switches_directions: HashMap<Identifier, Identifier>,
    ) -> Route {
        Route {
            id: id.as_ref().into(),
            entry_point,
            entry_point_direction,
            exit_point,
            release_detectors,
            switches_directions,
            extras: HashMap::default(),
        }
    }

    pub fn create_switch_connection<T: AsRef<str>>(src: T, dst: T) -> SwitchPortConnection {
        SwitchPortConnection {
            src: src.as_ref().into(),
            dst: dst.as_ref().into(),
        }
    }

    pub fn create_switch_type_cache<T: AsRef<str>>(
        id: T,
        ports: Vec<Identifier>,
        groups: HashMap<Identifier, Vec<SwitchPortConnection>>,
    ) -> SwitchType {
        SwitchType {
            id: id.as_ref().into(),
            ports,
            groups,
            extras: HashMap::default(),
        }
    }

    pub fn create_switch_cache_point(
        obj_id: String,
        base: (&str, TrackEndpoint),
        left: (&str, TrackEndpoint),
        right: (&str, TrackEndpoint),
        switch_type: String,
    ) -> SwitchCache {
        let ports_list = [base, left, right];
        let ports: HashMap<String, TrackEndpoint> =
            ports_list.into_iter().map(|(s, t)| (s.into(), t)).collect();
        SwitchCache {
            obj_id,
            switch_type,
            ports,
        }
    }

    pub fn create_switch_cache_link(
        obj_id: String,
        source: (&str, TrackEndpoint),
        destination: (&str, TrackEndpoint),
        switch_type: String,
    ) -> SwitchCache {
        let ports_list = [source, destination];
        let ports: HashMap<String, TrackEndpoint> =
            ports_list.into_iter().map(|(s, t)| (s.into(), t)).collect();
        SwitchCache {
            obj_id,
            switch_type,
            ports,
        }
    }

    pub fn create_level_crossing_cache<T: AsRef<str>>(
        obj_id: T,
        track: T,
        position: f64,
    ) -> LevelCrossingCache {
        LevelCrossingCache {
            obj_id: obj_id.as_ref().into(),
            parts: vec![LevelCrossingPartCache {
                track: track.as_ref().into(),
                position,
            }],
        }
    }

    ///                    -------| C
    ///              D1   /
    /// |--------+---*---
    ///     A        B    \
    ///                    -------| D
    ///
    /// No speed section
    /// No signal
    /// No operational point
    /// No electrification
    ///
    pub fn create_small_infra_cache() -> InfraCache {
        let mut infra_cache = InfraCache::default();

        for id in 'A'..='D' {
            infra_cache
                .add(&create_track_section_cache(id.to_string(), 500.))
                .unwrap();
        }

        infra_cache
            .add(&create_detector_cache("D1", "B", 250.))
            .unwrap();

        infra_cache
            .add(&create_buffer_stop_cache("BF1", "A", 20.))
            .unwrap();
        infra_cache
            .add(&create_buffer_stop_cache("BF2", "C", 480.))
            .unwrap();
        infra_cache
            .add(&create_buffer_stop_cache("BF3", "D", 480.))
            .unwrap();

        infra_cache
            .add(&create_route_cache(
                "R1",
                Waypoint::new_buffer_stop("BF1"),
                Direction::StartToStop,
                Waypoint::new_detector("D1"),
                vec![],
                [("link".into(), "LINK".into())].into(),
            ))
            .unwrap();
        infra_cache
            .add(&create_route_cache(
                "R2",
                Waypoint::new_detector("D1"),
                Direction::StartToStop,
                Waypoint::new_buffer_stop("BF2"),
                vec![],
                [("switch".into(), "A_B1".into())].into(),
            ))
            .unwrap();
        infra_cache
            .add(&create_route_cache(
                "R3",
                Waypoint::new_detector("D1"),
                Direction::StartToStop,
                Waypoint::new_buffer_stop("BF3"),
                vec![],
                [("switch".into(), "A_B2".into())].into(),
            ))
            .unwrap();

        infra_cache
            .add(&create_switch_type_cache(
                "link",
                vec!["A".into(), "B".into()],
                HashMap::from([("LINK".into(), vec![create_switch_connection("A", "B")])]),
            ))
            .unwrap();

        let link = create_switch_cache_link(
            "link".into(),
            ("A", create_track_endpoint(Endpoint::End, "A")),
            ("B", create_track_endpoint(Endpoint::Begin, "B")),
            "link".into(),
        );
        infra_cache.add(&link).unwrap();

        infra_cache
            .add(&create_switch_type_cache(
                "point_switch",
                vec!["A".into(), "B1".into(), "B2".into()],
                HashMap::from([
                    ("A_B1".into(), vec![create_switch_connection("A", "B1")]),
                    ("A_B2".into(), vec![create_switch_connection("A", "B2")]),
                ]),
            ))
            .unwrap();

        let switch = create_switch_cache_point(
            "switch".into(),
            ("A", create_track_endpoint(Endpoint::End, "B")),
            ("B1", create_track_endpoint(Endpoint::Begin, "C")),
            ("B2", create_track_endpoint(Endpoint::Begin, "D")),
            "point_switch".into(),
        );
        infra_cache.add(&switch).unwrap();

        infra_cache
    }

    mod getters {
        use std::collections::HashMap;

        use super::create_track_section_cache;
        use crate::infra_cache::CacheOperationError;
        use crate::infra_cache::InfraCache;
        use crate::infra_cache::tests::create_buffer_stop_cache;
        use crate::infra_cache::tests::create_detector_cache;
        use crate::infra_cache::tests::create_electrification_cache;
        use crate::infra_cache::tests::create_level_crossing_cache;
        use crate::infra_cache::tests::create_operational_point_cache;
        use crate::infra_cache::tests::create_route_cache;
        use crate::infra_cache::tests::create_signal_cache;
        use crate::infra_cache::tests::create_speed_section_cache;
        use crate::infra_cache::tests::create_switch_cache_point;
        use crate::infra_cache::tests::create_switch_type_cache;
        use schemas::infra::Direction::StartToStop;
        use schemas::infra::TrackEndpoint;
        use schemas::infra::Waypoint::BufferStop;
        use schemas::primitives::Identifier;
        use schemas::primitives::ObjectType;

        #[test]
        fn track_section() {
            const ID: &str = "track_section_id";

            let mut infra_cache = InfraCache::default();

            assert_eq!(
                infra_cache.get_track_section(ID).unwrap_err(),
                CacheOperationError::ObjectNotFound {
                    obj_type: ObjectType::TrackSection.to_string(),
                    obj_id: ID.to_string()
                }
            );
            let track_section = create_track_section_cache(ID, 100.0);
            infra_cache.add(&track_section).unwrap();
            assert_eq!(infra_cache.get_track_section(ID).unwrap(), &track_section);
        }

        #[test]
        fn signal() {
            const ID: &str = "signal_id";

            let mut infra_cache = InfraCache::default();

            assert_eq!(
                infra_cache.get_signal(ID).unwrap_err(),
                CacheOperationError::ObjectNotFound {
                    obj_type: ObjectType::Signal.to_string(),
                    obj_id: ID.to_string()
                }
            );
            let signal = create_signal_cache(ID, "track_section_id", 0.0);
            infra_cache.add(&signal).unwrap();
            assert_eq!(infra_cache.get_signal(ID).unwrap(), &signal);
        }

        #[test]
        fn speed_section() {
            const ID: &str = "speed_section_id";

            let mut infra_cache = InfraCache::default();

            assert_eq!(
                infra_cache.get_speed_section(ID).unwrap_err(),
                CacheOperationError::ObjectNotFound {
                    obj_type: ObjectType::SpeedSection.to_string(),
                    obj_id: ID.to_string()
                }
            );
            let speed_section =
                create_speed_section_cache(ID, vec![("track_section_id", 0.0, 100.0)]);
            infra_cache.add(&speed_section).unwrap();
            assert_eq!(infra_cache.get_speed_section(ID).unwrap(), &speed_section);
        }

        #[test]
        fn detector() {
            const ID: &str = "detector_id";

            let mut infra_cache = InfraCache::default();

            assert_eq!(
                infra_cache.get_detector(ID).unwrap_err(),
                CacheOperationError::ObjectNotFound {
                    obj_type: ObjectType::Detector.to_string(),
                    obj_id: ID.to_string()
                }
            );
            let detector = create_detector_cache(ID, "track_section_id", 0.0);
            infra_cache.add(&detector).unwrap();
            assert_eq!(infra_cache.get_detector(ID).unwrap(), &detector);
        }

        #[test]
        fn switch() {
            const ID: &str = "switch_id";

            let mut infra_cache = InfraCache::default();

            assert_eq!(
                infra_cache.get_switch(ID).unwrap_err(),
                CacheOperationError::ObjectNotFound {
                    obj_type: ObjectType::Switch.to_string(),
                    obj_id: ID.to_string()
                }
            );
            let switch = create_switch_cache_point(
                ID.to_string(),
                ("track_section_1_id", TrackEndpoint::default()),
                ("track_section_2_id", TrackEndpoint::default()),
                ("track_section_3_id", TrackEndpoint::default()),
                "switch_type_id".to_string(),
            );

            infra_cache.add(&switch).unwrap();
            assert_eq!(infra_cache.get_switch(ID).unwrap(), &switch);
        }

        #[test]
        fn switch_type() {
            const ID: &str = "switch_type_id";

            let mut infra_cache = InfraCache::default();

            assert_eq!(
                infra_cache.get_switch_type(ID).unwrap_err(),
                CacheOperationError::ObjectNotFound {
                    obj_type: ObjectType::SwitchType.to_string(),
                    obj_id: ID.to_string()
                }
            );
            let switch_type = create_switch_type_cache(ID, vec![], HashMap::default());
            infra_cache.add(&switch_type).unwrap();
            assert_eq!(infra_cache.get_switch_type(ID).unwrap(), &switch_type);
        }

        #[test]
        fn buffer_stop() {
            const ID: &str = "buffer_stop_id";

            let mut infra_cache = InfraCache::default();

            assert_eq!(
                infra_cache.get_buffer_stop(ID).unwrap_err(),
                CacheOperationError::ObjectNotFound {
                    obj_type: ObjectType::BufferStop.to_string(),
                    obj_id: ID.to_string()
                }
            );
            let buffer_stop = create_buffer_stop_cache(ID, "track_section_id", 0.0);

            infra_cache.add(&buffer_stop).unwrap();
            assert_eq!(infra_cache.get_buffer_stop(ID).unwrap(), &buffer_stop);
        }

        #[test]
        fn route() {
            const ID: &str = "route_id";

            let mut infra_cache = InfraCache::default();

            assert_eq!(
                infra_cache.get_route(ID).unwrap_err(),
                CacheOperationError::ObjectNotFound {
                    obj_type: ObjectType::Route.to_string(),
                    obj_id: ID.to_string()
                }
            );
            let route = create_route_cache(
                ID,
                BufferStop {
                    id: Identifier::from("buffer_stop_start_id"),
                },
                StartToStop,
                BufferStop {
                    id: Identifier::from("buffer_stop_end_id"),
                },
                vec![],
                HashMap::default(),
            );

            infra_cache.add(&route).unwrap();
            assert_eq!(infra_cache.get_route(ID).unwrap(), &route);
        }

        #[test]
        fn operational_point() {
            const ID: &str = "operational_point_id";

            let mut infra_cache = InfraCache::default();

            assert_eq!(
                infra_cache.get_operational_point(ID).unwrap_err(),
                CacheOperationError::ObjectNotFound {
                    obj_type: ObjectType::OperationalPoint.to_string(),
                    obj_id: ID.to_string()
                }
            );
            let operational_point = create_operational_point_cache(ID, "track_section_id", 0.0);

            infra_cache.add(&operational_point).unwrap();
            assert_eq!(
                infra_cache.get_operational_point(ID).unwrap(),
                &operational_point
            );
        }

        #[test]
        fn electrification() {
            const ID: &str = "electrification_id";

            let mut infra_cache = InfraCache::default();

            assert_eq!(
                infra_cache.get_electrification(ID).unwrap_err(),
                CacheOperationError::ObjectNotFound {
                    obj_type: ObjectType::Electrification.to_string(),
                    obj_id: ID.to_string()
                }
            );
            let electrification = create_electrification_cache(ID, vec![]);

            infra_cache.add(&electrification).unwrap();
            assert_eq!(
                infra_cache.get_electrification(ID).unwrap(),
                &electrification
            );
        }

        #[test]
        fn level_crossing() {
            const ID: &str = "level_crossing_id";

            let mut infra_cache = InfraCache::default();

            assert_eq!(
                infra_cache.get_level_crossing(ID).unwrap_err(),
                CacheOperationError::ObjectNotFound {
                    obj_type: ObjectType::LevelCrossing.to_string(),
                    obj_id: ID.to_string()
                }
            );
            let level_crossing = create_level_crossing_cache(ID, "track_section_id", 0.0);

            infra_cache.add(&level_crossing).unwrap();
            assert_eq!(infra_cache.get_level_crossing(ID).unwrap(), &level_crossing);
        }
    }
}
