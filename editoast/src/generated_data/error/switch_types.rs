use std::collections::HashMap;
use std::collections::HashSet;

use super::NoContext;
use crate::generated_data::error::ObjectErrorGenerator;
use crate::generated_data::infra_error::InfraError;
use crate::infra_cache::Graph;
use crate::infra_cache::InfraCache;
use crate::infra_cache::ObjectCache;

pub const OBJECT_GENERATORS: [ObjectErrorGenerator<NoContext>; 1] =
    [ObjectErrorGenerator::new(1, check_switch_types)];

/// Check unknown port name, duplicated group and unused port for switch_type
pub fn check_switch_types(switch_type: &ObjectCache, _: &InfraCache, _: &Graph) -> Vec<InfraError> {
    let switch_type = switch_type.unwrap_switch_type();
    let mut used_port = HashSet::new();
    let mut duplicate_port_connection = HashMap::new();
    let mut infra_errors = vec![];
    for (group_name, group) in switch_type.groups.iter() {
        for (pos, connection) in group.iter().enumerate() {
            for dir in [&connection.src, &connection.dst] {
                if !switch_type.ports.contains(dir) {
                    infra_errors.push(InfraError::new_unknown_port_name(
                        switch_type,
                        format!("groups.{group_name}.{pos}"),
                        dir,
                    ));
                }
                used_port.insert(dir);
            }
        }
        if let Some(duplicate_group) = duplicate_port_connection.get(group) {
            infra_errors.push(InfraError::new_duplicated_group(
                switch_type,
                format!("groups.{group_name}"),
                format!("groups.{duplicate_group}"),
            ));
        } else {
            duplicate_port_connection.insert(group, group_name);
        }
    }
    for (pos, port) in switch_type
        .ports
        .iter()
        .enumerate()
        .filter(|(_, ports)| !used_port.contains(ports))
    {
        infra_errors.push(InfraError::new_unused_port(
            switch_type,
            format!("ports.{pos}"),
            port,
        ));
    }
    infra_errors
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::InfraError;
    use super::check_switch_types;
    use crate::infra_cache::Graph;
    use crate::infra_cache::InfraCache;
    use crate::infra_cache::ObjectCache;

    #[test]
    fn unknown_port_name() {
        let mut infra_cache = InfraCache::small();
        let switch_type: ObjectCache = infra_cache
            .add_switch_type(
                "ST_error",
                vec!["A".into(), "B1".into(), "B2".into()],
                HashMap::from([
                    ("A_B1".into(), vec![(&("WRONG", "B1")).into()]),
                    ("A_B2".into(), vec![(&("A", "B2")).into()]),
                ]),
            )
            .clone()
            .into();
        let errors = check_switch_types(&switch_type, &infra_cache, &Graph::load(&infra_cache));
        assert_eq!(1, errors.len());
        let infra_error = InfraError::new_unknown_port_name(&switch_type, "groups.A_B1.0", "WRONG");
        assert_eq!(infra_error, errors[0]);
    }

    #[test]
    fn duplicated_group() {
        let mut infra_cache = InfraCache::small();
        let switch_type: ObjectCache = infra_cache
            .add_switch_type(
                "ST_error",
                vec!["A".into(), "B1".into(), "B2".into()],
                HashMap::from([
                    ("A_B1".into(), vec![(&("A", "B1")).into()]),
                    ("ERROR".into(), vec![(&("A", "B1")).into()]),
                    ("A_B2".into(), vec![(&("A", "B2")).into()]),
                ]),
            )
            .clone()
            .into();
        let errors = check_switch_types(&switch_type, &infra_cache, &Graph::load(&infra_cache));
        assert_eq!(1, errors.len());
    }

    #[test]
    fn unused_port() {
        let mut infra_cache = InfraCache::small();
        let switch_type: ObjectCache = infra_cache
            .add_switch_type(
                "ST_error",
                vec!["A".into(), "B1".into(), "B2".into()],
                HashMap::from([("A_B1".into(), vec![(&("A", "B1")).into()])]),
            )
            .clone()
            .into();
        let errors = check_switch_types(&switch_type, &infra_cache, &Graph::load(&infra_cache));
        assert_eq!(1, errors.len());
        let infra_error = InfraError::new_unused_port(&switch_type, "ports.2", "B2");
        assert_eq!(infra_error, errors[0]);
    }
}
