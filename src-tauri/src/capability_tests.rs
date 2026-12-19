//! What the app's windows are allowed to do, read from the files Tauri
//! builds their permissions from: `capabilities/*.json` and
//! `tauri.conf.json`.

use serde_json::Value;
use std::path::PathBuf;

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Every capability file, by file name.
fn capabilities() -> Vec<(String, Value)> {
    let dir = manifest_dir().join("capabilities");
    let mut out: Vec<(String, Value)> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .map(|p| {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            // Tauri also reads TOML capabilities; these tests read JSON.
            assert!(p.extension().is_some_and(|x| x == "json"), "{name} is not a JSON capability");
            let text = std::fs::read_to_string(&p).unwrap();
            let value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
            (name, value)
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// The identifiers of a capability's permissions, whether written as a
/// string or as an object with scopes.
fn permission_ids(capability: &Value) -> Vec<String> {
    capability["permissions"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|p| p.as_str().or_else(|| p["identifier"].as_str()))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn tauri_conf() -> Value {
    serde_json::from_str(&std::fs::read_to_string(manifest_dir().join("tauri.conf.json")).unwrap()).unwrap()
}

/// Help → Check for updates compares versions and opens the release page;
/// nothing in the app installs an update or restarts it, so no window may
/// reach a plugin that could, and none is built in.
#[test]
fn no_window_can_install_an_update_or_restart_the_app() {
    for (name, cap) in capabilities() {
        for id in permission_ids(&cap) {
            assert!(
                !id.starts_with("updater:") && !id.starts_with("process:"),
                "{name} grants {id}"
            );
        }
    }
    assert!(tauri_conf()["plugins"]["updater"].is_null(), "tauri.conf.json configures an updater");
    let cargo = std::fs::read_to_string(manifest_dir().join("Cargo.toml")).unwrap();
    for plugin in ["tauri-plugin-updater", "tauri-plugin-process"] {
        assert!(!cargo.contains(plugin), "Cargo.toml still builds {plugin}");
    }
}

/// Links leave the app through the `open_external` command, which checks
/// them (see `navigation.rs`): no window calls the opener plugin, which
/// would open any `mailto:` link, an attachment included, or a file.
#[test]
fn no_window_reaches_the_opener_plugin() {
    for (name, cap) in capabilities() {
        for id in permission_ids(&cap) {
            assert!(!id.starts_with("opener:"), "{name} grants {id}");
        }
    }
}

/// The manual window shows static pages. With the core permissions it
/// could listen to the app's events, among them every message the MLLP
/// listener receives, and send `app://open-files` to make the main window
/// open any file. No capability names it, or any window but the main one,
/// so it has no permission at all (its links use `open_external`, an app
/// command; see `main_window_only` in lib.rs).
#[test]
fn only_the_main_window_has_permissions() {
    for (name, cap) in capabilities() {
        assert_eq!(cap["windows"], serde_json::json!(["main"]), "{name}");
        for key in ["webviews", "remote"] {
            assert!(cap[key].is_null(), "{name} has {key}");
        }
    }
    assert!(tauri_conf()["app"]["security"]["capabilities"].is_null(), "capabilities named in tauri.conf.json");
}

/// The page writes files through the file system plugin only after a
/// save dialog, which adds the chosen file to the plugin's scope (as an
/// open dialog adds a picked file, and a folder dialog the files directly
/// inside the folder). No other permission of the plugin is granted: no
/// read, and no scope of its own (`fs:default` let the page read the
/// app's own configuration, data, cache and log folders).
#[test]
fn the_file_system_plugin_only_writes_where_a_dialog_let_it() {
    let fs: Vec<(String, String)> = capabilities()
        .into_iter()
        .flat_map(|(name, cap)| permission_ids(&cap).into_iter().map(move |id| (name.clone(), id)))
        .filter(|(_, id)| id.starts_with("fs:"))
        .collect();
    assert_eq!(fs, vec![("default.json".to_string(), "fs:allow-write-text-file".to_string())]);
    for (name, cap) in capabilities() {
        for p in cap["permissions"].as_array().unwrap() {
            assert!(p.is_string() || !p["identifier"].as_str().unwrap_or("").starts_with("fs:"), "{name}: {p}");
        }
    }
}
