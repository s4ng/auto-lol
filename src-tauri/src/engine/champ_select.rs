//! 챔프 선택 자동화의 결정 로직.
//!
//! 세션 이벤트마다 전체 상태를 다시 보고 실행할 [`Command`] 목록을 돌려준다.
//! REST 호출은 엔진이 하므로 여기서는 I/O가 없고, 기록된 세션으로 재생 테스트할 수 있다.
//!
//! 픽·밴 확정과 픽 의사 표시는 할 수 있게 된 순간부터 설정한 대기 시간(픽, 밴 따로)만큼
//! 기다렸다가 한다. 기다리는 동안은 [`Command::Recheck`]로 엔진에 다시 평가를 요청한다.
//!
//! 픽 순서나 라인이 바뀌면(교환) 새 자리의 액션을 이어받아 바로 다시 고르고,
//! 확정은 바뀐 때부터 다시 대기 시간 뒤에 한다.

use std::{
    collections::{HashMap, HashSet},
    time::{Duration, Instant},
};

use super::candidate::{self, Board};
use crate::{
    config::ChampSelect as Cfg,
    lcu::types::{Action, ActionKind, Session, position_label, queue_label},
    state::{ChampStage, OutcomeKind},
};

/// 같은 액션에서 연속 실패하면 그 액션은 포기한다(무한 재시도 방지).
const MAX_FAILURES: u8 = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// 선택만 하고 확정하지 않음 (준비 단계의 픽 의사 표시)
    Hover {
        action_id: i64,
        kind: ActionKind,
        champion_id: i32,
    },
    /// 선택 후 확정
    Lock {
        action_id: i64,
        kind: ActionKind,
        champion_id: i32,
    },
    /// 로그에 남기고, `targets`(픽/밴)의 마지막 결과로도 기록한다.
    Report {
        targets: Vec<ActionKind>,
        kind: OutcomeKind,
        text: String,
    },
    /// 로그에만 남긴다.
    Log(String),
    /// 이 시간 뒤 마지막 세션으로 다시 평가해 달라 (지연 중인 동작이 있음)
    Recheck { after: Duration },
}

/// 지연을 재는 단위: 같은 액션이라도 의사 표시와 확정은 따로 잰다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Stage {
    Hover,
    Lock,
}

#[derive(Debug, Default)]
struct Memo {
    /// 이 액션에 엔진이 넣었던 챔피언들 (사용자 개입 판별용)
    history: Vec<i32>,
    /// 마지막으로 요청한 챔피언 (응답 전 중복 요청 방지)
    last_set: Option<i32>,
    manual: bool,
    lock_requested: bool,
    no_candidate_noted: bool,
    failures: u8,
}

/// pickable/bannable 목록. 조회 실패 시 `None`(제한 없음).
#[derive(Debug, Default, Clone)]
pub struct Lists {
    pub pickable: Option<HashSet<i32>>,
    pub bannable: Option<HashSet<i32>>,
}

/// 지난 평가 때 내 자리. 픽 순서 교환이면 셀이, 라인 교환이면 포지션이 바뀐다.
#[derive(Debug, Clone)]
struct Seat {
    cell_id: i64,
    position: String,
    /// 미완료 액션 (종류, ID)
    open: Vec<(ActionKind, i64)>,
}

impl Seat {
    fn of(s: &Session) -> Self {
        Self {
            cell_id: s.local_player_cell_id,
            position: s
                .me()
                .map(|m| m.assigned_position.clone())
                .unwrap_or_default(),
            open: s.my_open_actions().map(|a| (a.kind, a.id)).collect(),
        }
    }
}

#[derive(Default)]
pub struct ChampSelect {
    memos: HashMap<i64, Memo>,
    queue_noted: Option<i32>,
    /// (액션, 단계)별로 동작해도 되는 시각
    due_at: HashMap<(i64, Stage), Instant>,
    seat: Option<Seat>,
}

impl ChampSelect {
    /// 챔프 선택이 끝났을 때(Delete, 단계 이탈).
    pub fn reset(&mut self) {
        self.memos.clear();
        self.queue_noted = None;
        self.due_at.clear();
        self.seat = None;
    }

