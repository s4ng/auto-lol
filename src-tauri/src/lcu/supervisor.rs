//! 클라이언트 탐지 → 연결 → 이벤트 전달 → 끊기면 재탐지를 반복한다.

use std::{sync::Arc, time::Duration};

use futures_util::StreamExt;
use tokio::sync::mpsc;

use super::{
    Credentials,
    discovery::Discovery,
    http::LcuHttp,
    types::uri,
    ws::{LcuWs, TOPICS},
};
use crate::{
    engine::EngineMsg,
    state::{AppState, ConnectionState},
};

const DISCOVERY_INTERVAL: Duration = Duration::from_secs(3);
const RECONNECT_BACKOFF: Duration = Duration::from_secs(2);
/// 클라이언트 기동 직후에는 API가 아직 준비되지 않으므로 이 시간 동안 재시도한다.
const READY_TIMEOUT: Duration = Duration::from_secs(90);
const READY_POLL: Duration = Duration::from_secs(1);

pub async fn run(state: Arc<AppState>, engine: mpsc::Sender<EngineMsg>) {
    let mut discovery = match Discovery::new() {
        Ok(d) => Some(d),
        Err(e) => {
            tracing::error!("프로세스 조회를 초기화할 수 없음: {e}");
            state.log_warn("롤 클라이언트를 찾지 못하는 상태입니다. 앱을 다시 켜 주세요");
            return;
        }
    };
    loop {
        state.set_connection(ConnectionState::Searching);

        let creds = loop {
            // sysinfo 조회는 블로킹이므로 블로킹 스레드에서 수행
            let mut d = discovery.take().expect("discovery는 항상 반환된다");
            let (d, found) = tokio::task::spawn_blocking(move || {
                let found = d.find();
                (d, found)
            })
            .await
            .expect("discovery 태스크 패닉");
            discovery = Some(d);
            if let Some(c) = found {
                break c;
            }
            tokio::time::sleep(DISCOVERY_INTERVAL).await;
        };

        tracing::info!("클라이언트 발견 (pid {}, port {})", creds.pid, creds.port);
        state.set_connection(ConnectionState::Connecting { port: creds.port });

        match session(&creds, &state, &engine).await {
            Ok(()) => state.log_info("롤 클라이언트가 종료되어 연결이 끊겼습니다"),
            Err(e) => {
                tracing::warn!("연결 실패: {e:#}");
                state.log_warn("롤 클라이언트에 연결하지 못했습니다. 잠시 뒤 다시 시도합니다");
            }
        }
        let _ = engine.send(EngineMsg::Disconnected).await;
        tokio::time::sleep(RECONNECT_BACKOFF).await;
    }
}

async fn session(
    creds: &Credentials,
    state: &AppState,
    engine: &mpsc::Sender<EngineMsg>,
) -> anyhow::Result<()> {
    let http = LcuHttp::new(creds)?;
    wait_until_ready(&http).await?;

    let mut ws = LcuWs::connect(creds).await?;
    ws.subscribe(TOPICS).await?;

    state.set_connection(ConnectionState::Connected { port: creds.port });
    state.log_info("롤 클라이언트에 연결했습니다");
    engine
        .send(EngineMsg::Connected(http))
        .await
        .map_err(|_| anyhow::anyhow!("엔진이 종료됨"))?;

    let mut events = Box::pin(ws.events());
    while let Some(ev) = events.next().await {
        engine
            .send(EngineMsg::Event(ev?))
            .await
            .map_err(|_| anyhow::anyhow!("엔진이 종료됨"))?;
    }
    Ok(())
}

async fn wait_until_ready(http: &LcuHttp) -> anyhow::Result<()> {
    let deadline = tokio::time::Instant::now() + READY_TIMEOUT;
    loop {
        match http.get(uri::GAMEFLOW_PHASE).await {
            Ok(Some(_)) => return Ok(()),
            Ok(None) => tracing::debug!("LCU API 준비 중 (404)"),
            Err(e) => tracing::debug!("LCU API 준비 중: {e}"),
        }
        if tokio::time::Instant::now() >= deadline {
            anyhow::bail!("LCU API가 {}초 안에 준비되지 않음", READY_TIMEOUT.as_secs());
        }
        tokio::time::sleep(READY_POLL).await;
    }
}
