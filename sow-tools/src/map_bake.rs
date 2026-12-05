use sha2::{Digest, Sha256};
use sow_core::map_file;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub struct BakeMapsArgs {
    pub maps_root: PathBuf,
    pub map: Option<String>,
    pub yes: bool,
}

pub fn run(args: BakeMapsArgs) -> Result<(), Box<dyn std::error::Error>> {
    let registered = args
        .maps_root
        .join("SOURCES.toml")
        .is_file()
        .then(|| {
            let sources: toml::Value =
                fs::read_to_string(args.maps_root.join("SOURCES.toml"))?.parse()?;
            let recipes = sources
                .get("recipes")
                .and_then(toml::Value::as_table)
                .ok_or("map source catalog has no recipes")?;
            Ok::<_, Box<dyn std::error::Error>>(
                recipes
                    .keys()
                    .cloned()
                    .collect::<std::collections::HashSet<_>>(),
            )
        })
        .transpose()?;
    let mut dirs = fs::read_dir(&args.maps_root)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()?;
    dirs.sort();
    let mut found = 0usize;
    let mut changed = 0usize;
    let mut artifact_hashes = BTreeMap::new();

    for dir in dirs.into_iter().filter(|path| path.is_dir()) {
        let key = dir
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or("map folder has no UTF-8 name")?;
        if key.starts_with('.') || args.map.as_deref().is_some_and(|selected| selected != key) {
            continue;
        }
        if registered
            .as_ref()
            .is_some_and(|allowed| !allowed.contains(key))
        {
            continue;
        }
        let raw_path = dir.join("map.bin");
        let compressed_path = dir.join("map.bin.br");
        if !raw_path.is_file() && !compressed_path.is_file() {
            continue;
        }
        found += 1;

        let input = if raw_path.is_file() {
            fs::read(&raw_path)?
        } else {
            fs::read(&compressed_path)?
        };
        let raw = map_file::decompress_map_payload(&input)?;
        let map = map_file::parse(&raw)?;
        let encoded = map_file::encode(&map);
        let compressed = brotli_compress(&encoded)?;
        let raw_current = fs::read(&raw_path).ok();
        let compressed_current = fs::read(&compressed_path).ok();
        let differs = !serialized_outputs_match(
            raw_current.as_deref(),
            compressed_current.as_deref(),
            &encoded,
        );

        if differs {
            changed += 1;
            if args.yes {
                write_atomic(&raw_path, &encoded)?;
                write_atomic(&compressed_path, &compressed)?;
                if registered.is_some() {
                    artifact_hashes.insert(key.to_owned(), (sha256(&encoded), sha256(&compressed)));
                }
                println!("baked {key}: {}x{}", map.width, map.height);
            } else {
                println!("would bake {key}: {}x{}", map.width, map.height);
            }
        } else {
            println!("current {key}: {}x{}", map.width, map.height);
        }
    }

    if found == 0 {
        return Err(format!("no maps found in {}", args.maps_root.display()).into());
    }
    if args.yes && changed > 0 {
        if !artifact_hashes.is_empty() {
            update_recipe_artifact_hashes(&args.maps_root, &artifact_hashes)?;
        }
        super::map_source_import::refresh_catalog(&args.maps_root)?;
    }
    println!(
        "{} {found} map(s); {} {}",
        if args.yes { "processed" } else { "checked" },
        if args.yes { "updated" } else { "need baking" },
        changed
    );
    Ok(())
}

