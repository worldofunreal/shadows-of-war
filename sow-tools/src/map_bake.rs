use sow_core::map_file;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub struct BakeMapsArgs {
    pub maps_root: PathBuf,
    pub map: Option<String>,
    pub yes: bool,
}

pub fn run(args: BakeMapsArgs) -> Result<(), Box<dyn std::error::Error>> {
    let mut dirs = fs::read_dir(&args.maps_root)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()?;
    dirs.sort();
    let mut found = 0usize;
    let mut changed = 0usize;

    for dir in dirs.into_iter().filter(|path| path.is_dir()) {
        let key = dir
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or("map folder has no UTF-8 name")?;
        if key.starts_with('.') || args.map.as_deref().is_some_and(|selected| selected != key) {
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
        let differs = fs::read(&raw_path).ok().as_deref() != Some(encoded.as_slice())
            || fs::read(&compressed_path).ok().as_deref() != Some(compressed.as_slice());

        if differs {
            changed += 1;
            if args.yes {
                write_atomic(&raw_path, &encoded)?;
                write_atomic(&compressed_path, &compressed)?;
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
        assert!(map_file::parse_catalog(&fs::read(maps_root.join("catalog.bin")).unwrap()).is_ok());
        fs::remove_dir_all(maps_root).unwrap();
    }
}
