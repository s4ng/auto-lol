//! 수신한 LCU 이벤트를 JSONL로 저장한다. 테스트 fixture 수집용.
//!
//! 디버그 빌드에서는 항상, 릴리스 빌드에서는 `AUTO_LOL_RECORD=1`일 때만 켜진다.

use std::{
    fs::{self, File},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use crate::lcu::types::LcuEvent;

pub struct Recorder {
    path: PathBuf,
    out: BufWriter<File>,
}

impl Recorder {
    pub fn from_env(log_dir: &Path) -> Option<Self> {
        let enabled =
            cfg!(debug_assertions) || std::env::var("AUTO_LOL_RECORD").is_ok_and(|v| v == "1");
        if !enabled {
            return None;
        }
        let dir = log_dir.join("events");
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let path = dir.join(format!("events-{secs}.jsonl"));
        let file = fs::create_dir_all(&dir).and_then(|_| File::create(&path));
        match file {
            Ok(f) => Some(Self {
                path,
                out: BufWriter::new(f),
            }),
            Err(e) => {
                tracing::warn!("이벤트 기록 파일 생성 실패: {e}");
                None
            }
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn record(&mut self, ev: &LcuEvent) {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let line = serde_json::json!({
            "ts": ts,
            "uri": ev.uri,
            "eventType": ev.event_type,
            "data": ev.data,
        });
        let res = serde_json::to_writer(&mut self.out, &line)
            .map_err(std::io::Error::from)
            .and_then(|_| self.out.write_all(b"\n"))
            .and_then(|_| self.out.flush());
        if let Err(e) = res {
            tracing::warn!("이벤트 기록 실패: {e}");
        }
    }
}
