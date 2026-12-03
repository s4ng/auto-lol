use std::time::Duration;

use reqwest::{Certificate, Method, StatusCode, header};
use serde_json::Value;

use super::{Credentials, RIOT_ROOT_PEM};

#[derive(Debug, thiserror::Error)]
pub enum LcuError {
    #[error("요청 실패: {0}")]
    Request(#[from] reqwest::Error),
    #[error("HTTP {status}: {body}")]
    Status { status: StatusCode, body: String },
}

/// LCU REST 클라이언트. 복제 비용이 낮다(내부 Arc).
#[derive(Clone)]
pub struct LcuHttp {
    client: reqwest::Client,
    base: String,
}

impl LcuHttp {
    pub fn new(creds: &Credentials) -> Result<Self, LcuError> {
        let mut headers = header::HeaderMap::new();
        let mut auth = header::HeaderValue::from_str(&creds.basic_auth())
            .expect("base64 문자열은 항상 유효한 헤더 값");
        auth.set_sensitive(true);
        headers.insert(header::AUTHORIZATION, auth);
        headers.insert(
            header::ACCEPT,
            header::HeaderValue::from_static("application/json"),
        );

        let client = reqwest::Client::builder()
            .tls_backend_native()
            .add_root_certificate(Certificate::from_pem(RIOT_ROOT_PEM)?)
            // LCU 인증서의 이름이 127.0.0.1과 맞지 않으므로 호스트네임 검증만 끈다.
            // 체인 검증(Riot 루트 CA)은 유지되며, 접속 대상은 항상 루프백이다.
            .tls_danger_accept_invalid_hostnames(true)
            .default_headers(headers)
            .timeout(Duration::from_secs(5))
            .no_proxy()
            .build()?;

        Ok(Self {
            client,
            base: format!("https://127.0.0.1:{}", creds.port),
        })
    }

    /// GET. 404는 "해당 리소스 없음"(예: 챔프 선택 중이 아님)으로 보고 `None`을 반환한다.
    pub async fn get(&self, path: &str) -> Result<Option<Value>, LcuError> {
        match self.send(Method::GET, path, None).await {
            Ok(v) => Ok(Some(v)),
            Err(LcuError::Status { status, .. }) if status == StatusCode::NOT_FOUND => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// 바이너리 GET (아이콘 등).
    pub async fn get_bytes(&self, path: &str) -> Result<Vec<u8>, LcuError> {
        let res = self
            .client
            .get(format!("{}{}", self.base, path))
            .send()
            .await?;
        let status = res.status();
        if !status.is_success() {
            return Err(LcuError::Status {
                status,
                body: String::new(),
            });
        }
        Ok(res.bytes().await?.to_vec())
    }

    pub async fn post(&self, path: &str, body: Option<&Value>) -> Result<Value, LcuError> {
        self.send(Method::POST, path, body).await
    }

    pub async fn patch(&self, path: &str, body: &Value) -> Result<Value, LcuError> {
        self.send(Method::PATCH, path, Some(body)).await
    }

    async fn send(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, LcuError> {
        let mut req = self
            .client
            .request(method, format!("{}{}", self.base, path));
        if let Some(b) = body {
            req = req.json(b);
        }
        let res = req.send().await?;
        let status = res.status();
        let text = res.text().await?;
        if !status.is_success() {
            return Err(LcuError::Status { status, body: text });
        }
        if text.is_empty() {
            return Ok(Value::Null);
        }
        Ok(serde_json::from_str(&text).unwrap_or(Value::String(text)))
    }
}
