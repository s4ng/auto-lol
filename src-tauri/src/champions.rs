//! 챔피언 목록(이름/ID) 캐시와 `lcu-asset://` 아이콘 프로토콜.
//!
//! 목록은 연결 시 LCU에서 받아 디스크에 저장하므로 클라이언트가 꺼져 있어도 GUI에서 편집할 수 있다.
//! 아이콘은 웹뷰 대신 백엔드가 LCU에서 받아(인증/인증서 처리) 디스크에 캐시한다.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::RwLock,
};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{
    AppHandle, Emitter, Manager, Runtime, UriSchemeContext, UriSchemeResponder,
    http::{Request, Response, StatusCode, header},
};

use crate::{lcu::http::LcuHttp, state::events};

pub const ASSET_SCHEME: &str = "lcu-asset";
const MAX_CHAMPION_ID: i32 = 10_000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Champion {
    pub id: i32,
    pub name: String,
    /// 영문 내부 이름 (예: `MonkeyKing`) — 영문 검색용
    pub alias: String,
}

pub struct ChampionStore {
    path: PathBuf,
    icon_dir: PathBuf,
    list: RwLock<Vec<Champion>>,
}

impl ChampionStore {
    pub fn load(data_dir: &Path, cache_dir: &Path) -> Self {
        let path = data_dir.join("champions.json");
        let list = fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        Self {
            path,
            icon_dir: cache_dir.join("icons"),
            list: RwLock::new(list),
        }
    }

    pub fn list(&self) -> Vec<Champion> {
        self.list.read().unwrap().clone()
    }

    /// LCU `champion-summary.json` 응답으로 갱신한다. 바뀌었으면 저장하고 `true`.
    pub fn update_from_summary(&self, summary: &Value) -> bool {
        let Some(arr) = summary.as_array() else {
            return false;
        };
        let mut list: Vec<Champion> = arr
            .iter()
            .filter_map(|c| {
                Some(Champion {
                    id: c.get("id")?.as_i64()? as i32,
                    name: c.get("name")?.as_str()?.to_string(),
                    alias: c.get("alias")?.as_str().unwrap_or_default().to_string(),
                })
            })
            // 모드 전용 변형(예: `Jade_Garen`, 60086)은 제외. 실제 챔피언 ID는 1000 미만이다.
            .filter(|c| c.id > 0 && c.id < MAX_CHAMPION_ID)
            .collect();
        list.sort_by(|a, b| a.name.cmp(&b.name));
        {
            let mut cur = self.list.write().unwrap();
            if *cur == list {
                return false;
            }
            *cur = list;
        }
        if let Some(dir) = self.path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        if let Err(e) = fs::write(
            &self.path,
            serde_json::to_vec(&self.list()).unwrap_or_default(),
        ) {
            tracing::warn!("챔피언 목록 저장 실패: {e}");
        }
        true
    }
}

/// 엔진이 챔피언 목록을 받았을 때 호출: 저장 + 프론트 알림.
pub fn publish_summary(app: &AppHandle, summary: &Value) {
    let store = app.state::<ChampionStore>();
    if store.update_from_summary(summary) {
        let _ = app.emit(events::CHAMPIONS, store.list());
    }
}

/// `lcu-asset://localhost/champion/{id}` → 챔피언 아이콘 PNG.
pub fn handle_asset<R: Runtime>(
    ctx: UriSchemeContext<'_, R>,
    req: Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let app = ctx.app_handle().clone();
    let path = req.uri().path().to_string();
    tauri::async_runtime::spawn(async move {
        let res = match parse_champion_id(&path) {
            Some(id) => champion_icon(&app, id).await,
            None => None,
        };
        let response = match res {
            Some(bytes) => Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, "image/png")
                .header(header::CACHE_CONTROL, "max-age=604800")
                .body(bytes),
            None => Response::builder()
                .status(StatusCode::NOT_FOUND)
                .body(Vec::new()),
        };
        responder.respond(response.expect("유효한 응답"));
    });
}

fn parse_champion_id(path: &str) -> Option<i32> {
    let id: i32 = path
        .strip_prefix("/champion/")?
        .trim_end_matches(".png")
        .parse()
        .ok()?;
    (id > 0).then_some(id)
}

async fn champion_icon<R: Runtime>(app: &AppHandle<R>, id: i32) -> Option<Vec<u8>> {
    let store = app.state::<ChampionStore>();
    let file = store.icon_dir.join(format!("{id}.png"));
    if let Ok(bytes) = tokio::fs::read(&file).await {
        return Some(bytes);
    }
    let http: LcuHttp = app
        .state::<std::sync::Arc<crate::state::AppState>>()
        .lcu()?;
    let bytes = http
        .get_bytes(&format!("/lol-game-data/assets/v1/champion-icons/{id}.png"))
        .await
        .ok()?;
    let _ = tokio::fs::create_dir_all(&store.icon_dir).await;
    let _ = tokio::fs::write(&file, &bytes).await;
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_asset_path() {
        assert_eq!(parse_champion_id("/champion/68"), Some(68));
        assert_eq!(parse_champion_id("/champion/68.png"), Some(68));
        assert_eq!(parse_champion_id("/champion/-1"), None);
        assert_eq!(parse_champion_id("/other/1"), None);
    }

    #[test]
    fn summary_update() {
        let dir = std::env::temp_dir().join(format!("auto-lol-test-{}", std::process::id()));
        let store = ChampionStore::load(&dir, &dir);
        let summary = serde_json::json!([
            {"id": -1, "name": "없음", "alias": "None"},
            {"id": 68, "name": "럼블", "alias": "Rumble"},
            {"id": 1, "name": "애니", "alias": "Annie"},
            {"id": 60001, "name": "애니", "alias": "Jade_Annie"}
        ]);
        assert!(store.update_from_summary(&summary));
        assert_eq!(
            store.list().iter().map(|c| c.id).collect::<Vec<_>>(),
            vec![68, 1] // 이름순: 럼블, 애니
        );
        assert!(!store.update_from_summary(&summary)); // 변경 없음
        let _ = fs::remove_dir_all(dir);
    }
}
