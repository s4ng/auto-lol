//! 자동 수락.
//!
//! 실측상 ready-check WebSocket 이벤트가 오지 않으므로 gameflow phase `ReadyCheck` 진입을
//! 주 트리거로 쓰고, ready-check 이벤트는 오면 보조 트리거로 쓴다.

use std::time::Duration;

use serde_json::Value;

use crate::{config::AutoAccept, lcu::http::LcuHttp};

const ACCEPT_PATH: &str = "/lol-matchmaking/v1/ready-check/accept";
const READY_CHECK_PATH: &str = "/lol-matchmaking/v1/ready-check";

#[derive(Default)]
pub struct ReadyCheck {
    /// 이번 ready-check에 대해 이미 예약/처리했는지. ReadyCheck 단계를 벗어나면 초기화.
    handled: bool,
    /// 예약된 타이머의 유효성 확인용 세대 번호.
    generation: u64,
}

pub enum Trigger {
    /// 이번 ready-check에 대해 이미 처리했거나 꺼져 있음
    Skip,
    /// 이 시간 후 `Timer::Accept(generation)`을 보내야 함
    Schedule { delay: Duration, generation: u64 },
}

/// 사용자가 이미 응답했는지 등 실제 상태 확인 결과.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Accepted,
    AlreadyResponded(String),
    NotInProgress(String),
}

impl ReadyCheck {
    /// ReadyCheck 단계 진입 또는 ready-check 이벤트(InProgress/None) 수신 시 호출.
    pub fn trigger(&mut self, cfg: &AutoAccept) -> Trigger {
        if !cfg.enabled || self.handled {
            return Trigger::Skip;
        }
        self.handled = true;
        let [lo, hi] = cfg.delay_ms;
        let delay = Duration::from_millis(fastrand::u64(lo..=hi));
        Trigger::Schedule {
            delay,
            generation: self.generation,
        }
    }

    /// ReadyCheck 단계를 벗어났을 때: 예약된 수락을 무효화한다.
    pub fn reset(&mut self) {
        self.handled = false;
        self.generation += 1;
    }

    pub fn is_current(&self, generation: u64) -> bool {
        self.generation == generation
    }

    /// 예약 시간이 되었을 때: 상태를 다시 확인하고 수락한다.
    pub async fn accept(http: &LcuHttp) -> anyhow::Result<Outcome> {
        let current = http.get(READY_CHECK_PATH).await?.unwrap_or(Value::Null);
        let state = str_field(&current, "state");
        let response = str_field(&current, "playerResponse");
        if state != "InProgress" {
            return Ok(Outcome::NotInProgress(state));
        }
        if response != "None" {
            return Ok(Outcome::AlreadyResponded(response));
        }
        http.post(ACCEPT_PATH, None).await?;
        Ok(Outcome::Accepted)
    }
}

/// ready-check 데이터가 "아직 응답하지 않은 진행 중" 상태인지.
pub fn is_pending(data: &Value) -> bool {
    str_field(data, "state") == "InProgress" && str_field(data, "playerResponse") == "None"
}

fn str_field(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or("-")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(enabled: bool) -> AutoAccept {
        AutoAccept {
            enabled,
            delay_ms: [100, 200],
        }
    }

    #[test]
    fn schedules_once_per_ready_check() {
        let mut rc = ReadyCheck::default();
        let Trigger::Schedule { delay, generation } = rc.trigger(&cfg(true)) else {
            panic!("첫 트리거는 예약되어야 함");
        };
        assert!((100..=200).contains(&(delay.as_millis() as u64)));
        assert!(rc.is_current(generation));
        // phase 이벤트와 ready-check 이벤트가 둘 다 와도 한 번만
        assert!(matches!(rc.trigger(&cfg(true)), Trigger::Skip));
    }

    #[test]
    fn reset_invalidates_pending_timer() {
        let mut rc = ReadyCheck::default();
        let Trigger::Schedule { generation, .. } = rc.trigger(&cfg(true)) else {
            panic!()
        };
        rc.reset(); // 누군가 거절해서 다시 매칭
        assert!(!rc.is_current(generation));
        assert!(matches!(rc.trigger(&cfg(true)), Trigger::Schedule { .. }));
    }

    #[test]
    fn disabled_does_nothing() {
        let mut rc = ReadyCheck::default();
        assert!(matches!(rc.trigger(&cfg(false)), Trigger::Skip));
        // 꺼진 상태의 트리거는 handled로 남지 않아야 도중에 켰을 때 동작한다
        assert!(matches!(rc.trigger(&cfg(true)), Trigger::Schedule { .. }));
    }

    #[test]
    fn pending_detection() {
        let d = serde_json::json!({"state":"InProgress","playerResponse":"None"});
        assert!(is_pending(&d));
        let d = serde_json::json!({"state":"InProgress","playerResponse":"Accepted"});
        assert!(!is_pending(&d));
    }
}
