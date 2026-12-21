//! 엔진 액터: 모든 LCU 이벤트를 한 태스크에서 순차 처리한다.
//!
//! 지연 작업(수락 딜레이, 픽·밴 딜레이)은 별도 태스크에서 잠든 뒤 `EngineMsg::Timer`로 돌아오며,
//! 세대 번호로 그 사이 상태가 바뀌었는지 확인한다.

mod candidate;
mod champ_select;
mod ready_check;

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use tokio::sync::{mpsc, watch};

use self::{
    champ_select::{ChampSelect, Command, Lists, kind_label},
    ready_check::{Outcome, ReadyCheck, Trigger},
};
use crate::{
    config::Config,
    lcu::{
        http::LcuHttp,
        types::{LcuEvent, Phase, Session, phase_label, timer_phase_label, uri},
    },
    recorder::Recorder,
    state::{AppState, OutcomeKind},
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
    /// 지연 중인 픽·밴 동작을 위해 마지막 세션을 다시 평가 (챔프 선택 세대 번호)
    ChampSelect(u64),
}

pub struct Engine {
    state: Arc<AppState>,
    config: watch::Receiver<Arc<Config>>,
    tx: mpsc::Sender<EngineMsg>,
    recorder: Option<Recorder>,
    http: Option<LcuHttp>,
    ready_check: ReadyCheck,
    champ_select: ChampSelect,
    /// 이번 챔프 선택의 pickable/bannable (챔프 선택마다 한 번 조회)
    lists: Option<Lists>,
    /// 챔피언 ID → 이름 (로그용)
    champions: HashMap<i32, String>,
    /// 챔프 선택 로그 스팸 방지용: 마지막으로 본 타이머 단계
    last_cs_timer_phase: Option<String>,
    /// 재평가용 마지막 세션
    last_session: Option<Session>,
    /// 챔프 선택이 끝날 때마다 올려서 예약된 재평가를 무효화한다
    cs_generation: u64,
}

impl Engine {
    pub fn new(
        state: Arc<AppState>,
        config: watch::Receiver<Arc<Config>>,
        tx: mpsc::Sender<EngineMsg>,
        recorder: Option<Recorder>,
    ) -> Self {
        if let Some(r) = &recorder {
            tracing::info!("이벤트 기록 중: {}", r.path().display());
        }
        Self {
            state,
            config,
            tx,
            recorder,
            http: None,
            ready_check: ReadyCheck::default(),
            champ_select: ChampSelect::default(),
            lists: None,
            champions: HashMap::new(),
            last_cs_timer_phase: None,
            last_session: None,
            cs_generation: 0,
        }
    }

    pub async fn run(mut self, mut rx: mpsc::Receiver<EngineMsg>) {
        while let Some(msg) = rx.recv().await {
            match msg {
                EngineMsg::Connected(http) => {
                    self.state.set_lcu(Some(http.clone()));
                    self.http = Some(http);
                    self.load_champions().await;
                    self.sync().await;
                }
                EngineMsg::Disconnected => {
                    self.state.set_lcu(None);
                    self.http = None;
                    self.ready_check.reset();
                    self.end_champ_select();
                    self.state.set_phase(None);
                }
                EngineMsg::Event(ev) => self.handle(ev).await,
                EngineMsg::Timer(t) => self.on_timer(t).await,
            }
        }
    }

    fn cfg(&self) -> Arc<Config> {
        self.config.borrow().clone()
    }

    fn champ_name(&self, id: i32) -> String {
        self.champions
            .get(&id)
            .cloned()
            .unwrap_or_else(|| format!("#{id}"))
    }

    async fn load_champions(&mut self) {
        let Some(http) = self.http.clone() else {
            return;
        };
        match http.get(uri::CHAMPION_SUMMARY).await {
            Ok(Some(summary @ Value::Array(_))) => {
                crate::champions::publish_summary(self.state.app(), &summary);
                let Value::Array(list) = summary else {
                    unreachable!()
                };
                self.champions = list
                    .iter()
                    .filter_map(|c| {
                        let id = c.get("id")?.as_i64()? as i32;
                        let name = c.get("name")?.as_str()?.to_string();
                        (id > 0).then_some((id, name))
                    })
                    .collect();
                tracing::debug!("챔피언 {}개 로드", self.champions.len());
            }
            Ok(_) => tracing::warn!("챔피언 목록 형식이 예상과 다름"),
            Err(e) => tracing::warn!("챔피언 목록 조회 실패: {e}"),
        }
    }

