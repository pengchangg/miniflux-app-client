use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

#[cfg(any(target_os = "macos", target_os = "windows"))]
const KEYRING_SERVICE: &str = "app.miniflux.reader";
#[cfg(any(target_os = "macos", target_os = "windows"))]
const KEYRING_ACCOUNT: &str = "miniflux-api-key";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReaderSettings {
    #[serde(default)]
    pub base_url: String,
    #[serde(default)]
    pub api_key: String,
    #[serde(default)]
    pub allow_invalid_certs: bool,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ConfigFile {
    #[serde(default)]
    base_url: String,
    #[serde(default)]
    allow_invalid_certs: bool,
}

fn config_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|error| format!("无法获取配置目录: {error}"))?;
    fs::create_dir_all(&dir).map_err(|error| format!("无法创建配置目录: {error}"))?;
    Ok(dir)
}

fn settings_path(dir: &Path) -> PathBuf {
    dir.join("settings.json")
}

fn api_key_path(dir: &Path) -> PathBuf {
    dir.join("api-key")
}

fn read_api_key_file(dir: &Path) -> String {
    fs::read_to_string(api_key_path(dir))
        .map(|value| value.trim().to_string())
        .unwrap_or_default()
}

fn write_api_key_file(dir: &Path, api_key: &str) -> Result<(), String> {
    let path = api_key_path(dir);
    fs::write(&path, api_key).map_err(|error| format!("无法保存 API Key: {error}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let permissions = fs::Permissions::from_mode(0o600);
        fs::set_permissions(&path, permissions)
            .map_err(|error| format!("无法设置 API Key 文件权限: {error}"))?;
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn read_api_key_keyring() -> Option<String> {
    keyring::Entry::new(KEYRING_SERVICE, KEYRING_ACCOUNT)
        .ok()
        .and_then(|entry| entry.get_password().ok())
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn write_api_key_keyring(api_key: &str) -> Result<(), String> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_ACCOUNT)
        .map_err(|error| format!("无法访问系统密钥环: {error}"))?;
    entry
        .set_password(api_key)
        .map_err(|error| format!("无法写入系统密钥环: {error}"))
}

pub fn load(app: &AppHandle) -> Result<ReaderSettings, String> {
    let dir = config_dir(app)?;
    let (base_url, allow_invalid_certs) = fs::read_to_string(settings_path(&dir))
        .ok()
        .and_then(|content| serde_json::from_str::<ConfigFile>(&content).ok())
        .map(|config| (config.base_url, config.allow_invalid_certs))
        .unwrap_or_default();

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    let api_key = {
        let stored = read_api_key_keyring().unwrap_or_default();
        if stored.is_empty() {
            read_api_key_file(&dir)
        } else {
            stored
        }
    };
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let api_key = {
        let stored = read_api_key_file(&dir);
        if stored.is_empty() {
            std::env::var("MINIFLUX_API_KEY").unwrap_or_default()
        } else {
            stored
        }
    };

    Ok(ReaderSettings {
        base_url,
        api_key,
        allow_invalid_certs,
    })
}

pub fn save(app: &AppHandle, settings: &ReaderSettings) -> Result<(), String> {
    let dir = config_dir(app)?;
    let config = ConfigFile {
        base_url: settings.base_url.clone(),
        allow_invalid_certs: settings.allow_invalid_certs,
    };
    let json = serde_json::to_string_pretty(&config)
        .map_err(|error| format!("无法序列化配置: {error}"))?;
    fs::write(settings_path(&dir), json).map_err(|error| format!("无法保存配置: {error}"))?;

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    {
        if write_api_key_keyring(&settings.api_key).is_ok() {
            let _ = fs::remove_file(api_key_path(&dir));
            return Ok(());
        }
        log::warn!("系统密钥环不可用，API Key 将回退保存到本地配置文件");
    }
    write_api_key_file(&dir, &settings.api_key)
}
