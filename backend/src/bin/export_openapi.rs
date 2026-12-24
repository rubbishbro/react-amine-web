use amine_backend::openapi::ApiDoc;
use std::{env, fs, path::PathBuf};
use utoipa::OpenApi;

fn main() {
    let out_path = env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("../frontend/src/lib/api/openapi.json"));

    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent).expect("failed to create output directory");
    }

    let json = ApiDoc::openapi()
        .to_pretty_json()
        .expect("failed to serialize OpenAPI spec");

    fs::write(&out_path, format!("{json}\n")).expect("failed to write OpenAPI JSON");
    println!("Exported OpenAPI spec to {}", out_path.display());
}
