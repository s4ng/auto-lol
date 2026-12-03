//! 백엔드가 소유하는 앱 상태(단일 진실 원천). 프론트는 스냅샷 + 이벤트로 동기화한다.

use std::{
    collections::VecDeque,
    sync::RwLock,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::lcu::{http::LcuHttp, types::Phase};

const MAX_LOGS: usize = 200;

pub mod events {
    pub const STATUS: &str = "status";
    pub const LOG: &str = "log";
    pub const CONFIG: &str = "config";
    pub const CHAMPIONS: &str = "champions";
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum ConnectionState {
    Searching,
    Connecting { port: u16 },
    Connected { port: u16 },
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Info,
    Warn,
}

#[derive(Debug, Clone, Serialize)]
pub struct LogLine {
    /// Unix epoch 밀리초
    pub ts: u64,
    pub level: LogLevel,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Status {
    pub connection: ConnectionState,
    pub phase: Option<Phase>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Snapshot {
    #[serde(flatten)]
    pub status: Status,
    pub logs: Vec<LogLine>,
}

struct Inner {
    status: Status,
    logs: VecDeque<LogLine>,
}

pub struct AppState {
    app: AppHandle,
    inner: RwLock<Inner>,
    /// 현재 연결의 REST 클라이언트 (아이콘 프로토콜 등 엔진 밖에서 쓰는 용도)
    lcu: RwLock<Option<LcuHttp>>,
}

impl AppState {
    pub fn new(app: AppHandle) -> Self {
        Self {
            app,
            inner: RwLock::new(Inner {
                status: Status {
                    connection: ConnectionState::Searching,
                    phase: None,
                },
                logs: VecDeque::with_capacity(MAX_LOGS),
            }),
            lcu: RwLock::new(None),
        }
    }

    pub fn app(&self) -> &AppHandle {
        &self.app
    }

    pub fn lcu(&self) -> Option<LcuHttp> {
        self.lcu.read().unwrap().clone()
    }

    pub fn set_lcu(&self, http: Option<LcuHttp>) {
        *self.lcu.write().unwrap() = http;
    }

    pub fn status(&self) -> Status {
        self.inner.read().unwrap().status.clone()
    }

    pub fn snapshot(&self) -> Snapshot {
        let inner = self.inner.read().unwrap();
        Snapshot {
            status: inner.status.clone(),
            logs: inner.logs.iter().cloned().collect(),
        }
    }

    pub fn set_connection(&self, connection: ConnectionState) {
        self.update_status(|s| {
            if s.connection == connection {
                return false;
            }
            s.connection = connection;
            if !matches!(connection, ConnectionState::Connected { .. }) {
                s.phase = None;
            }
            true
        });
    }

    pub fn set_phase(&self, phase: Option<Phase>) {
        self.update_status(|s| {
            if s.phase == phase {
                return false;
            }
            s.phase = phase;
            true
        });
    }

    pub fn log_info(&self, message: impl Into<String>) {
        self.log(LogLevel::Info, message.into());
    }

    pub fn log_warn(&self, message: impl Into<String>) {
        self.log(LogLevel::Warn, message.into());
    }

    fn log(&self, level: LogLevel, message: String) {
        match level {
            LogLevel::Info => tracing::info!("{message}"),
            LogLevel::Warn => tracing::warn!("{message}"),
        }
        let line = LogLine {
            ts: now_ms(),
            level,
            message,
        };
        {
            let mut inner = self.inner.write().unwrap();
            if inner.logs.len() == MAX_LOGS {
                inner.logs.pop_front();
            }
            inner.logs.push_back(line.clone());
        }
        // 창이 없으면(경량 모드) 수신자가 없을 뿐 오류가 아니다.
        let _ = self.app.emit(events::LOG, line);
    }

    fn update_status(&self, f: impl FnOnce(&mut Status) -> bool) {
        let status = {
            let mut inner = self.inner.write().unwrap();
            if !f(&mut inner.status) {
                return;
            }
            inner.status.clone()
        };
        crate::tray::sync_status(&self.app, &status);
        let _ = self.app.emit(events::STATUS, status);
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
