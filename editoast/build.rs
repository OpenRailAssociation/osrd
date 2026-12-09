use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::PathBuf;

const SPEED_LIMIT_TAGS_CONFIG: &str =
    include_str!("../assets/static_resources/speed_limit_tags.yml");

fn main() {
    let tags: BTreeMap<String, serde::de::IgnoredAny> =
        serde_norway::from_str(SPEED_LIMIT_TAGS_CONFIG)
            .expect("cannot read or parse speed_limit_tags.yml");
    let ids: Vec<_> = tags.into_keys().collect();
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(
        out.join("speed_limit_tags.rs"),
        format!(
            "pub(crate) const SPEED_LIMIT_TAGS: [&str; {}] = {ids:?};\n",
            ids.len()
        ),
    )
    .expect("cannot write speed_limit_tags.rs");
}