fn update_recipe_artifact_hashes(
    maps_root: &Path,
    updates: &BTreeMap<String, (String, String)>,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = maps_root.join("SOURCES.toml");
    let source = fs::read_to_string(&path)?;
    let mut output = String::with_capacity(source.len());
    let mut current_recipe = None;
    let mut seen = BTreeMap::<String, (bool, bool)>::new();

    for line in source.split_inclusive('\n') {
        let (content, ending) = if let Some(content) = line.strip_suffix("\r\n") {
            (content, "\r\n")
        } else if let Some(content) = line.strip_suffix('\n') {
            (content, "\n")
        } else {
            (line, "")
        };
        if content.starts_with('[') && content.ends_with(']') {
            current_recipe = content
                .strip_prefix("[recipes.")
                .and_then(|value| value.strip_suffix(']'))
                .map(str::to_owned);
        }

        let replacement = current_recipe
            .as_deref()
            .and_then(|key| updates.get(key).map(|hashes| (key, hashes)))
            .and_then(|(key, (map_hash, compressed_hash))| {
                let (seen_map, seen_compressed) = seen.entry(key.to_owned()).or_default();
                if content.starts_with("map_bin_sha256 =") {
                    *seen_map = true;
                    Some(format!("map_bin_sha256 = \"{map_hash}\""))
                } else if content.starts_with("map_bin_br_sha256 =") {
                    *seen_compressed = true;
                    Some(format!("map_bin_br_sha256 = \"{compressed_hash}\""))
                } else {
                    None
                }
            });
        output.push_str(replacement.as_deref().unwrap_or(content));
        output.push_str(ending);
    }

    let updated = seen
        .iter()
        .filter(|(_, (map_hash, compressed_hash))| *map_hash && *compressed_hash)
        .map(|(key, _)| key.clone())
        .collect::<BTreeSet<_>>();
    let expected = updates.keys().cloned().collect::<BTreeSet<_>>();
    if updated != expected {
        return Err(format!(
            "map source manifest is missing artifact hashes for: {}",
            expected
                .difference(&updated)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        )
        .into());
    }
    write_atomic(&path, output.as_bytes())?;
    Ok(())
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn serialized_outputs_match(
    raw_current: Option<&[u8]>,
    compressed_current: Option<&[u8]>,
    encoded: &[u8],
) -> bool {
    raw_current == Some(encoded)
        && compressed_current
            .and_then(|bytes| map_file::decompress_map_payload(bytes).ok())
            .is_some_and(|decoded| decoded == encoded)
}

fn brotli_compress(input: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut output = Vec::new();
    let mut writer = brotli::CompressorWriter::new(&mut output, 4096, 11, 22);
    writer.write_all(input)?;
    writer.flush()?;
    drop(writer);
    Ok(output)
}

fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("map");
    let temp = path.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    if let Err(error) = fs::write(&temp, bytes) {
        let _ = fs::remove_file(&temp);
        return Err(error);
    }
    if let Err(error) = fs::rename(&temp, path) {
        let _ = fs::remove_file(&temp);
        return Err(error);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sow_core::map_file::{MapFile, MapSpawn};
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn migrates_legacy_map_and_refreshes_catalog() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let maps_root = std::env::temp_dir().join(format!("sow-map-bake-{nonce}"));
        let map_dir = maps_root.join("testmap");
        fs::create_dir_all(&map_dir).unwrap();
        fs::write(
            maps_root.join("SOURCES.toml"),
            format!(
                "[recipes.testmap]\nmap_bin_sha256 = \"{}\"\nmap_bin_br_sha256 = \"{}\"\n",
                "0".repeat(64),
                "0".repeat(64)
            ),
        )
        .unwrap();
        let map = MapFile {
            display_name: "Test map".into(),
            width: 4,
            height: 2,
            num_land_tiles: 4,
            spawns: vec![MapSpawn {
                name: "Start".into(),
                flag: "xx".into(),
                x: 1,
                y: 1,
            }],
            geo_bounds: None,
            default_roster: None,
            rosters: Vec::new(),
            terrain: vec![0, 0, 0x80, 0x81, 0, 0, 0x82, 0x83],
            bake: None,
        };
        let mut legacy = map_file::encode(&map);
        let header = map_file::parse_header(&legacy).unwrap();
        legacy.truncate(header.header_bytes + map.terrain.len());
        legacy[4..6].copy_from_slice(&1u16.to_le_bytes());
        fs::write(map_dir.join("map.bin"), &legacy).unwrap();

        run(BakeMapsArgs {
            maps_root: maps_root.clone(),
            map: None,
            yes: true,
        })
        .unwrap();

        let migrated = map_file::parse(&fs::read(map_dir.join("map.bin")).unwrap()).unwrap();
        assert!(migrated.bake.is_some());
        assert_eq!(migrated.terrain, map.terrain);
        let sources: toml::Value = fs::read_to_string(maps_root.join("SOURCES.toml"))
            .unwrap()
            .parse()
            .unwrap();
        let recipe = sources["recipes"]["testmap"].as_table().unwrap();
        assert_eq!(
            recipe["map_bin_sha256"].as_str(),
            Some(sha256(&fs::read(map_dir.join("map.bin")).unwrap()).as_str())
        );
        assert_eq!(
            recipe["map_bin_br_sha256"].as_str(),
            Some(sha256(&fs::read(map_dir.join("map.bin.br")).unwrap()).as_str())
        );
        assert!(map_file::parse_catalog(&fs::read(maps_root.join("catalog.bin")).unwrap()).is_ok());
        fs::remove_dir_all(maps_root).unwrap();
    }

    #[test]
    fn accepts_equivalent_brotli_output_without_rebaking() {
        let map = MapFile {
            display_name: "Test map".into(),
            width: 4,
            height: 2,
            num_land_tiles: 4,
            spawns: Vec::new(),
            geo_bounds: None,
            default_roster: None,
            rosters: Vec::new(),
            terrain: vec![0, 0, 0x80, 0x81, 0, 0, 0x82, 0x83],
            bake: None,
        };
        let encoded = map_file::encode(&map);
        let mut compressed = Vec::new();
        {
            let mut writer = brotli::CompressorWriter::new(&mut compressed, 4096, 5, 22);
            writer.write_all(&encoded).unwrap();
        }

        assert!(serialized_outputs_match(
            Some(&encoded),
            Some(&compressed),
            &encoded
        ));
        assert!(!serialized_outputs_match(Some(&encoded), None, &encoded));
    }
}
