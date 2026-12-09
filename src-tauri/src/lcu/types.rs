use serde::{Deserialize, Serialize};
use serde_json::Value;

/// `/lol-gameflow/v1/gameflow-phase` 값.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    None,
    Lobby,
    Matchmaking,
    CheckedIntoTournament,
    ReadyCheck,
    ChampSelect,
    GameStart,
    FailedToLaunch,
    InProgress,
    Reconnect,
    WaitingForStats,
    PreEndOfGame,
    EndOfGame,
    TerminatedInError,
    #[serde(other)]
    Unknown,
}

/// 사용자에게 보여줄 단계 이름.
pub fn phase_label(p: Phase) -> &'static str {
    match p {
        Phase::None => "대기",
        Phase::Lobby => "로비",
        Phase::Matchmaking => "매칭 중",
        Phase::CheckedIntoTournament => "토너먼트 대기",
        Phase::ReadyCheck => "수락 대기",
        Phase::ChampSelect => "챔피언 선택",
        Phase::GameStart => "게임 시작",
        Phase::FailedToLaunch => "실행 실패",
        Phase::InProgress => "게임 중",
        Phase::Reconnect => "재접속",
        Phase::WaitingForStats => "결과 대기",
        Phase::PreEndOfGame | Phase::EndOfGame => "게임 종료",
        Phase::TerminatedInError => "오류 종료",
        Phase::Unknown => "알 수 없음",
    }
}

/// 큐 ID의 사용자용 이름.
pub fn queue_label(id: i32) -> String {
    match id {
        400 => "일반 (드래프트)".into(),
        420 => "솔로 랭크".into(),
        430 => "일반 (블라인드)".into(),
        440 => "자유 랭크".into(),
        450 => "칼바람 나락".into(),
        490 => "빠른 대전".into(),
        1700 => "아레나".into(),
        _ => format!("다른 게임 모드 ({id})"),
    }
}

/// 포지션의 사용자용 이름. 프론트 `lol.ts`의 `POSITIONS`와 맞춘다.
pub fn position_label(p: &str) -> &'static str {
    match p {
        "top" => "탑",
        "jungle" => "정글",
        "middle" => "미드",
        "bottom" => "원딜",
        "utility" => "서폿",
        "" => "없음",
        _ => "알 수 없음",
    }
}

/// 챔프 선택 타이머 단계의 사용자용 이름.
pub fn timer_phase_label(p: &str) -> &str {
    match p {
        "PLANNING" => "준비",
        "BAN_PICK" => "밴·픽",
        "FINALIZATION" => "마무리",
        "GAME_STARTING" => "게임 시작 대기",
        other => other,
    }
}

/// WAMP 이벤트(`[8, topic, payload]`)의 payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LcuEvent {
    pub uri: String,
    /// `Create` | `Update` | `Delete` (연결 직후 동기화는 `Sync`)
    pub event_type: String,
    #[serde(default)]
    pub data: Value,
}

/// `/lol-champ-select/v1/session` 중 엔진이 쓰는 필드만.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Session {
    pub local_player_cell_id: i64,
    pub queue_id: i32,
    pub is_custom_game: bool,
    pub actions: Vec<Vec<Action>>,
    pub my_team: Vec<Member>,
    pub their_team: Vec<Member>,
    pub timer: CsTimer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionKind {
    Ban,
    Pick,
    /// `ten_bans_reveal` 등 엔진이 다루지 않는 타입
    #[serde(other)]
    Other,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Action {
    pub id: i64,
    pub actor_cell_id: i64,
    #[serde(default)]
    pub champion_id: i32,
    #[serde(default)]
    pub completed: bool,
    #[serde(default)]
    pub is_in_progress: bool,
    #[serde(default)]
    pub is_ally_action: bool,
    #[serde(rename = "type")]
    pub kind: ActionKind,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Member {
    pub cell_id: i64,
    pub champion_id: i32,
    pub champion_pick_intent: i32,
    /// `top` | `jungle` | `middle` | `bottom` | `utility` | `` (블라인드 등)
    pub assigned_position: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CsTimer {
    /// `PLANNING` | `BAN_PICK` | `FINALIZATION` | `GAME_STARTING`
    pub phase: String,
    pub adjusted_time_left_in_phase: i64,
}

impl Session {
    pub fn all_actions(&self) -> impl Iterator<Item = &Action> {
        self.actions.iter().flatten()
    }

    pub fn me(&self) -> Option<&Member> {
        self.my_team
            .iter()
            .find(|m| m.cell_id == self.local_player_cell_id)
    }

    /// 내 셀의 미완료 ban/pick 액션. 셀은 픽 순서 교환으로 바뀔 수 있으므로 매번 계산한다.
    pub fn my_open_actions(&self) -> impl Iterator<Item = &Action> {
        let me = self.local_player_cell_id;
        self.all_actions()
            .filter(move |a| a.actor_cell_id == me && !a.completed && a.kind != ActionKind::Other)
    }
}

pub mod uri {
    pub const GAMEFLOW_PHASE: &str = "/lol-gameflow/v1/gameflow-phase";
    pub const READY_CHECK: &str = "/lol-matchmaking/v1/ready-check";
    pub const CHAMP_SELECT_SESSION: &str = "/lol-champ-select/v1/session";
    pub const PICKABLE: &str = "/lol-champ-select/v1/pickable-champion-ids";
    pub const BANNABLE: &str = "/lol-champ-select/v1/bannable-champion-ids";
    pub const CHAMPION_SUMMARY: &str = "/lol-game-data/assets/v1/champion-summary.json";

    pub fn action(id: i64) -> String {
        format!("/lol-champ-select/v1/session/actions/{id}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_phase_falls_back() {
        let p: Phase = serde_json::from_str("\"SomeNewPhase\"").unwrap();
        assert_eq!(p, Phase::Unknown);
        let p: Phase = serde_json::from_str("\"ChampSelect\"").unwrap();
        assert_eq!(p, Phase::ChampSelect);
    }
}
