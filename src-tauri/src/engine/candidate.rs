//! 픽/밴 후보 선택. 세션 스냅샷만 보고 결정하는 순수 함수.

use std::collections::HashSet;

use crate::{
    config::{ChampSelect as Cfg, PerPosition},
    lcu::types::{ActionKind, Session},
};

/// 지금 세션에서 고를 수 없는 챔피언 집합.
#[derive(Debug, Default)]
pub struct Board {
    /// 밴 확정 (`bans` 필드는 실측상 비어 있으므로 완료된 ban 액션에서 수집)
    pub banned: HashSet<i32>,
    /// 픽 확정 (양 팀)
    pub picked: HashSet<i32>,
    /// 다른 아군이 픽하려는 챔피언 (픽 의사 표시, 진행 중 호버)
    pub ally_pick_hovers: HashSet<i32>,
    /// 다른 아군이 밴하려고 호버 중인 챔피언 (동시 밴에서 중복 밴 방지)
    pub ally_ban_hovers: HashSet<i32>,
}

impl Board {
    pub fn from_session(s: &Session) -> Self {
        let me = s.local_player_cell_id;
        let mut b = Board::default();
        for a in s.all_actions().filter(|a| a.champion_id > 0) {
            match (a.kind, a.completed) {
                (ActionKind::Ban, true) => {
                    b.banned.insert(a.champion_id);
                }
                (ActionKind::Pick, true) => {
                    b.picked.insert(a.champion_id);
                }
                (ActionKind::Ban, false) if a.is_ally_action && a.actor_cell_id != me => {
                    b.ally_ban_hovers.insert(a.champion_id);
                }
                (ActionKind::Pick, false) if a.is_ally_action && a.actor_cell_id != me => {
                    b.ally_pick_hovers.insert(a.champion_id);
                }
                _ => {}
            }
        }
        for m in s.my_team.iter().chain(&s.their_team) {
            if m.champion_id > 0 {
                b.picked.insert(m.champion_id);
            }
        }
        for m in s.my_team.iter().filter(|m| m.cell_id != me) {
            if m.champion_pick_intent > 0 {
                b.ally_pick_hovers.insert(m.champion_pick_intent);
            }
        }
        b
    }

    fn taken(&self, c: i32) -> bool {
        self.banned.contains(&c) || self.picked.contains(&c)
    }
}

/// 포지션 목록 → 기본 목록 순으로 중복 없이 나열한다.
pub fn priority(per: &PerPosition, position: &str) -> Vec<i32> {
    let pos_list: &[i32] = match position {
        "top" => &per.top,
        "jungle" => &per.jungle,
        "middle" => &per.middle,
        "bottom" => &per.bottom,
        "utility" => &per.utility,
        _ => &[],
    };
    let mut seen = HashSet::new();
    pos_list
        .iter()
        .chain(&per.default)
        .copied()
        .filter(|c| *c > 0 && seen.insert(*c))
        .collect()
}

fn allowed(list: Option<&HashSet<i32>>, c: i32) -> bool {
    list.is_none_or(|l| l.contains(&c))
}

pub fn pick(s: &Session, board: &Board, cfg: &Cfg, pickable: Option<&HashSet<i32>>) -> Option<i32> {
    let position = s.me().map(|m| m.assigned_position.as_str()).unwrap_or("");
    priority(&cfg.picks, position)
        .into_iter()
        .find(|&c| !board.taken(c) && !board.ally_pick_hovers.contains(&c) && allowed(pickable, c))
}

