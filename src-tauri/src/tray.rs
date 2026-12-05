//! 시스템 트레이 아이콘과 메뉴.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{
    AppHandle, Manager, Wry,
    image::Image,
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent},
};

use tauri_plugin_notification::NotificationExt;

use crate::{
    config::Config,
    settings,
    state::{ConnectionState, Status},
    window,
};

const ID_AUTO_ACCEPT: &str = "auto-accept";
const ID_AUTO_PICK: &str = "auto-pick";
const ID_AUTO_BAN: &str = "auto-ban";
const ID_OPEN: &str = "open";
const ID_QUIT: &str = "quit";

/// 클라이언트에 연결되지 않았을 때 쓰는 회색 아이콘 (assets/icon-gray.svg에서 만든 64px PNG).
const GRAY_ICON: Image<'static> = tauri::include_image!("icons/tray-gray.png");

pub struct TrayHandles {
    tray: TrayIcon<Wry>,
    status: MenuItem<Wry>,
    auto_accept: CheckMenuItem<Wry>,
    auto_pick: CheckMenuItem<Wry>,
    auto_ban: CheckMenuItem<Wry>,
    /// 지금 컬러 아이콘을 보이고 있는지. 단계가 바뀔 때마다 아이콘을 다시 넣지 않으려고 둔다.
    colored: AtomicBool,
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
    let auto_pick = CheckMenuItem::with_id(
        app,
        ID_AUTO_PICK,
        "자동 픽",
        true,
        config.champ_select.pick_enabled,
        None::<&str>,
    )?;
    let auto_ban = CheckMenuItem::with_id(
        app,
        ID_AUTO_BAN,
        "자동 밴",
        true,
        config.champ_select.ban_enabled,
        None::<&str>,
    )?;
    let menu = Menu::with_items(
        app,
        &[
            &status_item,
            &PredefinedMenuItem::separator(app)?,
            &auto_accept,
            &auto_pick,
            &auto_ban,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, ID_OPEN, "열기", true, None::<&str>)?,
            &MenuItem::with_id(app, ID_QUIT, "종료", true, None::<&str>)?,
        ],
    )?;

    let tray = TrayIconBuilder::with_id("main")
        .icon(tray_icon(app, is_connected(status)))
        .tooltip(tooltip_text(status))
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            ID_AUTO_ACCEPT => toggle(app, |c| c.auto_accept.enabled = !c.auto_accept.enabled),
            ID_AUTO_PICK => toggle(app, |c| {
                c.champ_select.pick_enabled = !c.champ_select.pick_enabled
            }),
            ID_AUTO_BAN => toggle(app, |c| {
                c.champ_select.ban_enabled = !c.champ_select.ban_enabled
            }),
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
        auto_pick,
        auto_ban,
        colored: AtomicBool::new(is_connected(status)),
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
        let _ = h.auto_pick.set_checked(config.champ_select.pick_enabled);
        let _ = h.auto_ban.set_checked(config.champ_select.ban_enabled);
    }
}

pub fn sync_status(app: &AppHandle, status: &Status) {
    if let Some(h) = app.try_state::<TrayHandles>() {
        let _ = h.status.set_text(status_text(status));
        let _ = h.tray.set_tooltip(Some(tooltip_text(status)));
        let connected = is_connected(status);
        if h.colored.swap(connected, Ordering::Relaxed) != connected {
            let _ = h.tray.set_icon(Some(tray_icon(app, connected)));
            if connected {
                notify_connected(app);
            }
        }
    }
}

/// 클라이언트에 연결되면 작은 알림을 띄운다 (Windows에서는 알림 센터 토스트).
fn notify_connected(app: &AppHandle) {
    if let Err(e) = app
        .notification()
        .builder()
        .title("롤 연결됨")
        .body("자동 수락과 픽/밴이 동작합니다.")
        .show()
    {
        tracing::warn!("연결 알림 실패: {e}");
    }
}

fn is_connected(status: &Status) -> bool {
    matches!(status.connection, ConnectionState::Connected { .. })
}

/// 연결되면 원래(컬러) 아이콘, 아니면 회색 아이콘.
fn tray_icon(app: &AppHandle, connected: bool) -> Image<'static> {
    match app.default_window_icon() {
        Some(icon) if connected => icon.clone().to_owned(),
        _ => GRAY_ICON,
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
        "Auto LoL — {}",
        status_text(status).trim_start_matches(['○', '◐', '●', ' '])
    )
}
