//! 사용자 설정. `{app_config_dir}/config.json`에 저장한다.
//!
//! 엔진은 `watch::Receiver`로 항상 최신 설정을 읽는다(재시작 불필요).

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use serde::{Deserialize, Deserializer, Serialize};
use tokio::sync::watch;

pub const CONFIG_VERSION: u32 = 2;
/// 자동 수락·픽·밴 대기 시간 기본값(밀리초)
pub const DEFAULT_DELAY_MS: u32 = 250;
/// 대기 시간 상한(밀리초)
pub const MAX_DELAY_MS: u32 = 10_000;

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
    /// 매칭이 잡힌 뒤 수락하기까지 기다리는 시간(밀리초)
    #[serde(deserialize_with = "delay_ms_or_default")]
    pub delay_ms: u32,
}

impl AutoAccept {
    pub fn delay(&self) -> Duration {
        Duration::from_millis(self.delay_ms.into())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ChampSelect {
    pub pick_enabled: bool,
    pub ban_enabled: bool,
    pub queues: Vec<i32>,
    pub hover_during_planning: bool,
    /// 픽할 수 있게 된 뒤(차례, 준비 단계 의사 표시, 순서·라인 교환) 기다리는 시간(밀리초)
    pub pick_delay_ms: u32,
    /// 밴 차례가 온 뒤 확정하기까지 기다리는 시간(밀리초)
    pub ban_delay_ms: u32,
    pub picks: PerPosition,
    pub bans: PerPosition,
    /// 버전 1의 `enabled`(픽/밴 공통). 읽을 때만 쓰고 `normalized`에서 두 값으로 옮긴다.
    #[serde(rename = "enabled", skip_serializing)]
    pub legacy_enabled: Option<bool>,
}

impl ChampSelect {
    /// 자동 픽이나 자동 밴 중 하나라도 켜져 있는지.
    pub fn any_enabled(&self) -> bool {
        self.pick_enabled || self.ban_enabled
    }

    pub fn pick_delay(&self) -> Duration {
        Duration::from_millis(self.pick_delay_ms.into())
    }

    pub fn ban_delay(&self) -> Duration {
        Duration::from_millis(self.ban_delay_ms.into())
    }
}

/// 버전 1의 `autoAccept.delayMs`는 `[최소, 최대]` 배열이었다. 숫자가 아니면 기본값을 쓴다.
fn delay_ms_or_default<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(v.as_u64()
        .map_or(DEFAULT_DELAY_MS, |n| n.min(MAX_DELAY_MS.into()) as u32))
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
            delay_ms: DEFAULT_DELAY_MS,
        }
    }
}

impl Default for ChampSelect {
    fn default() -> Self {
        Self {
            // 픽/밴 목록을 비운 채로 켜 두면 아무 일도 하지 않으므로 기본값은 꺼짐
            pick_enabled: false,
            ban_enabled: false,
            // 일반(드래프트), 솔랭, 일반(블라인드), 자랭, 빠른 대전
            queues: vec![400, 420, 430, 440, 490],
            hover_during_planning: true,
            pick_delay_ms: DEFAULT_DELAY_MS,
            ban_delay_ms: DEFAULT_DELAY_MS,
            picks: PerPosition::default(),
            bans: PerPosition::default(),
            legacy_enabled: None,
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
    /// 옛 버전 값을 옮기고 범위를 벗어난 값을 보정한다.
    pub fn normalized(mut self) -> Self {
        self.version = CONFIG_VERSION;
        if let Some(on) = self.champ_select.legacy_enabled.take() {
            self.champ_select.pick_enabled = on;
            self.champ_select.ban_enabled = on;
        }
        self.app.lightweight_after_sec = self.app.lightweight_after_sec.max(-1);
        for ms in [
            &mut self.auto_accept.delay_ms,
            &mut self.champ_select.pick_delay_ms,
            &mut self.champ_select.ban_delay_ms,
        ] {
            *ms = (*ms).min(MAX_DELAY_MS);
        }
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
        assert!(!c.champ_select.pick_enabled);
        assert_eq!(c.app.lightweight_after_sec, 300);
        assert_eq!(c.auto_accept.delay_ms, DEFAULT_DELAY_MS);
        assert_eq!(c.champ_select.pick_delay_ms, DEFAULT_DELAY_MS);
        assert_eq!(c.champ_select.ban_delay_ms, DEFAULT_DELAY_MS);
    }

    #[test]
    fn migrates_v1_champ_select_enabled() {
        let v1 = r#"{"version":1,"autoAccept":{"enabled":true,"delayMs":[500,2000]},
            "champSelect":{"enabled":true,"lockMode":"instant","protectMyPick":true}}"#;
        let c = serde_json::from_str::<Config>(v1).unwrap().normalized();
        assert!(c.champ_select.pick_enabled && c.champ_select.ban_enabled);
        assert_eq!(c.version, CONFIG_VERSION);
        let json = serde_json::to_value(&c).unwrap();
        assert!(json["champSelect"].get("enabled").is_none());
        // 버전 1의 범위 배열은 버리고 기본값을 쓴다
        assert_eq!(c.auto_accept.delay_ms, DEFAULT_DELAY_MS);
        assert_eq!(json["autoAccept"]["delayMs"], DEFAULT_DELAY_MS);
    }

    #[test]
    fn normalizes_ranges() {
        let mut c = Config::default();
        c.app.lightweight_after_sec = -50;
        c.champ_select.pick_delay_ms = 60_000;
        let c = c.normalized();
        assert_eq!(c.app.lightweight_after_sec, -1);
        assert_eq!(c.champ_select.pick_delay_ms, MAX_DELAY_MS);
        assert_eq!(c.champ_select.ban_delay_ms, DEFAULT_DELAY_MS);
    }

    #[test]
    fn roundtrip_camel_case() {
        let json = serde_json::to_value(Config::default()).unwrap();
        assert!(json["champSelect"]["pickEnabled"] == false);
        assert!(json["app"]["lightweightAfterSec"] == 300);
        assert!(json["autoAccept"]["delayMs"] == 250);
        assert!(json["champSelect"]["pickDelayMs"] == 250);
        assert!(json["champSelect"]["banDelayMs"] == 250);
    }
}
