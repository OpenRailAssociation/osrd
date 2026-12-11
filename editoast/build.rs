use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::PathBuf;

const SPEED_LIMIT_TAGS_CONFIG: &str = "../assets/static_resources/speed_limit_tags.yml";

fn main() {
    println!("cargo::rerun-if-changed={SPEED_LIMIT_TAGS_CONFIG}");
    let file = fs::File::open(SPEED_LIMIT_TAGS_CONFIG).expect("cannot open speed_limit_tags.yml");
    let tags: BTreeMap<String, serde_norway::Value> =
        serde_norway::from_reader(file).expect("cannot read or parse speed_limit_tags.yml");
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