    /// 지연이 지났는지 확인한다. 처음 보는 (액션, 단계)면 `delay` 뒤로 정하고 재평가를 요청한다.
    fn due(
        &mut self,
        a: &Action,
        stage: Stage,
        delay: Duration,
        now: Instant,
        out: &mut Vec<Command>,
    ) -> bool {
        let at = *self.due_at.entry((a.id, stage)).or_insert_with(|| {
            if !delay.is_zero() {
                out.push(Command::Recheck { after: delay });
            }
            now + delay
        });
        now >= at
    }

    /// (액션, 단계)를 `at`보다 먼저 하지 않도록 미룬다.
    fn defer(&mut self, key: (i64, Stage), at: Instant, now: Instant, out: &mut Vec<Command>) {
        let due = self.due_at.entry(key).or_insert(now);
        if *due < at {
            *due = at;
            out.push(Command::Recheck { after: at - now });
        }
    }

    /// 픽 순서나 라인이 바뀌었으면 새 자리의 액션을 이어받는다.
    ///
    /// 새 액션에 이미 있는 챔피언(교환 전 내 선택이나 상대가 고르던 챔피언)은 사용자가
    /// 고른 것이 아니므로 직접 선택으로 보지 않는다. 교환 전에 직접 골랐다면 그 상태는 이어간다.
    /// 다시 고르기는 바로 한다. 지금 내 차례면 확정은 바뀐 때부터 대기 시간 뒤에 하고,
    /// 아직 차례가 아니면 차례가 왔을 때부터 대기 시간을 잰다.
    fn follow_seat(&mut self, s: &Session, cfg: &Cfg, now: Instant, out: &mut Vec<Command>) {
        let seat = Seat::of(s);
        let Some(prev) = self.seat.replace(seat.clone()) else {
            return;
        };
        let order_changed = prev.cell_id >= 0 && prev.cell_id != seat.cell_id;
        let lane_changed = !prev.position.is_empty() && prev.position != seat.position;
        if !order_changed && !lane_changed {
            return;
        }

        out.push(Command::Log(if lane_changed {
            format!(
                "라인이 바뀌었습니다: {} → {}",
                position_label(&prev.position),
                position_label(&seat.position)
            )
        } else {
            "픽 순서가 바뀌었습니다".into()
        }));

        for a in s.my_open_actions() {
            let old = prev
                .open
                .iter()
                .find(|(k, _)| *k == a.kind)
                .and_then(|(_, id)| self.memos.remove(id))
                .unwrap_or_default();
            let mut m = Memo {
                history: old.history,
                manual: old.manual,
                lock_requested: old.lock_requested,
                ..Memo::default()
            };
            if a.champion_id > 0 {
                m.history.push(a.champion_id);
            }
            self.memos.insert(a.id, m);
            self.due_at.insert((a.id, Stage::Hover), now);
            if a.is_in_progress && s.timer.phase == "BAN_PICK" {
                let delay = delay_of(cfg, a.kind);
                self.due_at.insert((a.id, Stage::Lock), now + delay);
                if !delay.is_zero() {
                    out.push(Command::Recheck { after: delay });
                }
            } else {
                self.due_at.remove(&(a.id, Stage::Lock));
            }
        }
    }

    /// REST 요청이 실패했을 때.
    pub fn on_failure(&mut self, action_id: i64) {
        let m = self.memos.entry(action_id).or_default();
        m.failures += 1;
        m.last_set = None;
        m.lock_requested = false;
    }

    fn eligible(s: &Session, cfg: &Cfg) -> bool {
        cfg.any_enabled() && !s.is_custom_game && cfg.queues.contains(&s.queue_id)
    }

