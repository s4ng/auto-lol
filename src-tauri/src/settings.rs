//! 설정 변경의 단일 진입점: 저장 → 트레이 체크 표시 동기화 → 프론트에 알림.

use std::sync::Arc;

use tauri::{AppHandle, Emitter, Manager};

use crate::{
    config::{Config, ConfigError, ConfigStore},
    state::events,
    tray,
};

pub fn update_config(
    app: &AppHandle,
    f: impl FnOnce(&mut Config),
) -> Result<Arc<Config>, ConfigError> {
    let config = app.state::<ConfigStore>().update(f)?;
    publish(app, &config);
    Ok(config)
}

pub fn replace_config(app: &AppHandle, config: Config) -> Result<Arc<Config>, ConfigError> {
    let config = app.state::<ConfigStore>().replace(config)?;
    publish(app, &config);
    Ok(config)
}

fn publish(app: &AppHandle, config: &Config) {
    tray::sync_config(app, config);
    let _ = app.emit(events::CONFIG, config);
}
