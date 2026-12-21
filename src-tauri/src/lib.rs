mod autostart;
mod champions;
mod commands;
mod config;
mod engine;
mod lcu;
mod logging;
mod recorder;
mod settings;
mod state;
mod tray;
mod updater;
mod window;

use std::sync::Arc;

use tauri::{Manager, RunEvent, WindowEvent};
use tokio::sync::mpsc;

use crate::{
    config::ConfigStore, engine::Engine, recorder::Recorder, state::AppState, window::WindowManager,
};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        // 두 번째 실행 시 기존 창을 연다.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            window::show_main(app);
        }))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(updater::PendingUpdate::default())
        .invoke_handler(tauri::generate_handler![
            commands::get_snapshot,
            commands::get_champions,
            commands::get_config,
            commands::save_config,
            commands::set_toggle,
            commands::get_autostart,
            commands::set_autostart,
            updater::check_update,
            updater::install_update,
        ])
        .register_asynchronous_uri_scheme_protocol(champions::ASSET_SCHEME, champions::handle_asset)
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                window::on_close_requested(window, api);
            }
        })
        .setup(|app| {
            let log_dir = app.path().app_log_dir()?;
            logging::init(&log_dir);

            let store = ConfigStore::load(&app.path().app_config_dir()?);
            let config = store.get();
            let config_rx = store.subscribe();
            app.manage(store);
            app.manage(champions::ChampionStore::load(
                &app.path().app_data_dir()?,
                &app.path().app_cache_dir()?,
            ));
            app.manage(WindowManager::default());

            let state = Arc::new(AppState::new(app.handle().clone()));
            app.manage(state.clone());

            tray::create(app.handle(), &config, &state.status())?;
            // 시작 프로그램으로 켜졌으면 창 없이 트레이로만 시작한다.
            if !config.app.start_minimized && !autostart::launched_at_login() {
                window::create_main(app.handle())?;
            }

            let (tx, rx) = mpsc::channel(256);
            let engine = Engine::new(
                state.clone(),
                config_rx,
                tx.clone(),
                Recorder::from_env(&log_dir),
            );
            tauri::async_runtime::spawn(engine.run(rx));
            tauri::async_runtime::spawn(lcu::supervisor::run(state, tx));
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|_app, event| {
        // 창이 모두 사라져도(경량 모드) 트레이 앱으로 계속 실행한다.
        // 트레이 "종료"의 app.exit(0)은 code가 Some이므로 막지 않는다.
        if let RunEvent::ExitRequested {
            code: None, api, ..
        } = event
        {
            api.prevent_exit();
        }
    });
}