    pub fn on_session(
        &mut self,
        s: &Session,
        cfg: &Cfg,
        lists: &Lists,
        now: Instant,
    ) -> Vec<Command> {
        let mut out = Vec::new();
        if cfg.any_enabled()
            && !cfg.queues.contains(&s.queue_id)
            && self.queue_noted != Some(s.queue_id)
        {
            self.queue_noted = Some(s.queue_id);
            let targets = [
                (cfg.pick_enabled, ActionKind::Pick),
                (cfg.ban_enabled, ActionKind::Ban),
            ]
            .into_iter()
            .filter_map(|(on, k)| on.then_some(k))
            .collect();
            out.push(Command::Report {
                targets,
                kind: OutcomeKind::Skipped,
                text: format!(
                    "{}은(는) 적용할 게임이 아니라 건너뛰었습니다",
                    queue_label(s.queue_id)
                ),
            });
        }
        if !Self::eligible(s, cfg) {
            return out;
        }
        self.follow_seat(s, cfg, now, &mut out);

        let board = Board::from_session(s);
        let phase = s.timer.phase.as_str();

        for a in s.my_open_actions() {
            if !self.check_memo(a, &mut out) {
                continue;
            }
            match (a.kind, a.is_in_progress, phase) {
                // 동시 밴 큐는 PLANNING에도 ban이 진행 중으로 나온다 → BAN_PICK에서만
                (ActionKind::Ban, true, "BAN_PICK") if cfg.ban_enabled => {
                    let c = candidate::ban(s, &board, cfg, lists.bannable.as_ref());
                    self.act(a, c, cfg.ban_delay(), now, &mut out);
                }
                (ActionKind::Pick, false, "PLANNING")
                    if cfg.pick_enabled && cfg.hover_during_planning =>
                {
                    if let Some(c) = candidate::pick(s, &board, cfg, lists.pickable.as_ref()) {
                        self.hover(a, c, cfg.pick_delay(), now, &mut out);
                    }
                }
                (ActionKind::Pick, true, "BAN_PICK") if cfg.pick_enabled => {
                    let c = candidate::pick(s, &board, cfg, lists.pickable.as_ref());
                    self.act(a, c, cfg.pick_delay(), now, &mut out);
                }
                _ => {}
            }
        }
        out
    }

    /// 자동화를 계속해도 되는 액션인지 확인하고, 사용자 개입을 감지한다.
    fn check_memo(&mut self, a: &Action, out: &mut Vec<Command>) -> bool {
        let m = self.memos.entry(a.id).or_default();
        if m.manual || m.lock_requested || m.failures >= MAX_FAILURES {
            return false;
        }
        if a.champion_id > 0 && !m.history.contains(&a.champion_id) {
            m.manual = true;
            out.push(Command::Report {
                targets: vec![a.kind],
                kind: OutcomeKind::Manual,
                text: format!(
                    "직접 {}을 골라서 자동 {}을 멈췄습니다",
                    kind_label(a.kind),
                    kind_label(a.kind)
                ),
            });
            return false;
        }
        true
    }

    /// 내 차례: `delay`가 지나면 후보를 확정한다.
    ///
    /// 픽은 기다리는 동안 다른 챔피언이 선택돼 있으면(라인이 바뀌었거나 그 챔피언이 막힘)
    /// 후보를 먼저 선택해 두고, 선택한 뒤 `delay`가 지나야 확정한다.
    fn act(
        &mut self,
        a: &Action,
        c: Option<i32>,
        delay: Duration,
        now: Instant,
        out: &mut Vec<Command>,
    ) {
        let Some(c) = c else {
            return self.note_no_candidate(a, out);
        };
        if self.due(a, Stage::Lock, delay, now, out) {
            self.lock(a, c, out);
        } else if a.kind == ActionKind::Pick && self.select(a, c, out) {
            self.defer((a.id, Stage::Lock), now + delay, now, out);
        }
    }

    /// 준비 단계의 픽 의사 표시: `delay`가 지나면 후보를 선택한다.
    fn hover(&mut self, a: &Action, c: i32, delay: Duration, now: Instant, out: &mut Vec<Command>) {
        if self.selected(a, c) || !self.due(a, Stage::Hover, delay, now, out) {
            return;
        }
        self.select(a, c, out);
    }

    /// 이미 그 챔피언이 선택돼 있거나 선택 요청을 보냈는지.
    fn selected(&self, a: &Action, c: i32) -> bool {
        a.champion_id == c || self.memos.get(&a.id).and_then(|m| m.last_set) == Some(c)
    }

    /// 확정하지 않고 선택만 한다. 선택 요청을 보냈으면 `true`.
    fn select(&mut self, a: &Action, c: i32, out: &mut Vec<Command>) -> bool {
        if self.selected(a, c) {
            return false;
        }
        let m = self.memos.entry(a.id).or_default();
        m.history.push(c);
        m.last_set = Some(c);
        out.push(Command::Hover {
            action_id: a.id,
            kind: a.kind,
            champion_id: c,
        });
        true
    }

