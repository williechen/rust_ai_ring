//! 三案原生程序共用的低敏結構化日誌入口。

use std::io;
use tracing_subscriber::EnvFilter;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum LogFormat {
    Json,
    Text,
}

impl LogFormat {
    fn from_env() -> io::Result<Self> {
        match std::env::var("RING_LOG_FORMAT") {
            Ok(value) if value.eq_ignore_ascii_case("json") => Ok(Self::Json),
            Ok(value) if value.eq_ignore_ascii_case("text") => Ok(Self::Text),
            Err(std::env::VarError::NotPresent) => Ok(Self::Text),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "RING_LOG_FORMAT 僅接受 json 或 text",
            )),
        }
    }
}

/// 依 `RING_LOG_FORMAT` 與 `RUST_LOG` 安裝程序日誌；不讀取或輸出任何業務秘密。
pub fn init(service_name: &'static str) -> io::Result<()> {
    let format = LogFormat::from_env()?;
    let filter = match std::env::var("RUST_LOG") {
        Ok(value) => EnvFilter::try_new(value)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "RUST_LOG 過濾條件無效"))?,
        Err(std::env::VarError::NotPresent) => EnvFilter::new("info"),
        Err(std::env::VarError::NotUnicode(_)) => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "RUST_LOG 編碼無效",
            ));
        }
    };

    match format {
        LogFormat::Json => tracing_subscriber::fmt()
            .json()
            .with_ansi(false)
            .with_env_filter(filter)
            .try_init(),
        LogFormat::Text => tracing_subscriber::fmt()
            .with_ansi(false)
            .with_env_filter(filter)
            .try_init(),
    }
    .map_err(io::Error::other)?;

    tracing::info!(
        "service.name" = service_name,
        event_name = "process_start",
        "程序啟動"
    );
    Ok(())
}

/// 僅記錄固定的失敗事件，不把可能含有秘密的底層錯誤寫進日誌。
pub fn startup_failed(service_name: &'static str) {
    tracing::error!(
        "service.name" = service_name,
        event_name = "process_start_failed",
        "程序啟動失敗"
    );
}

/// 固定業務事件不帶入帳號、角色名稱或檔案路徑。
pub fn business_event(service_name: &'static str, event_name: &'static str, outcome: &'static str) {
    tracing::info!(
        "service.name" = service_name,
        event_name,
        outcome,
        "業務操作結果"
    );
}
