use std::collections::HashMap;

use schemas::infra::ApplicableDirections;
use schemas::infra::ApplicableDirectionsTrackRange;
use schemas::infra::Direction;
use schemas::infra::Electrification;
use schemas::infra::Endpoint;
use schemas::infra::Route;
use schemas::infra::Speed;
use schemas::infra::SpeedSection;
use schemas::infra::SwitchPortConnection;
use schemas::infra::SwitchType;
use schemas::infra::TrackEndpoint;
use schemas::infra::Waypoint;
use schemas::primitives::Identifier;
use schemas::primitives::NonBlankString;

use super::Cache;
use super::InfraCache;
use super::ObjectCache;
use super::object_cache::BufferStopCache;
use super::object_cache::DetectorCache;
use super::object_cache::LevelCrossingCache;
use super::object_cache::LevelCrossingPartCache;
use super::object_cache::OperationalPointCache;
use super::object_cache::OperationalPointPartCache;
use super::object_cache::SignalCache;
use super::object_cache::SwitchCache;
use super::object_cache::TrackSectionCache;

impl InfraCache {
    fn insert_fixture(&mut self, object: &impl Cache) -> &ObjectCache {
        self.add(object).unwrap();
        &self.get_objects_by_type(object.get_type())[object.get_id()]
    }

    pub fn add_track_section(&mut self, id: impl AsRef<str>, length: f64) -> &TrackSectionCache {
        self.insert_fixture(&TrackSectionCache {
            obj_id: id.as_ref().into(),
            length,
            ..Default::default()
        })
        .unwrap_track_section()
    }

    pub fn add_signal(
        &mut self,
        id: impl AsRef<str>,
        track: impl AsRef<str>,
        position: f64,
    ) -> &SignalCache {
        self.insert_fixture(&SignalCache {
            obj_id: id.as_ref().into(),
            track: track.as_ref().into(),
            position,
            logical_signals: Default::default(),
        })
        .unwrap_signal()
    }

    pub fn add_detector(
        &mut self,
        id: impl AsRef<str>,
        track: impl AsRef<str>,
        position: f64,
    ) -> &DetectorCache {
        self.insert_fixture(&DetectorCache {
            obj_id: id.as_ref().into(),
            track: track.as_ref().into(),
            position,
        })
        .unwrap_detector()
    }

    pub fn add_buffer_stop(
        &mut self,
        id: impl AsRef<str>,
        track: impl AsRef<str>,
        position: f64,
    ) -> &BufferStopCache {
        self.insert_fixture(&BufferStopCache {
            obj_id: id.as_ref().into(),
            track: track.as_ref().into(),
            position,
        })
        .unwrap_buffer_stop()
    }

    pub fn add_operational_point(
        &mut self,
        id: impl AsRef<str>,
        track: impl AsRef<str>,
        position: f64,
    ) -> &OperationalPointCache {
        self.insert_fixture(&OperationalPointCache {
            obj_id: id.as_ref().into(),
            parts: vec![OperationalPointPartCache {
                track: track.as_ref().into(),
                position,
            }],
        })
        .unwrap_operational_point()
    }

    pub fn add_speed_section(
        &mut self,
        id: impl AsRef<str>,
        track_ranges: Vec<(impl AsRef<str>, f64, f64)>,
        speed_limit: Option<Speed>,
        speed_limit_by_tag: HashMap<NonBlankString, Speed>,
    ) -> &SpeedSection {
        self.insert_fixture(&SpeedSection {
            id: id.as_ref().into(),
            speed_limit,
            speed_limit_by_tag,
            track_ranges: track_ranges
                .into_iter()
                .map(|(track, begin, end)| {
                    ApplicableDirectionsTrackRange::new(
                        track,
                        begin,
                        end,
                        ApplicableDirections::Both,
                    )
                })
                .collect(),
            ..Default::default()
        })
        .unwrap_speed_section()
    }

    pub fn add_electrification(
        &mut self,
        id: impl AsRef<str>,
        track_ranges: Vec<(impl AsRef<str>, f64, f64)>,
        voltage: impl Into<NonBlankString>,
    ) -> &Electrification {
        self.insert_fixture(&Electrification {
            id: id.as_ref().into(),
            voltage: voltage.into(),
            track_ranges: track_ranges
                .into_iter()
                .map(|(track, begin, end)| {
                    ApplicableDirectionsTrackRange::new(
                        track,
                        begin,
                        end,
                        ApplicableDirections::Both,
                    )
                })
                .collect(),
            extras: HashMap::default(),
        })
        .unwrap_electrification()
    }