    fn lock(&mut self, a: &Action, c: i32, out: &mut Vec<Command>) {
        let m = self.memos.entry(a.id).or_default();
        m.history.push(c);
        m.last_set = Some(c);
        m.lock_requested = true;
        out.push(Command::Lock {
            action_id: a.id,
            kind: a.kind,
            champion_id: c,
        });
    }

    fn note_no_candidate(&mut self, a: &Action, out: &mut Vec<Command>) {
        let m = self.memos.entry(a.id).or_default();
        if !m.no_candidate_noted {
            m.no_candidate_noted = true;
            out.push(Command::Report {
                targets: vec![a.kind],
                kind: OutcomeKind::Skipped,
                text: format!(
                    "{}할 챔피언이 없어 건너뛰었습니다 (목록이 비었거나 모두 이미 선택·밴됨)",
                    kind_label(a.kind)
                ),
            });
        }
    }
}

/// 세션이 밴 쪽인지 픽 쪽인지. 준비 단계는 밴 앞이라 밴으로 본다.
/// 밴 단계에서 남은 밴 액션이 없으면(블라인드 픽 등 밴이 없는 모드 포함) 픽이다.
pub fn stage(s: &Session) -> ChampStage {
    match s.timer.phase.as_str() {
        "PLANNING" => ChampStage::Ban,
        "BAN_PICK"
            if s.all_actions()
                .any(|a| a.kind == ActionKind::Ban && !a.completed) =>
        {
            ChampStage::Ban
        }
        _ => ChampStage::Pick,
    }
}

/// 그 종류의 액션을 할 수 있게 된 뒤 기다리는 시간.
fn delay_of(cfg: &Cfg, kind: ActionKind) -> Duration {
    match kind {
        ActionKind::Ban => cfg.ban_delay(),
        _ => cfg.pick_delay(),
    }
}

