use std::{fs, path::PathBuf};

fn main() {
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let root = manifest.parent().expect("workspace root");
    let strings = manifest.join("strings");
    let entities_path = root.join("assets/geo_entities.json");
    let profiles_path = strings.join("hero_emote_profiles.toml");
    println!("cargo:rerun-if-changed={}", strings.display());
    println!("cargo:rerun-if-changed={}", entities_path.display());
    println!("cargo:rerun-if-changed={}", profiles_path.display());

    let catalog: serde_json::Value = serde_json::from_slice(
        &fs::read(&entities_path).expect("read hero catalog for emote coverage"),
    )
    .expect("parse hero catalog for emote coverage");
    let heroes = catalog["entities"]
        .as_array()
        .expect("hero catalog entities")
        .iter()
        .filter(|entity| entity.get("hero").is_some_and(serde_json::Value::is_object))
        .map(|entity| {
            entity["id"]
                .as_str()
                .expect("hero catalog id")
                .to_owned()
        })
        .collect::<Vec<_>>();
    let profiles: toml::Value = toml::from_str(
        &fs::read_to_string(&profiles_path).expect("read hero emote profiles"),
    )
    .expect("parse hero emote profiles");
    let voices = profiles
        .get("voices")
        .and_then(toml::Value::as_table)
        .expect("hero emote profiles need a [voices] table");
    let customized = profiles
        .get("customized")
        .and_then(toml::Value::as_table)
        .expect("hero emote profiles need a [customized] table");
    let allowed_voices = ["strategic", "diplomatic", "resolute", "reflective"];
    for hero in &heroes {
        let voice = voices
            .get(hero)
            .and_then(toml::Value::as_str)
            .unwrap_or_else(|| panic!("hero {hero} has no emote voice profile"));
        assert!(
            allowed_voices.contains(&voice),
            "hero {hero} uses unknown emote voice profile {voice}"
        );
    }
    for hero in voices.keys() {
        assert!(heroes.contains(hero), "unknown hero emote profile {hero}");
    }
    let customized_heroes = customized
        .iter()
        .filter_map(|(hero, enabled)| {
            assert_eq!(
                enabled.as_bool(),
                Some(true),
                "custom emote profile {hero} must be explicitly enabled"
            );
            assert!(
                heroes.contains(hero),
                "custom emote profile {hero} is not a known hero"
            );
            Some(hero.as_str())
        })
        .collect::<Vec<_>>();
    let locales = fs::read_dir(&strings)
        .expect("read localization catalog")
        .map(|entry| entry.expect("locale directory entry").path())
        .filter(|path| path.is_dir())
        .collect::<Vec<_>>();

    for locale in locales {
        let code = locale.file_name().unwrap().to_string_lossy();
        let source = locale.join("web.toml");
        let text = fs::read_to_string(&source).expect("read locale catalog");
        let document: toml::Value = toml::from_str(&text).expect("parse locale catalog");
        let hero_labels = document
            .get("heroes")
            .and_then(toml::Value::as_table)
            .unwrap_or_else(|| panic!("{code}: missing [heroes] catalog"));
        let site_labels = document
            .get("site")
            .and_then(toml::Value::as_table)
            .unwrap_or_else(|| panic!("{code}: missing [site] catalog"));
        for hero in &heroes {
            require_line(
                hero_labels,
                &code,
                &format!("leader_{hero}_civilization"),
            );
            require_line(site_labels, &code, &format!("leader_{hero}_ability"));
        }
        let entries = document
            .get("hero_emotes")
            .and_then(toml::Value::as_table)
            .unwrap_or_else(|| panic!("{code}: missing [hero_emotes] catalog"));
        for voice in allowed_voices {
            for kind in ["greet", "help", "threat", "celebrate", "annoyed"] {
                require_variants(entries, &code, &format!("{voice}_{kind}"), Some("{ability}"));
            }
        }
        for hero in &customized_heroes {
            for kind in ["greet", "help", "threat", "celebrate", "annoyed"] {
                require_variants(entries, &code, &format!("{hero}_{kind}"), None);
            }
        }
        for key in ["our_people", "cooldown_eta"] {
            require_line(entries, &code, key);
        }
        assert!(
            entries["cooldown_eta"]
                .as_str()
                .is_some_and(|value| value.contains("{seconds}")),
            "{code}: cooldown_eta must contain the {{seconds}} placeholder"
        );
    }
}

fn require_line(entries: &toml::map::Map<String, toml::Value>, locale: &str, key: &str) {
    let value = entries
        .get(key)
        .and_then(toml::Value::as_str)
        .unwrap_or_else(|| panic!("{locale}: missing hero emote line {key}"));
    let length = value.chars().count();
    assert!(
        (1..=160).contains(&length) && !value.chars().any(char::is_control),
        "{locale}: hero emote line {key} must be 1..=160 printable characters"
    );
}

fn require_variants(
    entries: &toml::map::Map<String, toml::Value>,
    locale: &str,
    key: &str,
    required_placeholder: Option<&str>,
) {
    let value = entries
        .get(key)
        .and_then(toml::Value::as_str)
        .unwrap_or_else(|| panic!("{locale}: missing hero emote variants {key}"));
    let variants = value.lines().collect::<Vec<_>>();
    assert_eq!(
        variants.len(),
        3,
        "{locale}: {key} must contain exactly three ordered variants"
    );
    assert!(
        variants[0] != variants[1]
            && variants[0] != variants[2]
            && variants[1] != variants[2],
        "{locale}: {key} variants must be distinct"
    );
    for variant in variants {
        let length = variant.chars().count();
        assert!(
            (1..=120).contains(&length) && !variant.chars().any(char::is_control),
            "{locale}: {key} variants must be 1..=120 printable characters"
        );
        if let Some(placeholder) = required_placeholder {
            assert!(
                variant.contains(placeholder),
                "{locale}: {key} variants must include the {placeholder} placeholder"
            );
        }
    }
}
