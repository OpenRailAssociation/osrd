use super::NoContext;
use crate::generated_data::error::ObjectErrorGenerator;
use crate::generated_data::infra_error::InfraError;
use crate::infra_cache::Graph;
use crate::infra_cache::InfraCache;
use crate::infra_cache::ObjectCache;
use schemas::primitives::ObjectRef;
use schemas::primitives::ObjectType;

pub const OBJECT_GENERATORS: [ObjectErrorGenerator<NoContext>; 2] = [
    ObjectErrorGenerator::new(1, check_slope_out_of_range),
    ObjectErrorGenerator::new(1, check_curve_out_of_range),
];

/// Retrieve slopes out of range
pub fn check_slope_out_of_range(track: &ObjectCache, _: &InfraCache, _: &Graph) -> Vec<InfraError> {
    let track = track.unwrap_track_section();
    let track_length = track.length;
    let mut errors = vec![];
    for (index, slope) in track.slopes.iter().enumerate() {
        for (pos, field) in [(slope.begin, "begin"), (slope.end, "end")] {
            if !(0.0..=track_length).contains(&pos) {
                errors.push(InfraError::new_out_of_range(
                    track,
                    format!("slopes.{index}.{field}"),
                    pos,
                    [0.0, track_length],
                    ObjectRef::new(ObjectType::TrackSection, "S_error"),
                ));
            }
        }
    }
    errors
}

/// Retrieve curves out of range
pub fn check_curve_out_of_range(track: &ObjectCache, _: &InfraCache, _: &Graph) -> Vec<InfraError> {
    let track = track.unwrap_track_section();
    let track_length = track.length;
    let mut errors = vec![];
    for (index, curve) in track.curves.iter().enumerate() {
        for (pos, field) in [(curve.begin, "begin"), (curve.end, "end")] {
            if !(0.0..=track_length).contains(&pos) {
                errors.push(InfraError::new_out_of_range(
                    track,
                    format!("curves.{index}.{field}"),
                    pos,
                    [0.0, track_length],
                    ObjectRef::new(ObjectType::TrackSection, "S_error"),
                ));
            }
        }
    }
    errors
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::InfraError;
    use super::check_curve_out_of_range;
    use super::check_slope_out_of_range;
    use crate::infra_cache::Graph;
    use crate::infra_cache::InfraCache;
    use crate::infra_cache::object_cache::TrackSectionCache;
    use schemas::infra::Curve;
    use schemas::infra::Slope;
    use schemas::primitives::ObjectRef;
    use schemas::primitives::ObjectType;

    #[rstest]
    #[case(50., false)]
    #[case(110., true)]
    fn slope_out_of_range(#[case] pos: f64, #[case] error: bool) {
        let mut infra_cache = InfraCache::small();
        infra_cache
            .add(&TrackSectionCache {
                obj_id: "S_error".into(),
                length: 100.,
                slopes: vec![Slope {
                    begin: 0.,
                    end: pos,
                    gradient: 0.1,
                }],
                ..Default::default()
            })
            .unwrap();
        let track = &infra_cache.track_sections()["S_error"];
        let errors = check_slope_out_of_range(track, &infra_cache, &Graph::load(&infra_cache));
        if error {
            assert_eq!(errors.len(), 1);
            let obj_ref = ObjectRef::new(ObjectType::TrackSection, "S_error");
            let infra_error =
                InfraError::new_out_of_range(track, "slopes.0.end", pos, [0., 100.], obj_ref);
            assert_eq!(infra_error, errors[0]);
        } else {
            assert_eq!(errors.len(), 0);
        }
    }

    #[rstest]
    #[case(50., false)]
    #[case(110., true)]
    fn curve_out_of_range(#[case] pos: f64, #[case] error: bool) {
        let mut infra_cache = InfraCache::small();
        infra_cache
            .add(&TrackSectionCache {
                obj_id: "S_error".into(),
                length: 100.,
                curves: vec![Curve {
                    begin: 0.,
                    end: pos,
                    radius: 0.1,
                }],
                ..Default::default()
            })
            .unwrap();
        let track = &infra_cache.track_sections()["S_error"];
        let errors = check_curve_out_of_range(track, &infra_cache, &Graph::load(&infra_cache));
        if error {
            assert_eq!(errors.len(), 1);
            let obj_ref = ObjectRef::new(ObjectType::TrackSection, "S_error");
            let infra_error =
                InfraError::new_out_of_range(track, "curves.0.end", pos, [0., 100.], obj_ref);
            assert_eq!(infra_error, errors[0]);
        } else {
            assert_eq!(errors.len(), 0);
        }
    }
}
