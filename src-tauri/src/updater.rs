//! GitHub 릴리스로 새 버전을 확인하고 설치한다.
//!
//! 릴리스마다 서명한 설치 파일과 `latest.json`(`scripts/make_latest_json.py`)을 올리고,
//! 앱은 `tauri.conf.json`의 `plugins.updater.endpoints`(최신 릴리스의 `latest.json`)를 읽는다.
//! 창이 열릴 때 프론트가 [`check_update`]를 부르고, 찾은 업데이트는 설치할 때까지 여기 둔다.

use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::state::events;

/// 마지막으로 확인한 새 버전 (없으면 `None`).
#[derive(Default)]
pub struct PendingUpdate(Mutex<Option<Update>>);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub current_version: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgress {
    pub downloaded: u64,
    pub total: Option<u64>,
}

/// 새 버전이 있으면 그 정보를 돌려준다.
#[tauri::command]
pub async fn check_update(
    app: AppHandle,
    pending: State<'_, PendingUpdate>,
) -> Result<Option<UpdateInfo>, String> {
    let update = async { app.updater()?.check().await }.await.map_err(|e| {
        tracing::warn!("업데이트 확인 실패: {e}");
        e.to_string()
    })?;
    let info = update.as_ref().map(|u| UpdateInfo {
        version: u.version.clone(),
        current_version: u.current_version.clone(),
    });
    if let Some(i) = &info {
        tracing::info!("새 버전 {} (지금 {})", i.version, i.current_version);
    }
    *pending.0.lock().unwrap() = update;
    Ok(info)
}

/// 새 버전을 내려받아 설치한다. 진행률은 `update-progress` 이벤트로 알린다.
///
/// Windows에서는 설치 프로그램을 띄운 뒤 앱이 바로 꺼지고, 설치가 끝나면 설치 프로그램이 앱을 다시 켠다.
#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    pending: State<'_, PendingUpdate>,
) -> Result<(), String> {
    let Some(update) = pending.0.lock().unwrap().clone() else {
        return Err("설치할 업데이트가 없습니다".into());
    };
    tracing::info!("업데이트 내려받기 시작: {}", update.version);

    let mut downloaded = 0u64;
    let mut reported = 0u64;
    update
        .download_and_install(
            |chunk, total| {
                downloaded += chunk as u64;
                // 조각마다 보내면 너무 잦으므로 1%(전체 크기를 모르면 256KB)마다 알린다.
                let step = total.map_or(256 * 1024, |t| (t / 100).max(1));
                if downloaded - reported >= step || Some(downloaded) == total {
                    reported = downloaded;
                    let _ = app.emit(
                        events::UPDATE_PROGRESS,
                        UpdateProgress { downloaded, total },
                    );
                }
            },
            || tracing::info!("업데이트 내려받기 완료, 설치 프로그램 실행"),
        )
        .await
        .map_err(|e| {
            tracing::warn!("업데이트 설치 실패: {e}");
            e.to_string()
        })?;
    // Windows가 아닌 곳에서만 여기까지 온다.
    app.restart()
}
