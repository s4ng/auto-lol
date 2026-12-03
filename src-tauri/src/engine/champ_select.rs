//! 챔프 선택 자동화의 결정 로직.
//!
//! 세션 이벤트마다 전체 상태를 다시 보고 실행할 [`Command`] 목록을 돌려준다.
//! REST 호출은 엔진이 하므로 여기서는 I/O가 없고, 기록된 세션으로 재생 테스트할 수 있다.

use std::{
    collections::{HashMap, HashSet},
    time::Duration,
};

use super::candidate::{self, Board};
use crate::{
    config::{ChampSelect as Cfg, LockMode},
    lcu::types::{Action, ActionKind, Session},
};

/// 같은 액션에서 연속 실패하면 그 액션은 포기한다(무한 재시도 방지).
const MAX_FAILURES: u8 = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// 선택만 하고 확정하지 않음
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
    /// `delay` 후 [`ChampSelect::on_lock_due`] 호출 요청
    ScheduleLock {
        action_id: i64,
        delay: Duration,
    },
    Note(String),
}

#[derive(Debug, Default)]
struct Memo {
    /// 이 액션에 엔진이 넣었던 챔피언들 (사용자 개입 판별용)
    history: Vec<i32>,
    /// 마지막으로 요청한 챔피언 (응답 전 중복 요청 방지)
    last_set: Option<i32>,
    manual: bool,
    lock_requested: bool,
    lock_scheduled: bool,
    no_candidate_noted: bool,
    failures: u8,
}

/// pickable/bannable 목록. 조회 실패 시 `None`(제한 없음).
#[derive(Debug, Default, Clone)]
pub struct Lists {
    pub pickable: Option<HashSet<i32>>,
    pub bannable: Option<HashSet<i32>>,
}

#[derive(Default)]
pub struct ChampSelect {
    memos: HashMap<i64, Memo>,
    /// 예약된 락인 타이머의 유효성 확인용
    generation: u64,
    queue_noted: Option<i32>,
}

