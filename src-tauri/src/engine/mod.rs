//! 엔진 액터: 모든 LCU 이벤트를 한 태스크에서 순차 처리한다.
//!
//! 지연 작업(수락 딜레이 등)은 별도 태스크에서 잠든 뒤 `EngineMsg::Timer`로 돌아오며,
//! 세대 번호로 그 사이 상태가 바뀌었는지 확인한다.

mod ready_check;

use std::{sync::Arc, time::Duration};

use serde_json::Value;
use tokio::sync::{mpsc, watch};

use self::ready_check::{Outcome, ReadyCheck, Trigger};
use crate::{
    config::Config,
    lcu::{
        http::LcuHttp,
        types::{LcuEvent, Phase, uri},
    },
    recorder::Recorder,
    state::AppState,
};

pub enum EngineMsg {
    /// 연결 직후. REST로 현재 상태를 동기화한다.
    Connected(LcuHttp),
    Disconnected,
    Event(LcuEvent),
    Timer(Timer),
}

pub enum Timer {
    Accept(u64),
}

pub struct Engine {
    state: Arc<AppState>,
    config: watch::Receiver<Arc<Config>>,
    tx: mpsc::Sender<EngineMsg>,
    recorder: Option<Recorder>,
    http: Option<LcuHttp>,
    ready_check: ReadyCheck,
    /// 챔프 선택 로그 스팸 방지용: 마지막으로 본 타이머 단계
    last_cs_timer_phase: Option<String>,
}

impl Engine {
    pub fn new(
        state: Arc<AppState>,
        config: watch::Receiver<Arc<Config>>,
        tx: mpsc::Sender<EngineMsg>,
        recorder: Option<Recorder>,
    ) -> Self {
        if let Some(r) = &recorder {
            state.log_info(format!("이벤트 기록 중: {}", r.path().display()));
        }
        Self {
            state,
            config,
            tx,
            recorder,
            http: None,
            ready_check: ReadyCheck::default(),
            last_cs_timer_phase: None,
        }
    }

    pub async fn run(mut self, mut rx: mpsc::Receiver<EngineMsg>) {
        while let Some(msg) = rx.recv().await {
            match msg {
                EngineMsg::Connected(http) => {
                    self.http = Some(http);
                    self.sync().await;
                }
                EngineMsg::Disconnected => {
                    self.http = None;
                    self.last_cs_timer_phase = None;
                    self.ready_check.reset();
                    self.state.set_phase(None);
                }
                EngineMsg::Event(ev) => self.handle(ev),
                EngineMsg::Timer(t) => self.on_timer(t).await,
            }
        }
    }

    fn cfg(&self) -> Arc<Config> {
        self.config.borrow().clone()
    }

    /// 연결 직후 현재 상태를 REST로 읽어 이벤트처럼 처리한다
    /// (챔프 선택 도중 앱을 켠 경우 대비).
    async fn sync(&mut self) {
        let Some(http) = self.http.clone() else { return };
        for path in [uri::GAMEFLOW_PHASE, uri::READY_CHECK, uri::CHAMP_SELECT_SESSION] {
            match http.get(path).await {
                Ok(Some(data)) => self.handle(LcuEvent {
                    uri: path.to_string(),
                    event_type: "Sync".into(),
                    data,
                }),
                Ok(None) => {}
                Err(e) => self.state.log_warn(format!("초기 동기화 실패 {path}: {e}")),
            }
        }
    }

    fn handle(&mut self, ev: LcuEvent) {
        if let Some(r) = self.recorder.as_mut() {
            r.record(&ev);
        }
        match ev.uri.as_str() {
            uri::GAMEFLOW_PHASE => self.on_phase(&ev.data),
            uri::READY_CHECK => self.on_ready_check(&ev),
            uri::CHAMP_SELECT_SESSION => self.on_champ_select(&ev),
            _ => {}
        }
    }

    fn schedule(&self, delay: Duration, timer: Timer) {
        let tx = self.tx.clone();
        tokio::spawn(async move {
            tokio::time::sleep(delay).await;
            let _ = tx.send(EngineMsg::Timer(timer)).await;
        });
    }

    async fn on_timer(&mut self, timer: Timer) {
        match timer {
            Timer::Accept(generation) => {
                if !self.ready_check.is_current(generation) {
                    return; // 그 사이 ReadyCheck가 끝남
                }
                if !self.cfg().auto_accept.enabled {
                    self.state.log_info("자동 수락이 꺼져 있어 수락하지 않음");
                    return;
                }
                let Some(http) = self.http.clone() else { return };
                match ReadyCheck::accept(&http).await {
                    Ok(Outcome::Accepted) => self.state.log_info("매칭 수락 완료"),
                    Ok(Outcome::AlreadyResponded(r)) => {
                        self.state.log_info(format!("이미 응답함({r}), 수락 생략"))
                    }
                    Ok(Outcome::NotInProgress(s)) => {
                        self.state.log_info(format!("수락 대기가 끝남({s}), 수락 생략"))
                    }
                    Err(e) => self.state.log_warn(format!("매칭 수락 실패: {e:#}")),
                }
            }
        }
    }

    fn try_schedule_accept(&mut self) {
        if self.http.is_none() {
            return;
        }
        let cfg = self.cfg();
        if let Trigger::Schedule { delay, generation } = self.ready_check.trigger(&cfg.auto_accept)
        {
            self.state.log_info(format!(
                "매칭 발견: {:.1}초 후 자동 수락",
                delay.as_secs_f32()
            ));
            self.schedule(delay, Timer::Accept(generation));
        }
    }

    fn on_phase(&mut self, data: &Value) {
        let Ok(phase) = serde_json::from_value::<Phase>(data.clone()) else {
            return;
        };
        if phase == Phase::ReadyCheck {
            self.try_schedule_accept();
        } else {
            self.ready_check.reset();
        }
        if phase != Phase::ChampSelect {
            self.last_cs_timer_phase = None;
        }
        self.state.set_phase(Some(phase));
        self.state.log_info(format!("단계: {phase:?}"));
    }

    fn on_ready_check(&mut self, ev: &LcuEvent) {
        tracing::debug!("ready-check {}: {}", ev.event_type, ev.data);
        if ready_check::is_pending(&ev.data) {
            self.try_schedule_accept();
        }
    }

    fn on_champ_select(&mut self, ev: &LcuEvent) {
        if ev.event_type == "Delete" {
            self.last_cs_timer_phase = None;
            return;
        }
        let timer_phase = ev
            .data
            .pointer("/timer/phase")
            .and_then(Value::as_str)
            .map(str::to_owned);
        if timer_phase != self.last_cs_timer_phase {
            self.state.log_info(format!(
                "챔프 선택 단계: {}",
                timer_phase.as_deref().unwrap_or("?")
            ));
            self.last_cs_timer_phase = timer_phase;
        }
    }
}
