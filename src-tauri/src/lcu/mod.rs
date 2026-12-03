//! LCU(League Client Update) API 연결 계층.
//!
//! 엔드포인트/페이로드 형식은 패치마다 바뀔 수 있으므로 LCU 관련 지식은 이 모듈에 격리한다.

pub mod discovery;
pub mod http;
pub mod supervisor;
pub mod types;
pub mod ws;

/// LCU 자체 서명 인증서의 루트 CA (SHA-1 서명이라 rustls 대신 native-tls(Schannel) 사용).
pub(crate) const RIOT_ROOT_PEM: &[u8] = include_bytes!("../../resources/riotgames.pem");

/// 접속 정보: 포트와 인증 토큰.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Credentials {
    pub port: u16,
    pub token: String,
    pub pid: u32,
}

impl Credentials {
    pub fn basic_auth(&self) -> String {
        use base64::Engine;
        let raw = format!("riot:{}", self.token);
        format!(
            "Basic {}",
            base64::engine::general_purpose::STANDARD.encode(raw)
        )
    }
}