impl ChampSelect {
    /// 챔프 선택이 끝났을 때(Delete, 단계 이탈).
    pub fn reset(&mut self) {
        self.memos.clear();
        self.queue_noted = None;
        self.generation += 1;
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// REST 요청이 실패했을 때.
    pub fn on_failure(&mut self, action_id: i64) {
        let m = self.memos.entry(action_id).or_default();
        m.failures += 1;
        m.last_set = None;
        m.lock_requested = false;
    }

    fn eligible(s: &Session, cfg: &Cfg) -> bool {
        cfg.enabled && !s.is_custom_game && cfg.queues.contains(&s.queue_id)
    }

    pub fn on_session(&mut self, s: &Session, cfg: &Cfg, lists: &Lists) -> Vec<Command> {
        let mut out = Vec::new();
        if cfg.enabled && !cfg.queues.contains(&s.queue_id) && self.queue_noted != Some(s.queue_id)
        {
            self.queue_noted = Some(s.queue_id);
            out.push(Command::Note(format!(
                "대상 큐가 아니어서 자동 픽/밴 안 함 (queueId {})",
                s.queue_id
            )));
        }
        if !Self::eligible(s, cfg) {
            return out;
        }

        let board = Board::from_session(s);
        let phase = s.timer.phase.as_str();

        for a in s.my_open_actions() {
            if !self.check_memo(a, &mut out) {
                continue;
            }
            match (a.kind, a.is_in_progress, phase) {
                // 동시 밴 큐는 PLANNING에도 ban이 진행 중으로 나온다 → BAN_PICK에서만
                (ActionKind::Ban, true, "BAN_PICK") => {
                    let c = candidate::ban(
                        s,
                        &board,
                        cfg,
                        lists.pickable.as_ref(),
                        lists.bannable.as_ref(),
                    );
                    self.act(a, c, s, cfg, &mut out);
                }
                (ActionKind::Pick, false, "PLANNING") if cfg.hover_during_planning => {
                    if let Some(c) = candidate::pick(s, &board, cfg, lists.pickable.as_ref()) {
                        self.hover(a, c, &mut out);
                    }
                }
                (ActionKind::Pick, true, "BAN_PICK") => {
                    let c = candidate::pick(s, &board, cfg, lists.pickable.as_ref());
                    self.act(a, c, s, cfg, &mut out);
                }
                _ => {}
            }
        }
        out
    }

    /// 예약된 락인 시간이 되었을 때. 최신 세션으로 후보를 다시 고른다.
    pub fn on_lock_due(
        &mut self,
        action_id: i64,
        s: &Session,
        cfg: &Cfg,
        lists: &Lists,
    ) -> Vec<Command> {
        let mut out = Vec::new();
        if !Self::eligible(s, cfg) {
            return out;
        }
        let Some(a) = s
            .my_open_actions()
            .find(|a| a.id == action_id && a.is_in_progress)
        else {
            return out; // 이미 끝났거나 내 액션이 아니게 됨(순서 교환)
        };
        if !self.check_memo(a, &mut out) {
            return out;
        }
        let board = Board::from_session(s);
        let c = match a.kind {
            ActionKind::Ban => candidate::ban(
                s,
                &board,
                cfg,
                lists.pickable.as_ref(),
                lists.bannable.as_ref(),
            ),
            ActionKind::Pick => candidate::pick(s, &board, cfg, lists.pickable.as_ref()),
            ActionKind::Other => None,
        };
        match c {
            Some(c) => self.lock(a, c, &mut out),
            None => self.note_no_candidate(a, &mut out),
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
            out.push(Command::Note(format!(
                "직접 {} 선택 감지 → 이 {} 자동화 중단",
                kind_label(a.kind),
                kind_label(a.kind)
            )));
            return false;
        }
        true
    }

    fn act(&mut self, a: &Action, c: Option<i32>, s: &Session, cfg: &Cfg, out: &mut Vec<Command>) {
        let Some(c) = c else {
            self.note_no_candidate(a, out);
            return;
        };
        match cfg.lock_mode {
            LockMode::Instant => self.lock(a, c, out),
            LockMode::HoverOnly => self.hover(a, c, out),
            LockMode::BeforeTimeout => {
                self.hover(a, c, out);
                let m = self.memos.entry(a.id).or_default();
                if !m.lock_scheduled {
                    m.lock_scheduled = true;
                    let left = s.timer.adjusted_time_left_in_phase;
                    let lead = i64::from(cfg.lock_at_seconds_left) * 1000;
                    let delay = Duration::from_millis((left - lead).max(0) as u64);
                    out.push(Command::ScheduleLock {
                        action_id: a.id,
                        delay,
                    });
                }
            }
        }
    }

    fn hover(&mut self, a: &Action, c: i32, out: &mut Vec<Command>) {
        let m = self.memos.entry(a.id).or_default();
        if a.champion_id == c || m.last_set == Some(c) {
            return;
        }
        m.history.push(c);
        m.last_set = Some(c);
        out.push(Command::Hover {
            action_id: a.id,
            kind: a.kind,
            champion_id: c,
        });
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
            out.push(Command::Note(format!(
                "{} 후보가 없음 (목록이 비었거나 모두 사용 불가)",
                kind_label(a.kind)
            )));
        }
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

    fn cfg(mode: LockMode) -> Cfg {
        let mut c = Cfg::default();
        c.enabled = true;
        c.lock_mode = mode;
        c.picks.top = vec![68, 122];
        c.bans.default = vec![157, 238];
        c
    }

    fn replay(mode: LockMode) -> Vec<(String, Command)> {
        let mut cs = ChampSelect::default();
        let c = cfg(mode);
        let lists = Lists::default();
        sessions()
            .iter()
            .flat_map(|s| {
                let phase = s.timer.phase.clone();
                cs.on_session(s, &c, &lists)
                    .into_iter()
                    .map(move |cmd| (phase.clone(), cmd))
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
        let cmds = replay(LockMode::Instant);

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
    fn before_timeout_schedules_once_per_action() {
        let cmds = replay(LockMode::BeforeTimeout);
        let scheduled: Vec<_> = cmds
            .iter()
            .filter_map(|(_, c)| match c {
                Command::ScheduleLock { action_id, delay } => Some((*action_id, *delay)),
                _ => None,
            })
            .collect();
        // 밴(7)과 교환 후 픽(12) 각각 한 번씩
        assert_eq!(
            scheduled.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
            vec![7, 12]
        );
        // 밴: BAN_PICK 시작 25초 - 5초 = 20초 후
        assert_eq!(scheduled[0].1, Duration::from_millis(20_000));
        assert!(!cmds.iter().any(|(_, c)| matches!(c, Command::Lock { .. })));
    }

    #[test]
    fn manual_choice_stops_automation() {
        // 기록에서 사용자가 직접 밴(83)했다 → 우리가 호버한 157과 다르므로 개입으로 판단
        let cmds = replay(LockMode::HoverOnly);
        assert!(
            cmds.iter()
                .any(|(_, c)| matches!(c, Command::Note(n) if n.contains("직접 밴")))
        );
    }

    #[test]
    fn lock_due_reselects_and_locks() {
        let all = sessions();
        let s = all.iter().find(|s| s.timer.phase == "BAN_PICK").unwrap();
        let mut cs = ChampSelect::default();
        let c = cfg(LockMode::BeforeTimeout);
        let lists = Lists::default();
        cs.on_session(s, &c, &lists);
        let cmds = cs.on_lock_due(7, s, &c, &lists);
        assert_eq!(
            cmds,
            vec![Command::Lock {
                action_id: 7,
                kind: ActionKind::Ban,
                champion_id: 157
            }]
        );
        // 두 번 확정하지 않는다
        assert!(cs.on_lock_due(7, s, &c, &lists).is_empty());
    }

    #[test]
    fn disabled_or_wrong_queue_does_nothing() {
        let s = &sessions()[5];
        let mut cs = ChampSelect::default();
        let mut c = cfg(LockMode::Instant);
        c.enabled = false;
        assert!(cs.on_session(s, &c, &Lists::default()).is_empty());

        c.enabled = true;
        c.queues = vec![420];
        let cmds = cs.on_session(s, &c, &Lists::default());
        assert!(matches!(cmds.as_slice(), [Command::Note(_)]));
        // 안내는 한 번만
        assert!(cs.on_session(s, &c, &Lists::default()).is_empty());
    }

    #[test]
    fn failure_allows_retry_until_limit() {
        let all = sessions();
        let s = all.iter().find(|s| s.timer.phase == "BAN_PICK").unwrap();
        let mut cs = ChampSelect::default();
        let c = cfg(LockMode::Instant);
        let lists = Lists::default();
        for _ in 0..MAX_FAILURES {
            let cmds = cs.on_session(s, &c, &lists);
            assert!(
                cmds.iter()
                    .any(|c| matches!(c, Command::Lock { action_id: 7, .. }))
            );
            cs.on_failure(7);
        }
        assert!(
            !cs.on_session(s, &c, &lists)
                .iter()
                .any(|c| matches!(c, Command::Lock { action_id: 7, .. }))
        );
    }
}
