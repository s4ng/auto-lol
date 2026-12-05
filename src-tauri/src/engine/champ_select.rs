//! 챔프 선택 자동화의 결정 로직.
//!
//! 세션 이벤트마다 전체 상태를 다시 보고 실행할 [`Command`] 목록을 돌려준다.
//! REST 호출은 엔진이 하므로 여기서는 I/O가 없고, 기록된 세션으로 재생 테스트할 수 있다.

use std::collections::{HashMap, HashSet};

use super::candidate::{self, Board};
use crate::{
    config::ChampSelect as Cfg,
    lcu::types::{Action, ActionKind, Session, queue_label},
    state::OutcomeKind,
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

#[derive(Default)]
pub struct ChampSelect {
    memos: HashMap<i64, Memo>,
    queue_noted: Option<i32>,
}

impl ChampSelect {
    /// 챔프 선택이 끝났을 때(Delete, 단계 이탈).
    pub fn reset(&mut self) {
        self.memos.clear();
        self.queue_noted = None;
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

    pub fn on_session(&mut self, s: &Session, cfg: &Cfg, lists: &Lists) -> Vec<Command> {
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
                    self.act(a, c, &mut out);
                }
                (ActionKind::Pick, false, "PLANNING")
                    if cfg.pick_enabled && cfg.hover_during_planning =>
                {
                    if let Some(c) = candidate::pick(s, &board, cfg, lists.pickable.as_ref()) {
                        self.hover(a, c, &mut out);
                    }
                }
                (ActionKind::Pick, true, "BAN_PICK") if cfg.pick_enabled => {
                    let c = candidate::pick(s, &board, cfg, lists.pickable.as_ref());
                    self.act(a, c, &mut out);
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

    /// 내 차례: 후보를 바로 확정한다.
    fn act(&mut self, a: &Action, c: Option<i32>, out: &mut Vec<Command>) {
        match c {
            Some(c) => self.lock(a, c, out),
            None => self.note_no_candidate(a, out),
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

    fn cfg() -> Cfg {
        let mut c = Cfg::default();
        c.pick_enabled = true;
        c.ban_enabled = true;
        c.picks.top = vec![68, 122];
        c.bans.default = vec![157, 238];
        c
    }

    fn replay(c: &Cfg) -> Vec<(String, Command)> {
        let mut cs = ChampSelect::default();
        let lists = Lists::default();
        sessions()
            .iter()
            .flat_map(|s| {
                let phase = s.timer.phase.clone();
                cs.on_session(s, c, &lists)
                    .into_iter()
                    .map(move |cmd| (phase.clone(), cmd))
            })
            .collect()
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
        let cmds = cs.on_session(&s, &cfg(), &Lists::default());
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
        assert!(cs.on_session(s, &c, &Lists::default()).is_empty());

        c.pick_enabled = true;
        c.queues = vec![420];
        let cmds = cs.on_session(s, &c, &Lists::default());
        assert!(matches!(
            cmds.as_slice(),
            [Command::Report { kind: OutcomeKind::Skipped, targets, .. }] if targets == &vec![ActionKind::Pick]
        ));
        // 안내는 한 번만
        assert!(cs.on_session(s, &c, &Lists::default()).is_empty());
    }

    #[test]
    fn failure_allows_retry_until_limit() {
        let all = sessions();
        let s = all.iter().find(|s| s.timer.phase == "BAN_PICK").unwrap();
        let mut cs = ChampSelect::default();
        let c = cfg();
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