    /// 연결 직후 현재 상태를 REST로 읽어 이벤트처럼 처리한다
    /// (챔프 선택 도중 앱을 켠 경우 대비).
    async fn sync(&mut self) {
        let Some(http) = self.http.clone() else {
            return;
        };
        for path in [
            uri::GAMEFLOW_PHASE,
            uri::READY_CHECK,
            uri::CHAMP_SELECT_SESSION,
        ] {
            match http.get(path).await {
                Ok(Some(data)) => {
                    self.handle(LcuEvent {
                        uri: path.to_string(),
                        event_type: "Sync".into(),
                        data,
                    })
                    .await
                }
                Ok(None) => {}
                Err(e) => tracing::warn!("초기 동기화 실패 {path}: {e}"),
            }
        }
    }

    async fn handle(&mut self, ev: LcuEvent) {
        if let Some(r) = self.recorder.as_mut() {
            r.record(&ev);
        }
        match ev.uri.as_str() {
            uri::GAMEFLOW_PHASE => self.on_phase(&ev.data),
            uri::READY_CHECK => self.on_ready_check(&ev),
            uri::CHAMP_SELECT_SESSION => self.on_champ_select(ev).await,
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
            Timer::Accept(generation) => self.on_accept_due(generation).await,
            Timer::ChampSelect(generation) => {
                if generation == self.cs_generation {
                    self.evaluate_champ_select().await;
                }
            }
        }
    }

    // ---- 자동 수락 ----

    async fn on_accept_due(&mut self, generation: u64) {
        if !self.ready_check.is_current(generation) {
            return; // 그 사이 ReadyCheck가 끝남
        }
        if !self.cfg().auto_accept.enabled {
            self.state
                .log_info("자동 수락이 꺼져 있어 수락하지 않았습니다");
            return;
        }
        let Some(http) = self.http.clone() else {
            return;
        };
        match ReadyCheck::accept(&http).await {
            Ok(Outcome::Accepted) => self.state.log_info("매칭을 수락했습니다"),
            Ok(Outcome::AlreadyResponded(r)) => {
                tracing::info!("이미 응답함({r}), 수락 생략");
                self.state
                    .log_info("이미 직접 응답해서 자동 수락은 건너뛰었습니다")
            }
            Ok(Outcome::NotInProgress(s)) => self.state.log_info({
                tracing::info!("수락 대기 종료 상태: {s}");
                "수락 시간이 끝나 자동 수락을 건너뛰었습니다"
            }),
            Err(e) => {
                tracing::warn!("매칭 수락 실패: {e:#}");
                self.state
                    .log_warn("매칭을 수락하지 못했습니다. 클라이언트에서 직접 수락해 주세요")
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
            self.state.log_info(if delay.is_zero() {
                "매칭 발견: 바로 자동 수락".to_string()
            } else {
                format!("매칭 발견: {}초 후 자동 수락", secs_label(delay))
            });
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
            self.end_champ_select();
        }
        self.state.set_phase(Some(phase));
        self.state.log_info(format!("단계: {}", phase_label(phase)));
    }

    fn on_ready_check(&mut self, ev: &LcuEvent) {
        if ready_check::is_pending(&ev.data) {
            self.try_schedule_accept();
        }
    }

    // ---- 챔프 선택 ----

    fn end_champ_select(&mut self) {
        self.champ_select.reset();
        self.lists = None;
        self.last_cs_timer_phase = None;
        self.last_session = None;
        self.cs_generation += 1;
        self.state.set_champ_stage(None);
    }

    async fn on_champ_select(&mut self, ev: LcuEvent) {
        // Delete에도 빈 세션이 실려 오므로 eventType으로 판단
        if ev.event_type == "Delete" {
            self.end_champ_select();
            return;
        }
        let session: Session = match serde_json::from_value(ev.data) {
            Ok(s) => s,
            Err(e) => {
                tracing::debug!("세션 파싱 실패: {e}");
                return;
            }
        };

        if session.timer.phase != self.last_cs_timer_phase.as_deref().unwrap_or_default() {
            self.state.log_info(format!(
                "챔프 선택 단계: {}",
                timer_phase_label(&session.timer.phase)
            ));
            self.last_cs_timer_phase = Some(session.timer.phase.clone());
        }

        self.state
            .set_champ_stage(Some(champ_select::stage(&session)));
        self.last_session = Some(session);
        self.evaluate_champ_select().await;
    }

    /// 마지막 세션으로 결정 로직을 돌려 나온 동작을 실행한다.
    async fn evaluate_champ_select(&mut self) {
        let Some(session) = self.last_session.clone() else {
            return;
        };
        let cfg = self.cfg();
        if !cfg.champ_select.any_enabled() {
            return;
        }
        if self.lists.is_none() {
            self.lists = Some(self.fetch_lists().await);
        }
        let lists = self.lists.clone().unwrap_or_default();
        let cmds =
            self.champ_select
                .on_session(&session, &cfg.champ_select, &lists, Instant::now());
        self.execute(cmds).await;
    }

    async fn fetch_lists(&self) -> Lists {
        let Some(http) = self.http.clone() else {
            return Lists::default();
        };
        let get = |path: &'static str| {
            let http = http.clone();
            async move {
                match http.get(path).await {
                    Ok(Some(v)) => parse_id_list(&v),
                    Ok(None) => None,
                    Err(e) => {
                        tracing::warn!("{path} 조회 실패: {e}");
                        None
                    }
                }
            }
        };
        let (pickable, bannable) = tokio::join!(get(uri::PICKABLE), get(uri::BANNABLE));
        Lists { pickable, bannable }
    }

