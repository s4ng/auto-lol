//! 메인 창과 경량 모드.
//!
//! 창 닫기 → 숨김 → `lightweightAfterSec` 경과 → WebView 파괴(경량 모드).
//! 다시 열면 숨김 상태는 즉시 표시, 경량 모드는 창을 새로 만든다.

use std::{
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

use tauri::{AppHandle, CloseRequestApi, Manager, WebviewWindow, WebviewWindowBuilder, Window};

use crate::config::ConfigStore;

pub const MAIN: &str = "main";

/// 진행 중인 경량 모드 전환 타이머를 무효화하기 위한 세대 번호.
#[derive(Default)]
pub struct WindowManager {
    generation: AtomicU64,
}

impl WindowManager {
    fn bump(&self) -> u64 {
        self.generation.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn is_current(&self, generation: u64) -> bool {
        self.generation.load(Ordering::SeqCst) == generation
    }
}

/// 메인 창을 보여준다. 경량 모드(창 없음)면 새로 만든다.
pub fn show_main(app: &AppHandle) {
    app.state::<WindowManager>().bump(); // 대기 중인 경량 전환 취소

    let window = match app.get_webview_window(MAIN) {
        Some(w) => w,
        None => match create_main(app) {
            Ok(w) => {
                tracing::info!("경량 모드 해제: 창 생성");
                w
            }
            Err(e) => {
                tracing::error!("창 생성 실패: {e}");
                return;
            }
        },
    };
    let _ = window.show();
    let _ = window.unminimize();
    let _ = window.set_focus();
}

pub fn create_main(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|w| w.label == MAIN)
        .cloned()
        .expect("tauri.conf.json에 main 창 설정이 있어야 한다");
    WebviewWindowBuilder::from_config(app, &config)?.build()
}

/// 창 닫기(X)를 가로채 숨기고 경량 모드 전환을 예약한다.
pub fn on_close_requested(window: &Window, api: &CloseRequestApi) {
    if window.label() != MAIN {
        return;
    }
    api.prevent_close();
    let _ = window.hide();

    let app = window.app_handle().clone();
    let after = app.state::<ConfigStore>().get().app.lightweight_after_sec;
    let generation = app.state::<WindowManager>().bump();

    match after {
        s if s < 0 => {} // 경량 모드 사용 안 함
        0 => enter_lightweight(&app),
        s => {
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_secs(s as u64)).await;
                if app.state::<WindowManager>().is_current(generation) {
                    enter_lightweight(&app);
                }
            });
        }
    }
}

fn enter_lightweight(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(MAIN) {
        // 창이 다시 보이는 중이면 전환하지 않는다.
        if w.is_visible().unwrap_or(false) {
            return;
        }
        match w.destroy() {
            Ok(()) => tracing::info!("경량 모드 진입: WebView 해제"),
            Err(e) => tracing::warn!("경량 모드 진입 실패: {e}"),
        }
    }
}
