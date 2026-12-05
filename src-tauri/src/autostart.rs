//! Windows 시작 프로그램 등록.
//!
//! `HKCU\...\Run`의 값 하나로 관리한다. 설치 프로그램(`windows/hooks.nsh`)도
//! 같은 이름과 인자로 등록하므로 둘을 함께 바꿔야 한다.

/// 시작 프로그램으로 실행될 때 붙는 인자. 이 인자로 켜지면 창 없이 트레이로 시작한다.
pub const ARG: &str = "--autostart";

#[cfg(windows)]
mod imp {
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};

    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const VALUE: &str = "Auto LoL";

    pub fn is_enabled() -> bool {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(RUN_KEY)
            .and_then(|k| k.get_value::<String, _>(VALUE))
            .is_ok()
    }

    pub fn set(on: bool) -> std::io::Result<()> {
        let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN_KEY)?;
        if on {
            let exe = std::env::current_exe()?;
            key.set_value(VALUE, &format!("\"{}\" {}", exe.display(), super::ARG))
        } else {
            match key.delete_value(VALUE) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                r => r,
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn is_enabled() -> bool {
        false
    }
    pub fn set(_on: bool) -> std::io::Result<()> {
        Err(std::io::Error::other("Windows에서만 지원합니다"))
    }
}

pub use imp::{is_enabled, set};

/// 이번 실행이 시작 프로그램으로 켜진 것인가
pub fn launched_at_login() -> bool {
    std::env::args().any(|a| a == ARG)
}
