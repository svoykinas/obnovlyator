use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Local, NaiveTime, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const DEFAULT_API_PORT: u16 = 17_845;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Idle,
    Running,
    Success,
    Failed,
    Killed,
}

impl RunStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "Idle",
            Self::Running => "Running",
            Self::Success => "Success",
            Self::Failed => "Failed",
            Self::Killed => "Killed",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusSnapshot {
    pub status: RunStatus,
    pub last_message: String,
    pub last_finished_at: Option<DateTime<Utc>>,
    pub last_auto_run_date: Option<String>,
    pub manual_run_available: bool,
}

impl Default for StatusSnapshot {
    fn default() -> Self {
        Self {
            status: RunStatus::Idle,
            last_message: String::new(),
            last_finished_at: None,
            last_auto_run_date: None,
            manual_run_available: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunTriggerResponse {
    pub accepted: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub database: DatabaseConfig,
    pub repository: RepositoryConfig,
    pub schedule: ScheduleConfig,
    pub platform: PlatformConfig,
    pub service: ServiceConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatabaseConfig {
    pub server: String,
    pub reference: String,
    pub user: String,
    pub password: String,
    #[serde(default)]
    pub ras_port: Option<u16>,
}

impl DatabaseConfig {
    /// Строка для DESIGNER/ENTERPRISE: `server\reference`
    pub fn connection_string(&self) -> String {
        format!(r"{}\{}", self.server, self.reference)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepositoryConfig {
    pub url: String,
    pub user: String,
    pub password: String,
    #[serde(default)]
    pub bind_before_update: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduleConfig {
    pub auto_time: String,
    pub deadline: String,
}

impl ScheduleConfig {
    pub fn auto_time(&self) -> Result<NaiveTime, ConfigError> {
        NaiveTime::parse_from_str(&self.auto_time, "%H:%M")
            .map_err(|_| ConfigError::InvalidTime("schedule.auto_time".into()))
    }

    pub fn deadline(&self) -> Result<NaiveTime, ConfigError> {
        NaiveTime::parse_from_str(&self.deadline, "%H:%M")
            .map_err(|_| ConfigError::InvalidTime("schedule.deadline".into()))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlatformConfig {
    pub bin_dir: PathBuf,
    pub smoke_epf: Option<PathBuf>,
}

impl PlatformConfig {
    pub fn designer_exe(&self) -> PathBuf {
        self.bin_dir.join("1cv8.exe")
    }

    pub fn enterprise_exe(&self) -> PathBuf {
        self.bin_dir.join("1cv8.exe")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceConfig {
    pub api_port: u16,
}

impl Default for ServiceConfig {
    fn default() -> Self {
        Self {
            api_port: DEFAULT_API_PORT,
        }
    }
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("не удалось прочитать конфиг {path}: {source}")]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("не удалось разобрать конфиг {path}: {source}")]
    Parse {
        path: PathBuf,
        source: toml::de::Error,
    },
    #[error("неверное время в {0}")]
    InvalidTime(String),
}

pub fn config_dir() -> PathBuf {
    std::env::var_os("ProgramData")
        .map(PathBuf::from)
        .map(|path| path.join("Obnovlyator"))
        .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData\Obnovlyator"))
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.toml")
}

pub fn state_path() -> PathBuf {
    config_dir().join("state.json")
}

pub fn load_config(path: impl AsRef<Path>) -> Result<AppConfig, ConfigError> {
    let path = path.as_ref().to_path_buf();
    let raw = fs::read_to_string(&path).map_err(|source| ConfigError::Read {
        path: path.clone(),
        source,
    })?;
    toml::from_str(&raw).map_err(|source| ConfigError::Parse { path, source })
}

pub fn save_state(path: impl AsRef<Path>, snapshot: &StatusSnapshot) -> std::io::Result<()> {
    let path = path.as_ref();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let raw = serde_json::to_string_pretty(snapshot)?;
    fs::write(path, raw)
}

pub fn load_state(path: impl AsRef<Path>) -> StatusSnapshot {
    let path = path.as_ref();
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

pub fn today_local() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}