    async fn execute(&mut self, cmds: Vec<Command>) {
        for cmd in cmds {
            match cmd {
                Command::Recheck { after } => {
                    self.schedule(after, Timer::ChampSelect(self.cs_generation))
                }
                Command::Report {
                    targets,
                    kind,
                    text,
                } => {
                    self.state.log_info(text.clone());
                    for t in targets {
                        self.state.set_outcome(t, kind, text.clone());
                    }
                }
                Command::Log(text) => self.state.log_info(text),
                Command::Hover {
                    action_id,
                    kind,
                    champion_id,
                } => {
                    let body = json!({ "championId": champion_id });
                    match self.patch_action(action_id, &body).await {
                        Ok(()) => self.state.log_info(format!(
                            "{} 선택: {}",
                            kind_label(kind),
                            self.champ_name(champion_id)
                        )),
                        Err(e) => self.fail(action_id, kind_label(kind), e),
                    }
                }
                Command::Lock {
                    action_id,
                    kind,
                    champion_id,
                } => {
                    let body = json!({ "championId": champion_id, "completed": true });
                    match self.patch_action(action_id, &body).await {
                        Ok(()) => {
                            let text = format!(
                                "{} 확정: {}",
                                kind_label(kind),
                                self.champ_name(champion_id)
                            );
                            self.state.log_info(text.clone());
                            self.state.set_outcome(kind, OutcomeKind::Done, text);
                        }
                        Err(e) => {
                            self.state.set_outcome(
                                kind,
                                OutcomeKind::Failed,
                                format!(
                                    "{} 확정 요청이 실패했습니다. 다시 시도합니다",
                                    kind_label(kind)
                                ),
                            );
                            self.fail(action_id, kind_label(kind), e);
                        }
                    }
                }
            }
        }
    }

    async fn patch_action(&self, action_id: i64, body: &Value) -> anyhow::Result<()> {
        let http = self
            .http
            .clone()
            .ok_or_else(|| anyhow::anyhow!("연결 안 됨"))?;
        http.patch(&uri::action(action_id), body).await?;
        Ok(())
    }

    fn fail(&mut self, action_id: i64, label: &str, e: anyhow::Error) {
        self.champ_select.on_failure(action_id);
        tracing::warn!("{label} 요청 실패: {e:#}");
        self.state
            .log_warn(format!("{label} 요청이 롤 클라이언트에서 거부되었습니다"));
    }
}

/// 초 단위로 쓰되 끝의 0은 뺀다 (0.25, 1.5, 2).
fn secs_label(d: Duration) -> String {
    let s = format!("{:.2}", d.as_secs_f64());
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// pickable/bannable 응답을 ID 집합으로 바꾼다. `None`이면 제한 없음.
///
/// 클라이언트가 밴 단계에서도 bannable을 `[-1]`로 돌려주는 경우가 있다(2026-12 실측).
/// 양수 ID가 하나도 없으면 목록이 유효하지 않은 것으로 보고 제한하지 않는다.
fn parse_id_list(v: &Value) -> Option<HashSet<i32>> {
    let ids: HashSet<i32> = v
        .as_array()?
        .iter()
        .filter_map(|v| v.as_i64())
        .filter(|&n| n > 0)
        .map(|n| n as i32)
        .collect();
    (!ids.is_empty()).then_some(ids)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secs_label_trims_zeros() {
        assert_eq!(secs_label(Duration::from_millis(250)), "0.25");
        assert_eq!(secs_label(Duration::from_millis(1500)), "1.5");
        assert_eq!(secs_label(Duration::from_secs(2)), "2");
    }

    #[test]
    fn id_list_without_positive_ids_means_no_restriction() {
        assert_eq!(parse_id_list(&json!([-1])), None);
        assert_eq!(parse_id_list(&json!([])), None);
        assert_eq!(parse_id_list(&json!(null)), None);
        assert_eq!(
            parse_id_list(&json!([-1, 83, 54])),
            Some(HashSet::from([83, 54]))
        );
    }
}