    pub fn add_route(
        &mut self,
        id: impl AsRef<str>,
        entry_point: Waypoint,
        entry_point_direction: Direction,
        exit_point: Waypoint,
        release_detectors: Vec<Identifier>,
        switches_directions: HashMap<Identifier, Identifier>,
    ) -> &Route {
        self.insert_fixture(&Route {
            id: id.as_ref().into(),
            entry_point,
            entry_point_direction,
            exit_point,
            release_detectors,
            switches_directions,
            extras: HashMap::default(),
        })
        .unwrap_route()
    }

    pub fn add_switch_type(
        &mut self,
        id: impl AsRef<str>,
        ports: Vec<Identifier>,
        groups: HashMap<Identifier, Vec<SwitchPortConnection>>,
    ) -> &SwitchType {
        self.insert_fixture(&SwitchType {
            id: id.as_ref().into(),
            ports,
            groups,
            extras: HashMap::default(),
        })
        .unwrap_switch_type()
    }

    pub fn add_switch(
        &mut self,
        id: impl Into<String>,
        ports: impl IntoIterator<Item = (impl Into<String>, TrackEndpoint)>,
        switch_type: impl Into<String>,
    ) -> &SwitchCache {
        self.insert_fixture(&SwitchCache {
            obj_id: id.into(),
            switch_type: switch_type.into(),
            ports: ports
                .into_iter()
                .map(|(name, endpoint)| (name.into(), endpoint))
                .collect(),
        })
        .unwrap_switch()
    }

    pub fn add_level_crossing(
        &mut self,
        id: impl AsRef<str>,
        track: impl AsRef<str>,
        position: f64,
    ) -> &LevelCrossingCache {
        self.insert_fixture(&LevelCrossingCache {
            obj_id: id.as_ref().into(),
            parts: vec![LevelCrossingPartCache {
                track: track.as_ref().into(),
                position,
            }],
        })
        .unwrap_level_crossing()
    }

    /// ```text
    ///                    -------| C
    ///              D1   /
    /// |--------+---*---
    ///     A        B    \
    ///                    -------| D
    /// ```
    ///
    /// No speed section, signal, operational point, or electrification.
    pub fn small() -> Self {
        let mut infra_cache = Self::default();

        for id in 'A'..='D' {
            infra_cache.add_track_section(id.to_string(), 500.);
        }

        infra_cache.add_detector("D1", "B", 250.);
        infra_cache.add_buffer_stop("BF1", "A", 20.);
        infra_cache.add_buffer_stop("BF2", "C", 480.);
        infra_cache.add_buffer_stop("BF3", "D", 480.);

        infra_cache.add_route(
            "R1",
            Waypoint::new_buffer_stop("BF1"),
            Direction::StartToStop,
            Waypoint::new_detector("D1"),
            vec![],
            [("link".into(), "LINK".into())].into(),
        );
        infra_cache.add_route(
            "R2",
            Waypoint::new_detector("D1"),
            Direction::StartToStop,
            Waypoint::new_buffer_stop("BF2"),
            vec![],
            [("switch".into(), "A_B1".into())].into(),
        );
        infra_cache.add_route(
            "R3",
            Waypoint::new_detector("D1"),
            Direction::StartToStop,
            Waypoint::new_buffer_stop("BF3"),
            vec![],
            [("switch".into(), "A_B2".into())].into(),
        );

        infra_cache.add_switch_type(
            "link",
            vec!["A".into(), "B".into()],
            HashMap::from([("LINK".into(), vec![(&("A", "B")).into()])]),
        );
        infra_cache.add_switch(
            "link",
            [
                ("A", TrackEndpoint::new("A", Endpoint::End)),
                ("B", TrackEndpoint::new("B", Endpoint::Begin)),
            ],
            "link",
        );

        infra_cache.add_switch_type(
            "point_switch",
            vec!["A".into(), "B1".into(), "B2".into()],
            HashMap::from([
                ("A_B1".into(), vec![(&("A", "B1")).into()]),
                ("A_B2".into(), vec![(&("A", "B2")).into()]),
            ]),
        );
        infra_cache.add_switch(
            "switch",
            [
                ("A", TrackEndpoint::new("B", Endpoint::End)),
                ("B1", TrackEndpoint::new("C", Endpoint::Begin)),
                ("B2", TrackEndpoint::new("D", Endpoint::Begin)),
            ],
            "point_switch",
        );

        infra_cache
    }
}
