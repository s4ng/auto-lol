//! LCU WebSocket(WAMP 1.0) 이벤트 스트림.

use futures_util::{SinkExt, Stream, StreamExt};
use serde_json::Value;
use tokio_tungstenite::{
    Connector, MaybeTlsStream, WebSocketStream, connect_async_tls_with_config,
    tungstenite::{self, Message, client::IntoClientRequest, http::HeaderValue},
};

use super::{Credentials, RIOT_ROOT_PEM, types::LcuEvent};

type Ws = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;

const WAMP_SUBSCRIBE: u8 = 5;
const WAMP_EVENT: u8 = 8;

/// 구독할 토픽. URI의 `/`를 `_`로 바꾼 형태다.
pub const TOPICS: &[&str] = &[
    "OnJsonApiEvent_lol-gameflow_v1_gameflow-phase",
    "OnJsonApiEvent_lol-matchmaking_v1_ready-check",
    "OnJsonApiEvent_lol-champ-select_v1_session",
];

#[derive(Debug, thiserror::Error)]
pub enum WsError {
    #[error("WebSocket: {0}")]
    Ws(#[from] tungstenite::Error),
    #[error("TLS: {0}")]
    Tls(#[from] native_tls::Error),
}

pub struct LcuWs {
    inner: Ws,
}

impl LcuWs {
    pub async fn connect(creds: &Credentials) -> Result<Self, WsError> {
        let mut req = format!("wss://127.0.0.1:{}/", creds.port).into_client_request()?;
        let headers = req.headers_mut();
        headers.insert(
            "Authorization",
            HeaderValue::from_str(&creds.basic_auth()).expect("유효한 헤더 값"),
        );

        let tls = native_tls::TlsConnector::builder()
            .add_root_certificate(native_tls::Certificate::from_pem(RIOT_ROOT_PEM)?)
            .danger_accept_invalid_hostnames(true)
            .build()?;

        let (inner, _) =
            connect_async_tls_with_config(req, None, true, Some(Connector::NativeTls(tls))).await?;
        Ok(Self { inner })
    }

    pub async fn subscribe(&mut self, topics: &[&str]) -> Result<(), WsError> {
        for topic in topics {
            let msg = serde_json::json!([WAMP_SUBSCRIBE, topic]).to_string();
            self.inner.send(Message::text(msg)).await?;
        }
        Ok(())
    }

    /// 연결이 끊길 때까지 이벤트를 내보낸다. 파싱할 수 없는 메시지는 건너뛴다.
    pub fn events(self) -> impl Stream<Item = Result<LcuEvent, WsError>> {
        self.inner.filter_map(|msg| async move {
            match msg {
                Ok(Message::Text(text)) => parse_event(&text).map(Ok),
                Ok(_) => None, // ping/pong/binary는 무시 (pong 응답은 tungstenite가 처리)
                Err(e) => Some(Err(e.into())),
            }
        })
    }
}

/// `[8, "OnJsonApiEvent_...", { uri, eventType, data }]`
pub fn parse_event(text: &str) -> Option<LcuEvent> {
    let Value::Array(mut arr) = serde_json::from_str::<Value>(text).ok()? else {
        return None;
    };
    if arr.len() < 3 || arr[0].as_u64() != Some(WAMP_EVENT as u64) {
        return None;
    }
    serde_json::from_value(arr.swap_remove(2)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_wamp_event() {
        let text = r#"[8,"OnJsonApiEvent_lol-gameflow_v1_gameflow-phase",{"data":"ChampSelect","eventType":"Update","uri":"/lol-gameflow/v1/gameflow-phase"}]"#;
        let ev = parse_event(text).unwrap();
        assert_eq!(ev.uri, "/lol-gameflow/v1/gameflow-phase");
        assert_eq!(ev.event_type, "Update");
        assert_eq!(ev.data, Value::String("ChampSelect".into()));
    }

    #[test]
    fn ignores_non_event() {
        assert!(parse_event("").is_none());
        assert!(parse_event(r#"[0,"session","1",""]"#).is_none());
    }

    #[test]
    fn delete_without_data() {
        let text = r#"[8,"x",{"eventType":"Delete","uri":"/lol-champ-select/v1/session"}]"#;
        let ev = parse_event(text).unwrap();
        assert_eq!(ev.event_type, "Delete");
        assert!(ev.data.is_null());
    }
}
