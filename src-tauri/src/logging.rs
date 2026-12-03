use std::path::Path;

use tracing_subscriber::{EnvFilter, fmt, layer::SubscriberExt, util::SubscriberInitExt};

/// 콘솔 + 일별 롤링 파일(`{app_log_dir}/auto-lol.log.YYYY-MM-DD`) 로그.
/// 필터는 `RUST_LOG`로 덮어쓸 수 있다.
pub fn init(log_dir: &Path) {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,auto_lol_lib=debug"));

    let file = tracing_appender::rolling::Builder::new()
        .rotation(tracing_appender::rolling::Rotation::DAILY)
        .filename_prefix("auto-lol.log")
        .max_log_files(7)
        .build(log_dir)
        .ok();

    let registry = tracing_subscriber::registry()
        .with(filter)
        .with(fmt::layer().with_target(false));

    match file {
        Some(file) => {
            let _ = registry
                .with(fmt::layer().with_ansi(false).with_writer(file))
                .try_init();
        }
        None => {
            let _ = registry.try_init();
        }
    }
}
