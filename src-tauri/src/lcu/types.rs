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

pub mod uri {
    pub const GAMEFLOW_PHASE: &str = "/lol-gameflow/v1/gameflow-phase";
    pub const READY_CHECK: &str = "/lol-matchmaking/v1/ready-check";
    pub const CHAMP_SELECT_SESSION: &str = "/lol-champ-select/v1/session";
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
