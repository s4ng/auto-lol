//! 실행 중인 롤 클라이언트를 찾아 접속 정보를 얻는다.
//!
//! 1. `LeagueClientUx.exe` 커맨드라인의 `--app-port`, `--remoting-auth-token`
//! 2. 실패 시(관리자 권한 실행 등) 설치 폴더의 `lockfile`

use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
};

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

use super::Credentials;

const PROCESS_NAME: &str = "LeagueClientUx.exe";
const RIOT_INSTALLS_JSON: &str = r"C:\ProgramData\Riot Games\RiotClientInstalls.json";
const DEFAULT_INSTALL_DIR: &str = r"C:\Riot Games\League of Legends";

pub struct Discovery {
    sys: System,
}

impl Discovery {
    pub fn new() -> Result<Self, sysinfo::Error> {
        Ok(Self { sys: System::new()? })
    }

    /// 클라이언트가 실행 중이면 접속 정보를 반환한다. 블로킹 호출이다.
    pub fn find(&mut self) -> Option<Credentials> {
        // 1) 이름만으로 프로세스 탐색 (가벼움)
        self.sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing(),
        );
        let pid: Pid = self
            .sys
            .processes_by_exact_name(OsStr::new(PROCESS_NAME))
            .next()?
            .pid();

        // 2) 해당 프로세스만 커맨드라인/경로 갱신
        self.sys.refresh_processes_specifics(
            ProcessesToUpdate::Some(&[pid]),
            false,
            ProcessRefreshKind::nothing()
                .with_cmd(UpdateKind::Always)
                .with_exe(UpdateKind::Always),
        );
        let proc = self.sys.process(pid)?;

        let args: Vec<String> = proc
            .cmd()
            .iter()
            .map(|s| s.to_string_lossy().into_owned())
            .collect();
        if let Some((port, token)) = parse_cmdline(&args) {
            return Some(Credentials {
                port,
                token,
                pid: pid.as_u32(),
            });
        }

        tracing::debug!("커맨드라인에서 접속 정보를 찾지 못함, lockfile 시도");
        let exe_dir = proc.exe().and_then(Path::parent).map(Path::to_path_buf);
        lockfile_candidates(exe_dir).into_iter().find_map(|dir| {
            let content = std::fs::read_to_string(dir.join("lockfile")).ok()?;
            let (port, token) = parse_lockfile(&content)?;
            Some(Credentials {
                port,
                token,
                pid: pid.as_u32(),
            })
        })
    }
}

/// `--app-port=1234`, `--remoting-auth-token=abc` 형태의 인자를 파싱한다.
pub fn parse_cmdline(args: &[String]) -> Option<(u16, String)> {
    let mut port = None;
    let mut token = None;
    for arg in args {
        let arg = arg.trim().trim_matches('"');
        if let Some(v) = arg.strip_prefix("--app-port=") {
            port = v.parse().ok();
        } else if let Some(v) = arg.strip_prefix("--remoting-auth-token=") {
            token = Some(v.to_string());
        }
    }
    Some((port?, token.filter(|t| !t.is_empty())?))
}

/// `LeagueClient:{pid}:{port}:{password}:{protocol}` 형식의 lockfile을 파싱한다.
pub fn parse_lockfile(content: &str) -> Option<(u16, String)> {
    let parts: Vec<&str> = content.trim().split(':').collect();
    if parts.len() != 5 {
        return None;
    }
    let port = parts[2].parse().ok()?;
    let token = parts[3].to_string();
    (!token.is_empty()).then_some((port, token))
}

fn lockfile_candidates(exe_dir: Option<PathBuf>) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    dirs.extend(exe_dir);
    dirs.extend(installs_from_riot_client());
    dirs.push(PathBuf::from(DEFAULT_INSTALL_DIR));
    dirs.dedup();
    dirs
}

/// `RiotClientInstalls.json`의 `associated_client` 키가 게임 설치 경로다.
fn installs_from_riot_client() -> Vec<PathBuf> {
    let Ok(text) = std::fs::read_to_string(RIOT_INSTALLS_JSON) else {
        return Vec::new();
    };
    parse_riot_installs(&text)
}

fn parse_riot_installs(text: &str) -> Vec<PathBuf> {
    let Ok(json) = serde_json::from_str::<serde_json::Value>(text) else {
        return Vec::new();
    };
    json.get("associated_client")
        .and_then(|v| v.as_object())
        .map(|m| {
            m.keys()
                .filter(|k| k.contains("League of Legends"))
                .map(PathBuf::from)
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cmdline() {
        let args = vec![
            r"E:\Riot Games\League of Legends\LeagueClientUx.exe".to_string(),
            "--riotclient-auth-token=zzz".to_string(),
            "\"--app-port=54321\"".to_string(),
            "--remoting-auth-token=AbC-123_x".to_string(),
        ];
        assert_eq!(
            parse_cmdline(&args),
            Some((54321, "AbC-123_x".to_string()))
        );
    }

    #[test]
    fn cmdline_missing_token() {
        let args = vec!["--app-port=1".to_string()];
        assert_eq!(parse_cmdline(&args), None);
    }

    #[test]
    fn parses_lockfile() {
        assert_eq!(
            parse_lockfile("LeagueClient:1234:61234:s3cr3t:https\n"),
            Some((61234, "s3cr3t".to_string()))
        );
        assert_eq!(parse_lockfile("garbage"), None);
    }

    #[test]
    fn parses_riot_installs() {
        let text = r#"{
            "associated_client": {
                "E:/Riot Games/League of Legends/": "C:/Riot Games/Riot Client/RiotClientServices.exe",
                "E:/Riot Games/VALORANT/live/": "C:/Riot Games/Riot Client/RiotClientServices.exe"
            },
            "rc_default": "C:/Riot Games/Riot Client/RiotClientServices.exe"
        }"#;
        assert_eq!(
            parse_riot_installs(text),
            vec![PathBuf::from("E:/Riot Games/League of Legends/")]
        );
    }
}