pub fn ban(
    s: &Session,
    board: &Board,
    cfg: &Cfg,
    pickable: Option<&HashSet<i32>>,
    bannable: Option<&HashSet<i32>>,
) -> Option<i32> {
    let position = s.me().map(|m| m.assigned_position.as_str()).unwrap_or("");
    let protected = cfg
        .protect_my_pick
        .then(|| pick(s, board, cfg, pickable))
        .flatten();
    priority(&cfg.bans, position).into_iter().find(|&c| {
        !board.taken(c)
            && !board.ally_pick_hovers.contains(&c)
            && !board.ally_ban_hovers.contains(&c)
            && Some(c) != protected
            && allowed(bannable, c)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lcu::types::{Action, Member};

    fn action(id: i64, cell: i64, kind: ActionKind, champ: i32, completed: bool) -> Action {
        Action {
            id,
            actor_cell_id: cell,
            champion_id: champ,
            completed,
            is_in_progress: !completed,
            is_ally_action: cell >= 5,
            kind,
        }
    }

    fn member(cell: i64, champ: i32, intent: i32, pos: &str) -> Member {
        Member {
            cell_id: cell,
            champion_id: champ,
            champion_pick_intent: intent,
            assigned_position: pos.into(),
        }
    }

    fn session(actions: Vec<Action>, my_team: Vec<Member>) -> Session {
        Session {
            local_player_cell_id: 7,
            queue_id: 420,
            actions: vec![actions],
            my_team,
            ..Default::default()
        }
    }

    fn cfg(picks_top: &[i32], picks_default: &[i32], bans: &[i32]) -> Cfg {
        let mut c = Cfg::default();
        c.picks.top = picks_top.to_vec();
        c.picks.default = picks_default.to_vec();
        c.bans.default = bans.to_vec();
        c
    }

    #[test]
    fn priority_dedups_and_falls_back() {
        let mut per = PerPosition::default();
        per.top = vec![1, 2];
        per.default = vec![2, 3, 0];
        assert_eq!(priority(&per, "top"), vec![1, 2, 3]);
        assert_eq!(priority(&per, ""), vec![2, 3]); // 블라인드: 포지션 없음
    }

    #[test]
    fn pick_skips_banned_picked_and_ally_intent() {
        let s = session(
            vec![
                action(1, 0, ActionKind::Ban, 10, true),  // 적 밴 10
                action(2, 1, ActionKind::Pick, 11, true), // 적 픽 11
            ],
            vec![
                member(7, 0, 0, "top"),
                member(8, 0, 12, "jungle"), // 아군 정글이 12 의사 표시
            ],
        );
        let c = cfg(&[10, 11, 12, 13], &[], &[]);
        assert_eq!(pick(&s, &Board::from_session(&s), &c, None), Some(13));
    }

    #[test]
    fn my_own_intent_is_not_excluded() {
        let s = session(vec![], vec![member(7, 0, 10, "top")]);
        let c = cfg(&[10], &[], &[]);
        assert_eq!(pick(&s, &Board::from_session(&s), &c, None), Some(10));
    }

    #[test]
    fn pick_respects_pickable_list() {
        let s = session(vec![], vec![member(7, 0, 0, "top")]);
        let c = cfg(&[10, 20], &[], &[]);
        let owned: HashSet<i32> = [20].into();
        assert_eq!(
            pick(&s, &Board::from_session(&s), &c, Some(&owned)),
            Some(20)
        );
    }

    #[test]
    fn pick_falls_back_to_default_list() {
        let s = session(
            vec![action(1, 0, ActionKind::Ban, 10, true)],
            vec![member(7, 0, 0, "top")],
        );
        let c = cfg(&[10], &[30], &[]);
        assert_eq!(pick(&s, &Board::from_session(&s), &c, None), Some(30));
    }

    #[test]
    fn no_candidate() {
        let s = session(
            vec![action(1, 0, ActionKind::Ban, 10, true)],
            vec![member(7, 0, 0, "top")],
        );
        let c = cfg(&[10], &[], &[]);
        assert_eq!(pick(&s, &Board::from_session(&s), &c, None), None);
    }

    #[test]
    fn ban_protects_my_pick_and_ally_hovers() {
        let s = session(
            vec![
                action(5, 5, ActionKind::Ban, 40, false), // 아군이 40 밴 호버 중
                action(7, 7, ActionKind::Ban, 0, false),  // 내 밴
            ],
            vec![member(7, 0, 0, "top"), member(8, 0, 41, "jungle")],
        );
        // 밴 목록: 50(내 픽 1순위) → 40(아군 밴 호버) → 41(아군 픽 의사) → 42
        let c = cfg(&[50], &[], &[50, 40, 41, 42]);
        let b = Board::from_session(&s);
        assert_eq!(ban(&s, &b, &c, None, None), Some(42));

        let mut c2 = c.clone();
        c2.protect_my_pick = false;
        assert_eq!(ban(&s, &b, &c2, None, None), Some(50));
    }

    #[test]
    fn ignores_other_action_types() {
        let mut s = session(vec![], vec![member(7, 0, 0, "top")]);
        s.actions.push(vec![Action {
            id: 100,
            actor_cell_id: -1,
            champion_id: 10,
            completed: true,
            is_in_progress: false,
            is_ally_action: false,
            kind: ActionKind::Other, // ten_bans_reveal
        }]);
        let c = cfg(&[10], &[], &[]);
        assert_eq!(pick(&s, &Board::from_session(&s), &c, None), Some(10));
    }
}
