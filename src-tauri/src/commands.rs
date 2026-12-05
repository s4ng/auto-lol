use std::sync::Arc;

use serde::Deserialize;
use tauri::{AppHandle, State};

use crate::{
    autostart,
    champions::{Champion, ChampionStore},
    config::{Config, ConfigStore},
    settings,
    state::{AppState, Snapshot},
};

#[tauri::command]
pub fn get_snapshot(state: State<'_, Arc<AppState>>) -> Snapshot {
    state.snapshot()
}

#[tauri::command]
pub fn get_champions(store: State<'_, ChampionStore>) -> Vec<Champion> {
    store.list()
}

#[tauri::command]
pub fn get_config(store: State<'_, ConfigStore>) -> Config {
    (*store.get()).clone()
}

#[tauri::command]
pub fn save_config(app: AppHandle, config: Config) -> Result<Config, String> {
    settings::replace_config(&app, config)
        .map(|c| (*c).clone())
        .map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Toggle {
    AutoAccept,
    AutoPick,
    AutoBan,
}

#[tauri::command]
pub fn set_toggle(app: AppHandle, kind: Toggle, on: bool) -> Result<Config, String> {
    settings::update_config(&app, |c| match kind {
        Toggle::AutoAccept => c.auto_accept.enabled = on,
        Toggle::AutoPick => c.champ_select.pick_enabled = on,
        Toggle::AutoBan => c.champ_select.ban_enabled = on,
    })
    .map(|c| (*c).clone())
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_autostart() -> bool {
    autostart::is_enabled()
}

#[tauri::command]
pub fn set_autostart(on: bool) -> Result<bool, String> {
    autostart::set(on).map_err(|e| {
        tracing::warn!("시작 프로그램 등록 변경 실패: {e}");
        e.to_string()
    })?;
    Ok(autostart::is_enabled())
}
