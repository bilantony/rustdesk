use crate::ipc::{self, Data};
use hbb_common::{log, tokio, ResultType};
use std::io::Write;

pub const ARG_PREFIX: &str = "miadesk-support=";
const PIPE_PREFIX: &str = r"\\.\pipe\miaodonto-support-";
const TIMEOUT_MS: u64 = 1_000;

async fn read_status() -> ResultType<serde_json::Value> {
    let mut conn = ipc::connect(TIMEOUT_MS, "").await?;
    let mut id = String::new();
    let mut password = String::new();
    let mut online = false;
    let mut sessions = 0;

    conn.send(&Data::Config(("id".to_owned(), None))).await?;
    if let Some(Data::Config((_, Some(value)))) = conn.next_timeout(TIMEOUT_MS).await? {
        id = value;
    }
    conn.send(&Data::Config(("temporary-password".to_owned(), None)))
        .await?;
    if let Some(Data::Config((_, Some(value)))) = conn.next_timeout(TIMEOUT_MS).await? {
        password = value;
    }
    conn.send(&Data::OnlineStatus(None)).await?;
    if let Some(Data::OnlineStatus(Some((state, _)))) = conn.next_timeout(TIMEOUT_MS).await? {
        online = state > 0;
    }
    conn.send(&Data::VideoConnCount(None)).await?;
    if let Some(Data::VideoConnCount(Some(count))) = conn.next_timeout(TIMEOUT_MS).await? {
        sessions = count;
    }
    Ok(serde_json::json!({
        "id": id,
        "password": password,
        "online": online,
        "sessions": sessions,
    }))
}

/// Hosts without the main window while MiaOdonto keeps its end of the pipe open.
#[tokio::main(flavor = "current_thread")]
pub async fn run(token: &str) {
    if token.is_empty() || !token.chars().all(|c| c.is_ascii_alphanumeric()) {
        log::error!("Invalid support token");
        return;
    }
    let mut pipe = match std::fs::OpenOptions::new()
        .write(true)
        .open(format!("{PIPE_PREFIX}{token}"))
    {
        Ok(pipe) => pipe,
        Err(err) => {
            log::error!("Failed to open the support pipe: {err}");
            return;
        }
    };
    loop {
        let status = match read_status().await {
            Ok(status) => status,
            Err(err) => {
                log::trace!("Support status not ready: {err}");
                serde_json::json!({})
            }
        };
        if writeln!(pipe, "{status}").is_err() {
            log::info!("Support pipe closed, exiting");
            return;
        }
        hbb_common::sleep(1.0).await;
    }
}
