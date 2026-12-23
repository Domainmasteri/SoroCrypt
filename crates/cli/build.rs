use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=../../locales");
    let mut locales = serde_json::Map::new();
    for file in fs::read_dir("../../locales").unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_some_and(|x| x == "json") {
            let code = path.file_stem().unwrap().to_str().unwrap();
            let dict = serde_json::from_slice(&fs::read(path.as_path()).unwrap()).unwrap();
            locales.insert(code.into(), dict);
        }
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(
        out.join("locales.json"),
        serde_json::to_vec(&locales).unwrap(),
    )
    .unwrap();
}
