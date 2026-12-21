//! 백엔드가 소유하는 앱 상태(단일 진실 원천). 프론트는 스냅샷 + 이벤트로 동기화한다.

use std::{
    collections::VecDeque,
    sync::RwLock,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::lcu::{
    http::LcuHttp,
    types::{ActionKind, Phase},
};

const MAX_LOGS: usize = 200;

pub mod events {
    pub const STATUS: &str = "status";
    pub const LOG: &str = "log";
    pub const CONFIG: &str = "config";
    pub const CHAMPIONS: &str = "champions";
    pub const UPDATE_PROGRESS: &str = "update-progress";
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
    /// 앱 실행 동안 늘어나기만 하는 번호 (프론트 목록 키)
    pub seq: u64,
    /// Unix epoch 밀리초
    pub ts: u64,
    pub level: LogLevel,
    pub message: String,
}

/// 자동 픽/밴이 마지막으로 한 일. 창을 열었을 때 "왜 안 됐지?"에 답하는 용도.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum OutcomeKind {
    /// 확정함
    Done,
    /// 조건이 맞지 않아 건너뜀 (큐, 후보 없음)
    Skipped,
    /// 사용자가 직접 골라 멈춤
    Manual,
    /// 요청 실패
    Failed,
}

/// 챔프 선택 안에서 지금 하는 일 (대시보드 진행 표시용).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ChampStage {
    /// 준비 단계와 밴 단계
    Ban,
    /// 밴이 모두 끝난 뒤 픽부터 게임 시작 전까지
    Pick,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Outcome {
    pub ts: u64,
    pub kind: OutcomeKind,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub connection: ConnectionState,
    pub phase: Option<Phase>,
    /// 챔프 선택 중일 때만 값이 있다
    pub champ_stage: Option<ChampStage>,
    pub last_pick: Option<Outcome>,
    pub last_ban: Option<Outcome>,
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
    next_seq: u64,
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
                    champ_stage: None,
                    last_pick: None,
                    last_ban: None,
                },
                logs: VecDeque::with_capacity(MAX_LOGS),
                next_seq: 0,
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
                s.champ_stage = None;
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

    pub fn set_champ_stage(&self, stage: Option<ChampStage>) {
        self.update_status(|s| {
            if s.champ_stage == stage {
                return false;
            }
            s.champ_stage = stage;
            true
        });
    }

    /// 자동 픽이나 밴의 마지막 결과를 기록한다.
    pub fn set_outcome(&self, target: ActionKind, kind: OutcomeKind, message: impl Into<String>) {
        let outcome = Outcome {
            ts: now_ms(),
            kind,
            message: message.into(),
        };
        self.update_status(|s| {
            match target {
                ActionKind::Pick => s.last_pick = Some(outcome),
                ActionKind::Ban => s.last_ban = Some(outcome),
                ActionKind::Other => return false,
            }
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
        let line = {
            let mut inner = self.inner.write().unwrap();
            let line = LogLine {
                seq: inner.next_seq,
                ts: now_ms(),
                level,
                message,
            };
            inner.next_seq += 1;
            if inner.logs.len() == MAX_LOGS {
                inner.logs.pop_front();
            }
            inner.logs.push_back(line.clone());
            line
        };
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
