//! 사용자 설정. `{app_config_dir}/config.json`에 저장한다.
//!
//! 엔진은 `watch::Receiver`로 항상 최신 설정을 읽는다(재시작 불필요).

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use serde::{Deserialize, Serialize};
use tokio::sync::watch;

pub const CONFIG_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Config {
    pub version: u32,
    pub auto_accept: AutoAccept,
    pub champ_select: ChampSelect,
    pub app: AppSettings,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AutoAccept {
    pub enabled: bool,
    /// 수락 전 대기 시간 범위 [최소, 최대] (ms)
    pub delay_ms: [u64; 2],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LockMode {
    Instant,
    BeforeTimeout,
    HoverOnly,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ChampSelect {
    pub enabled: bool,
    pub queues: Vec<i32>,
    pub lock_mode: LockMode,
    pub lock_at_seconds_left: u32,
    pub hover_during_planning: bool,
    pub protect_my_pick: bool,
    pub picks: PerPosition,
    pub bans: PerPosition,
}

/// 포지션별 챔피언 ID 우선순위 목록.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PerPosition {
    pub top: Vec<i32>,
    pub jungle: Vec<i32>,
    pub middle: Vec<i32>,
    pub bottom: Vec<i32>,
    pub utility: Vec<i32>,
    pub default: Vec<i32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    /// 창을 닫은 뒤 WebView를 해제하기까지의 시간(초). 0: 즉시, -1: 해제 안 함
    pub lightweight_after_sec: i64,
    pub start_minimized: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            auto_accept: AutoAccept::default(),
            champ_select: ChampSelect::default(),
            app: AppSettings::default(),
        }
    }
}

impl Default for AutoAccept {
    fn default() -> Self {
        Self {
            enabled: true,
            delay_ms: [500, 2000],
        }
    }
}

impl Default for ChampSelect {
    fn default() -> Self {
        Self {
            // 픽/밴 목록을 비운 채로 켜 두면 아무 일도 하지 않으므로 기본값은 꺼짐
            enabled: false,
            // 일반(드래프트), 솔랭, 일반(블라인드), 자랭, 빠른 대전
            queues: vec![400, 420, 430, 440, 490],
            lock_mode: LockMode::BeforeTimeout,
            lock_at_seconds_left: 5,
            hover_during_planning: true,
            protect_my_pick: true,
            picks: PerPosition::default(),
            bans: PerPosition::default(),
        }
    }
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            lightweight_after_sec: 300,
            start_minimized: false,
        }
    }
}

impl Config {
    /// 범위를 벗어난 값을 보정한다.
    pub fn normalized(mut self) -> Self {
        self.version = CONFIG_VERSION;
        let [a, b] = self.auto_accept.delay_ms;
        let (a, b) = (a.min(8000), b.min(8000));
        self.auto_accept.delay_ms = [a.min(b), a.max(b)];
        self.champ_select.lock_at_seconds_left =
            self.champ_select.lock_at_seconds_left.clamp(1, 25);
        self.app.lightweight_after_sec = self.app.lightweight_after_sec.max(-1);
        self
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("설정 저장 실패: {0}")]
    Io(#[from] std::io::Error),
    #[error("설정 직렬화 실패: {0}")]
    Json(#[from] serde_json::Error),
}

pub struct ConfigStore {
    path: PathBuf,
    tx: watch::Sender<Arc<Config>>,
}

impl ConfigStore {
    /// 파일이 없으면 기본값, 손상되었으면 `.bak`으로 보관하고 기본값을 쓴다.
    pub fn load(dir: &Path) -> Self {
        let path = dir.join("config.json");
        let config = match fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str::<Config>(&text) {
                Ok(c) => c.normalized(),
                Err(e) => {
                    tracing::warn!("설정 파일 손상, 기본값 사용: {e}");
                    let _ = fs::rename(&path, path.with_extension("json.bak"));
                    Config::default()
                }
            },
            Err(_) => Config::default(),
        };
        let (tx, _) = watch::channel(Arc::new(config));
        Self { path, tx }
    }

    pub fn get(&self) -> Arc<Config> {
        self.tx.borrow().clone()
    }

    pub fn subscribe(&self) -> watch::Receiver<Arc<Config>> {
        self.tx.subscribe()
    }

    pub fn update(&self, f: impl FnOnce(&mut Config)) -> Result<Arc<Config>, ConfigError> {
        let mut next = (*self.get()).clone();
        f(&mut next);
        self.replace(next)
    }

    pub fn replace(&self, config: Config) -> Result<Arc<Config>, ConfigError> {
        let config = Arc::new(config.normalized());
        self.save(&config)?;
        self.tx.send_replace(config.clone());
        Ok(config)
    }

    /// 임시 파일에 쓴 뒤 교체해 저장 도중 꺼져도 파일이 깨지지 않게 한다.
    fn save(&self, config: &Config) -> Result<(), ConfigError> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = self.path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(config)?)?;
        fs::rename(&tmp, &self.path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_json_uses_defaults() {
        let c: Config = serde_json::from_str(r#"{"autoAccept":{"enabled":false}}"#).unwrap();
        assert!(!c.auto_accept.enabled);
        assert_eq!(c.auto_accept.delay_ms, [500, 2000]);
        assert_eq!(c.app.lightweight_after_sec, 300);
    }

    #[test]
    fn normalizes_ranges() {
        let mut c = Config::default();
        c.auto_accept.delay_ms = [3000, 100];
        c.champ_select.lock_at_seconds_left = 0;
        c.app.lightweight_after_sec = -50;
        let c = c.normalized();
        assert_eq!(c.auto_accept.delay_ms, [100, 3000]);
        assert_eq!(c.champ_select.lock_at_seconds_left, 1);
        assert_eq!(c.app.lightweight_after_sec, -1);
    }

    #[test]
    fn roundtrip_camel_case() {
        let json = serde_json::to_value(Config::default()).unwrap();
        assert!(json["champSelect"]["lockMode"] == "beforeTimeout");
        assert!(json["app"]["lightweightAfterSec"] == 300);
    }
}
