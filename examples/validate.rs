//! Check generated contributor reports against the published contracts without fetching schemas.
use std::{collections::BTreeMap, env, fs};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut schemas = BTreeMap::new();
    for dir in fs::read_dir("schemas")? {
        for entry in fs::read_dir(dir?.path())? {
            let path = entry?.path();
            let schema = serde_json::from_slice(&fs::read(&path)?)?;
            let validator = jsonschema::validator_for(&schema).map_err(|e| e.to_string())?;
            schemas.insert(
                path.file_stem().unwrap().to_string_lossy().into_owned(),
                validator,
            );
        }
    }
    for file in env::args_os().skip(1) {
        let doc: serde_json::Value = serde_json::from_slice(&fs::read(file)?)?;
        let name = doc["schema"].as_str().ok_or("Missing schema")?;
        let validator = schemas.get(name).ok_or("Unknown schema")?;
        if let Err(e) = validator.validate(&doc) {
            return Err(format!("Invalid {name} field at {}", e.instance_path()).into());
        }
    }
    Ok(())
}