pub fn kind_label(k: ActionKind) -> &'static str {
    match k {
        ActionKind::Ban => "밴",
        ActionKind::Pick => "픽",
        ActionKind::Other => "기타",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lcu::types::LcuEvent;

    const FIXTURE: &str = include_str!("../../tests/fixtures/flex_440_draft_swap.jsonl");
    const DELAY: Duration = Duration::from_millis(1500);

    /// 기록된 자랭(440) 챔프 선택의 세션 시퀀스.
    /// 내 셀 7(탑) → 픽 순서 교환으로 셀 6. 밴은 5명 동시.
    fn sessions() -> Vec<Session> {
        FIXTURE
            .lines()
            .map(|l| serde_json::from_str::<LcuEvent>(l).unwrap())
            .filter(|e| e.uri == "/lol-champ-select/v1/session" && e.event_type != "Delete")
            .map(|e| serde_json::from_value(e.data).unwrap())
            .collect()
    }

    /// 대기 시간 없이 바로 동작하는 설정.
    fn cfg() -> Cfg {
        let mut c = Cfg::default();
        c.pick_enabled = true;
        c.ban_enabled = true;
        c.pick_delay_ms = 0;
        c.ban_delay_ms = 0;
        c.picks.top = vec![68, 122];
        c.bans.default = vec![157, 238];
        c
    }

    /// 픽·밴 모두 `DELAY`만큼 기다리는 설정.
    fn delayed() -> Cfg {
        let mut c = cfg();
        c.pick_delay_ms = DELAY.as_millis() as u32;
        c.ban_delay_ms = DELAY.as_millis() as u32;
        c
    }

    fn replay(c: &Cfg) -> Vec<(String, Command)> {
        let mut cs = ChampSelect::default();
        let lists = Lists::default();
        sessions()
            .iter()
            .flat_map(|s| {
                let phase = s.timer.phase.clone();
                cs.on_session(s, c, &lists, Instant::now())
                    .into_iter()
                    .map(move |cmd| (phase.clone(), cmd))
            })
            .collect()
    }

    /// 픽 순서 교환 직전(셀 7 탑, 밴·픽 단계)과 직후(셀 6 탑, 내 픽 액션 12가 바로 진행 중) 세션.
    fn around_swap() -> (Session, Session) {
        let all = sessions();
        let i = all
            .iter()
            .position(|s| s.local_player_cell_id == 6)
            .unwrap();
        (all[i - 1].clone(), all[i].clone())
    }

    fn set_champ(s: &mut Session, action_id: i64, champ: i32) {
        for a in s.actions.iter_mut().flatten().filter(|a| a.id == action_id) {
            a.champion_id = champ;
        }
    }

    fn set_position(s: &mut Session, pos: &str) {
        let me = s.local_player_cell_id;
        for m in s.my_team.iter_mut().filter(|m| m.cell_id == me) {
            m.assigned_position = pos.into();
        }
    }

    fn has_lock(cmds: &[Command]) -> bool {
        cmds.iter().any(|c| matches!(c, Command::Lock { .. }))
    }

    fn has_manual(cmds: &[Command]) -> bool {
        cmds.iter().any(|c| {
            matches!(
                c,
                Command::Report {
                    kind: OutcomeKind::Manual,
                    ..
                }
            )
        })
    }

    fn locks(cmds: &[(String, Command)], kind: ActionKind) -> Vec<i64> {
        cmds.iter()
            .filter_map(|(_, c)| match c {
                Command::Lock {
                    kind: k, action_id, ..
                } if *k == kind => Some(*action_id),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn fixture_parses() {
        let s = sessions();
        assert!(s.len() > 40);
        assert_eq!(s[0].queue_id, 440);
        assert_eq!(s[0].local_player_cell_id, 7);
        assert_eq!(s.last().unwrap().local_player_cell_id, 6);
    }

    #[test]
    fn instant_replay() {
        let cmds = replay(&cfg());

        // PLANNING: 픽 의사 표시만, 밴은 하지 않는다 (ban이 isInProgress여도)
        let planning: Vec<_> = cmds
            .iter()
            .filter(|(p, _)| p == "PLANNING")
            .map(|(_, c)| c)
            .collect();
        assert_eq!(
            planning,
            vec![&Command::Hover {
                action_id: 15,
                kind: ActionKind::Pick,
                champion_id: 68
            }]
        );

        // BAN_PICK 첫 이벤트에서 내 밴(액션 7) 확정
        let bans: Vec<_> = cmds
            .iter()
            .filter_map(|(_, c)| match c {
                Command::Lock {
                    kind: ActionKind::Ban,
                    ..
                } => Some(c.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(
            bans,
            vec![Command::Lock {
                action_id: 7,
                kind: ActionKind::Ban,
                champion_id: 157
            }]
        );

        // 순서 교환 후 내 픽은 액션 12. 교환 전 액션 15를 확정하면 안 된다.
        let pick_locks: Vec<_> = cmds
            .iter()
            .filter_map(|(_, c)| match c {
                Command::Lock {
                    kind: ActionKind::Pick,
                    action_id,
                    ..
                } => Some(*action_id),
                _ => None,
            })
            .collect();
        assert_eq!(pick_locks, vec![12]);
    }

    #[test]
    fn pick_only_and_ban_only() {
        let mut c = cfg();
        c.ban_enabled = false;
        let cmds = replay(&c);
        assert!(locks(&cmds, ActionKind::Ban).is_empty());
        assert_eq!(locks(&cmds, ActionKind::Pick), vec![12]);

        let mut c = cfg();
        c.pick_enabled = false;
        let cmds = replay(&c);
        assert_eq!(locks(&cmds, ActionKind::Ban), vec![7]);
        assert!(locks(&cmds, ActionKind::Pick).is_empty());
        // 픽이 꺼져 있으면 준비 단계 의사 표시도 하지 않는다
        assert!(!cmds.iter().any(|(_, c)| matches!(c, Command::Hover { .. })));
    }

    #[test]
    fn manual_choice_stops_automation() {
        // 밴 차례에 사용자가 이미 다른 챔피언(83)을 골라 둔 상태
        let mut s = sessions()
            .into_iter()
            .find(|s| s.timer.phase == "BAN_PICK")
            .unwrap();
        for a in s.actions.iter_mut().flatten().filter(|a| a.id == 7) {
            a.champion_id = 83;
        }
        let mut cs = ChampSelect::default();
        let cmds = cs.on_session(&s, &cfg(), &Lists::default(), Instant::now());
        assert!(
            cmds.iter()
                .any(|c| matches!(c, Command::Report { kind: OutcomeKind::Manual, text, .. } if text.contains("직접 밴")))
        );
        assert!(!cmds.iter().any(|c| matches!(c, Command::Lock { .. })));
    }

    #[test]
    fn disabled_or_wrong_queue_does_nothing() {
        let s = &sessions()[5];
        let mut cs = ChampSelect::default();
        let mut c = cfg();
        c.pick_enabled = false;
        c.ban_enabled = false;
        assert!(
            cs.on_session(s, &c, &Lists::default(), Instant::now())
                .is_empty()
        );

        c.pick_enabled = true;
        c.queues = vec![420];
        let cmds = cs.on_session(s, &c, &Lists::default(), Instant::now());
        assert!(matches!(
            cmds.as_slice(),
            [Command::Report { kind: OutcomeKind::Skipped, targets, .. }] if targets == &vec![ActionKind::Pick]
        ));
        // 안내는 한 번만
        assert!(
            cs.on_session(s, &c, &Lists::default(), Instant::now())
                .is_empty()
        );
    }

    #[test]
    fn stage_follows_ban_then_pick() {
        let stages: Vec<_> = sessions().iter().map(stage).collect();
        assert_eq!(stages.first(), Some(&ChampStage::Ban));
        assert_eq!(stages.last(), Some(&ChampStage::Pick));
        // 밴에서 픽으로 한 번만 넘어가고 되돌아가지 않는다
        let first_pick = stages.iter().position(|s| *s == ChampStage::Pick).unwrap();
        assert!(stages[first_pick..].iter().all(|s| *s == ChampStage::Pick));
    }

    #[test]
    fn delay_holds_actions_until_elapsed() {
        let all = sessions();
        let s = all.iter().find(|s| s.timer.phase == "BAN_PICK").unwrap();
        let d = DELAY;
        let mut cs = ChampSelect::default();
        let (c, lists) = (delayed(), Lists::default());
        let t0 = Instant::now();
        let is_lock = |c: &Command| matches!(c, Command::Lock { action_id: 7, .. });

        // 처음 보면 확정하지 않고 재평가만 요청한다
        let cmds = cs.on_session(s, &c, &lists, t0);
        assert!(!cmds.iter().any(is_lock));
        assert!(cmds.contains(&Command::Recheck { after: d }));
        // 지연 전에는 다시 봐도 확정하지 않고, 재평가 요청도 반복하지 않는다
        let cmds = cs.on_session(s, &c, &lists, t0 + Duration::from_millis(1000));
        assert!(cmds.is_empty());
        // 지연이 지나면 확정
        let cmds = cs.on_session(s, &c, &lists, t0 + d);
        assert!(cmds.iter().any(is_lock));
    }

    #[test]
    fn manual_choice_during_delay_wins() {
        let all = sessions();
        let mut s = all
            .iter()
            .find(|s| s.timer.phase == "BAN_PICK")
            .unwrap()
            .clone();
        let d = DELAY;
        let mut cs = ChampSelect::default();
        let t0 = Instant::now();
        cs.on_session(&s, &delayed(), &Lists::default(), t0);
        // 기다리는 사이 사용자가 직접 고름
        for a in s.actions.iter_mut().flatten().filter(|a| a.id == 7) {
            a.champion_id = 83;
        }
        let cmds = cs.on_session(&s, &delayed(), &Lists::default(), t0 + d);
        assert!(!cmds.iter().any(|c| matches!(c, Command::Lock { .. })));
    }

    #[test]
    fn pick_and_ban_use_own_delays() {
        let all = sessions();
        let mut c = cfg();
        c.pick_delay_ms = DELAY.as_millis() as u32; // 밴은 0
        let lists = Lists::default();
        let mut cs = ChampSelect::default();
        let t0 = Instant::now();
        let is_hover = |c: &Command| matches!(c, Command::Hover { .. });

        // 준비 단계 의사 표시는 픽 대기 시간을 기다린다
        let planning = &all[1];
        assert_eq!(planning.timer.phase, "PLANNING");
        let cmds = cs.on_session(planning, &c, &lists, t0);
        assert!(!cmds.iter().any(is_hover));
        assert!(cmds.contains(&Command::Recheck { after: DELAY }));
        assert!(
            cs.on_session(planning, &c, &lists, t0 + DELAY)
                .iter()
                .any(is_hover)
        );

        // 밴은 대기 시간이 0이라 차례가 오자마자 확정한다
        let ban = all.iter().find(|s| s.timer.phase == "BAN_PICK").unwrap();
        let cmds = cs.on_session(ban, &c, &lists, t0 + DELAY);
        assert!(
            cmds.iter()
                .any(|c| matches!(c, Command::Lock { action_id: 7, .. }))
        );
        assert!(!cmds.iter().any(|c| matches!(c, Command::Recheck { .. })));
    }

    #[test]
    fn failure_allows_retry_until_limit() {
        let all = sessions();
        let s = all.iter().find(|s| s.timer.phase == "BAN_PICK").unwrap();
        let mut cs = ChampSelect::default();
        let c = cfg();
        let lists = Lists::default();
        for _ in 0..MAX_FAILURES {
            let cmds = cs.on_session(s, &c, &lists, Instant::now());
            assert!(
                cmds.iter()
                    .any(|c| matches!(c, Command::Lock { action_id: 7, .. }))
            );
            cs.on_failure(7);
        }
        assert!(
            !cs.on_session(s, &c, &lists, Instant::now())
                .iter()
                .any(|c| matches!(c, Command::Lock { action_id: 7, .. }))
        );
    }

    #[test]
    fn order_swap_restarts_pick_delay() {
        let (before, mut after) = around_swap();
        // 교환 전 내 선택(68)이 새 액션으로 따라온 경우
        set_champ(&mut after, 12, 68);
        let (c, lists) = (delayed(), Lists::default());
        let mut cs = ChampSelect::default();
        let t0 = Instant::now();
        cs.on_session(&before, &c, &lists, t0);

        let t1 = t0 + Duration::from_secs(5);
        let cmds = cs.on_session(&after, &c, &lists, t1);
        assert!(cmds.contains(&Command::Log("픽 순서가 바뀌었습니다".into())));
        assert!(cmds.contains(&Command::Recheck { after: DELAY }));
        assert!(!has_manual(&cmds));
        assert!(!has_lock(&cmds));
        // 이미 선택돼 있으니 다시 선택하지 않는다
        assert!(!cmds.iter().any(|c| matches!(c, Command::Hover { .. })));

        assert!(!has_lock(&cs.on_session(
            &after,
            &c,
            &lists,
            t1 + DELAY / 2
        )));
        assert_eq!(
            cs.on_session(&after, &c, &lists, t1 + DELAY),
            vec![Command::Lock {
                action_id: 12,
                kind: ActionKind::Pick,
                champion_id: 68
            }]
        );
    }

    #[test]
    fn order_swap_reselects_over_inherited_champion() {
        let (before, mut after) = around_swap();
        // 새 액션에 원래 그 자리 아군이 고르던 챔피언(1)이 남아 있는 경우
        set_champ(&mut after, 12, 1);
        let (c, lists) = (delayed(), Lists::default());
        let mut cs = ChampSelect::default();
        let t0 = Instant::now();
        cs.on_session(&before, &c, &lists, t0);

        let cmds = cs.on_session(&after, &c, &lists, t0);
        assert!(!has_manual(&cmds));
        assert!(cmds.contains(&Command::Hover {
            action_id: 12,
            kind: ActionKind::Pick,
            champion_id: 68
        }));
        assert!(!has_lock(&cmds));

        set_champ(&mut after, 12, 68);
        assert!(!has_manual(&cs.on_session(
            &after,
            &c,
            &lists,
            t0 + DELAY / 2
        )));
        assert!(has_lock(&cs.on_session(&after, &c, &lists, t0 + DELAY)));
    }

    #[test]
    fn lane_swap_selects_new_lane_champion_then_locks() {
        let (_, mut s) = around_swap();
        let mut c = delayed();
        c.picks.jungle = vec![136];
        let lists = Lists::default();
        let mut cs = ChampSelect::default();

        // 탑으로 차례를 맞아 68을 선택해 둔 상태
        let t0 = Instant::now();
        cs.on_session(&s, &c, &lists, t0);
        set_champ(&mut s, 12, 68);

        // 기다리는 사이 정글로 바뀜 → 바로 정글 챔피언 선택, 확정은 바뀐 때부터 대기 시간 뒤
        set_position(&mut s, "jungle");
        let t1 = t0 + Duration::from_millis(800);
        let cmds = cs.on_session(&s, &c, &lists, t1);
        assert!(cmds.contains(&Command::Log("라인이 바뀌었습니다: 탑 → 정글".into())));
        assert!(cmds.contains(&Command::Hover {
            action_id: 12,
            kind: ActionKind::Pick,
            champion_id: 136
        }));
        assert!(!has_manual(&cmds));
        assert!(!has_lock(&cmds));

        // 원래 확정 시각(t0 + 대기 시간)이 와도 라인이 바뀐 뒤 대기 시간이 안 지났으면 기다린다
        set_champ(&mut s, 12, 136);
        assert!(!has_lock(&cs.on_session(&s, &c, &lists, t0 + DELAY)));
        assert_eq!(
            cs.on_session(&s, &c, &lists, t1 + DELAY),
            vec![Command::Lock {
                action_id: 12,
                kind: ActionKind::Pick,
                champion_id: 136
            }]
        );
    }

    #[test]
    fn lane_swap_without_champions_stays_idle() {
        let (_, mut s) = around_swap();
        let c = delayed(); // 정글·공통 픽 목록 없음
        let lists = Lists::default();
        let mut cs = ChampSelect::default();
        let t0 = Instant::now();
        cs.on_session(&s, &c, &lists, t0);
        set_champ(&mut s, 12, 68);

        set_position(&mut s, "jungle");
        let cmds = cs.on_session(&s, &c, &lists, t0 + Duration::from_millis(800));
        assert!(!cmds.iter().any(|c| matches!(c, Command::Hover { .. })));
        assert!(!has_lock(&cmds));
        assert!(!has_manual(&cmds));
        // 탑 챔피언(68)이 선택된 채로 남아도 확정하지 않는다
        assert!(!has_lock(&cs.on_session(
            &s,
            &c,
            &lists,
            t0 + Duration::from_secs(10)
        )));
    }

    #[test]
    fn swap_before_turn_waits_from_turn() {
        let all = sessions();
        let planning = all[1].clone();
        // 준비 단계에서 셀 6(정글)과 픽 순서를 바꿈: 나는 셀 6 탑, 내 픽은 아직 차례가 아닌 액션 12
        let mut swapped = planning.clone();
        swapped.local_player_cell_id = 6;
        for m in swapped.my_team.iter_mut() {
            match m.cell_id {
                6 => m.assigned_position = "top".into(),
                7 => m.assigned_position = "jungle".into(),
                _ => {}
            }
        }
        let (_, turn) = around_swap();

        let (c, lists) = (delayed(), Lists::default());
        let mut cs = ChampSelect::default();
        let t0 = Instant::now();
        cs.on_session(&planning, &c, &lists, t0);
        let cmds = cs.on_session(&swapped, &c, &lists, t0 + DELAY);
        assert!(cmds.contains(&Command::Log("픽 순서가 바뀌었습니다".into())));
        // 바뀐 자리에서 바로 의사 표시
        assert!(cmds.contains(&Command::Hover {
            action_id: 12,
            kind: ActionKind::Pick,
            champion_id: 68
        }));

        // 한참 뒤 차례가 오면 바로 확정하지 않고 차례가 온 때부터 대기 시간을 기다린다
        let t_turn = t0 + Duration::from_secs(30);
        let mut turn = turn;
        set_champ(&mut turn, 12, 68);
        assert!(!has_lock(&cs.on_session(&turn, &c, &lists, t_turn)));
        assert!(!has_lock(&cs.on_session(
            &turn,
            &c,
            &lists,
            t_turn + DELAY / 2
        )));
        assert!(has_lock(&cs.on_session(&turn, &c, &lists, t_turn + DELAY)));
    }

    #[test]
    fn manual_choice_survives_swap() {
        let all = sessions();
        let mut planning = all[1].clone();
        assert_eq!(planning.timer.phase, "PLANNING");
        // 준비 단계에서 직접 1을 고름
        set_champ(&mut planning, 15, 1);
        let (_, mut after) = around_swap();
        set_champ(&mut after, 12, 1);

        let (c, lists) = (delayed(), Lists::default());
        let mut cs = ChampSelect::default();
        let t0 = Instant::now();
        assert!(has_manual(&cs.on_session(&planning, &c, &lists, t0)));
        for t in [t0, t0 + DELAY, t0 + Duration::from_secs(5)] {
            let cmds = cs.on_session(&after, &c, &lists, t);
            assert!(!has_lock(&cmds));
            assert!(!cmds.iter().any(|c| matches!(c, Command::Hover { .. })));
        }
    }
}
