//! 시스템 트레이 아이콘과 메뉴.

use tauri::{
    AppHandle, Manager, Wry,
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent},
};

use crate::{
    config::Config,
    settings,
    state::{ConnectionState, Status},
    window,
};

const ID_AUTO_ACCEPT: &str = "auto-accept";
const ID_CHAMP_SELECT: &str = "champ-select";
const ID_OPEN: &str = "open";
const ID_QUIT: &str = "quit";

pub struct TrayHandles {
    tray: TrayIcon<Wry>,
    status: MenuItem<Wry>,
    auto_accept: CheckMenuItem<Wry>,
    champ_select: CheckMenuItem<Wry>,
}

pub fn create(app: &AppHandle, config: &Config, status: &Status) -> tauri::Result<()> {
    let status_item = MenuItem::with_id(app, "status", status_text(status), false, None::<&str>)?;
    let auto_accept = CheckMenuItem::with_id(
        app,
        ID_AUTO_ACCEPT,
        "자동 수락",
        true,
        config.auto_accept.enabled,
        None::<&str>,
    )?;
    let champ_select = CheckMenuItem::with_id(
        app,
        ID_CHAMP_SELECT,
        "자동 픽/밴",
        true,
        config.champ_select.enabled,
        None::<&str>,
    )?;
    let menu = Menu::with_items(
        app,
        &[
            &status_item,
            &PredefinedMenuItem::separator(app)?,
            &auto_accept,
            &champ_select,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, ID_OPEN, "열기", true, None::<&str>)?,
            &MenuItem::with_id(app, ID_QUIT, "종료", true, None::<&str>)?,
        ],
    )?;

    let tray = TrayIconBuilder::with_id("main")
        .icon(app.default_window_icon().expect("기본 아이콘").clone())
        .tooltip(tooltip_text(status))
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            ID_AUTO_ACCEPT => toggle(app, |c| c.auto_accept.enabled = !c.auto_accept.enabled),
            ID_CHAMP_SELECT => toggle(app, |c| c.champ_select.enabled = !c.champ_select.enabled),
            ID_OPEN => window::show_main(app),
            ID_QUIT => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                window::show_main(tray.app_handle());
            }
        })
        .build(app)?;

    app.manage(TrayHandles {
        tray,
        status: status_item,
        auto_accept,
        champ_select,
    });
    Ok(())
}

fn toggle(app: &AppHandle, f: impl FnOnce(&mut Config)) {
    if let Err(e) = settings::update_config(app, f) {
        tracing::error!("{e}");
        // 저장 실패 시 체크 표시를 실제 설정으로 되돌린다.
        sync_config(app, &app.state::<crate::config::ConfigStore>().get());
    }
}

/// 설정 변경을 체크 표시에 반영한다 (CheckMenuItem은 클릭 시 스스로 토글되므로 항상 덮어쓴다).
pub fn sync_config(app: &AppHandle, config: &Config) {
    if let Some(h) = app.try_state::<TrayHandles>() {
        let _ = h.auto_accept.set_checked(config.auto_accept.enabled);
        let _ = h.champ_select.set_checked(config.champ_select.enabled);
    }
}

pub fn sync_status(app: &AppHandle, status: &Status) {
    if let Some(h) = app.try_state::<TrayHandles>() {
        let _ = h.status.set_text(status_text(status));
        let _ = h.tray.set_tooltip(Some(tooltip_text(status)));
    }
}

fn status_text(status: &Status) -> String {
    match status.connection {
        ConnectionState::Searching => "○ 클라이언트 찾는 중".into(),
        ConnectionState::Connecting { .. } => "◐ 연결 중".into(),
        ConnectionState::Connected { .. } => match status.phase {
            Some(p) => format!("● 연결됨 · {}", crate::lcu::types::phase_label(p)),
            None => "● 연결됨".into(),
        },
    }
}

fn tooltip_text(status: &Status) -> String {
    format!(
        "auto-lol — {}",
        status_text(status).trim_start_matches(['○', '◐', '●', ' '])
    )
}
