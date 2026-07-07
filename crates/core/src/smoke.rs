use std::process::Stdio;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use obnovlyator_common::AppConfig;
use tokio::process::Command;
use tokio::time::timeout;
use tracing::info;

fn cli_value(key: &str, value: &str) -> String {
    format!(r#"{key}"{value}""#)
}

pub async fn smoke_test(config: &AppConfig, step_timeout: Duration) -> Result<()> {
    if let Some(epf) = &config.platform.smoke_epf {
        run_enterprise_execute(config, epf, step_timeout).await
    } else {
        run_enterprise_quit_command(config, step_timeout).await
    }
}

async fn run_enterprise_quit_command(config: &AppConfig, step_timeout: Duration) -> Result<()> {
    let exe = config.platform.enterprise_exe();
    if !exe.exists() {
        bail!("не найден 1cv8.exe: {}", exe.display());
    }

    info!("smoke-test ENTERPRISE /C ЗавершитьРаботуСистемы");

    let mut child = Command::new(&exe)
        .current_dir(&config.platform.bin_dir)
        .args([
            "ENTERPRISE",
            &cli_value("/S", &config.database.connection_string()),
            &cli_value("/N", &config.database.user),
            &cli_value("/P", &config.database.password),
            "/DisableStartupDialogs",
            "/DisableStartupMessages",
            r#"/C"ЗавершитьРаботуСистемы;""#,
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .context("не удалось запустить ENTERPRISE smoke-test")?;

    match timeout(step_timeout, child.wait()).await {
        Ok(Ok(status)) if status.success() => Ok(()),
        Ok(Ok(status)) => bail!("smoke-test завершился с кодом {status}"),
        Ok(Err(err)) => Err(err).context("ошибка ожидания smoke-test"),
        Err(_) => {
            let _ = child.kill().await;
            bail!("smoke-test превысил таймаут");
        }
    }
}

async fn run_enterprise_execute(
    config: &AppConfig,
    epf: &std::path::Path,
    step_timeout: Duration,
) -> Result<()> {
    let exe = config.platform.enterprise_exe();
    if !epf.exists() {
        bail!("не найден smoke EPF: {}", epf.display());
    }

    info!(epf = %epf.display(), "smoke-test ENTERPRISE /Execute");

    let mut child = Command::new(&exe)
        .current_dir(&config.platform.bin_dir)
        .args([
            "ENTERPRISE",
            &cli_value("/S", &config.database.connection_string()),
            &cli_value("/N", &config.database.user),
            &cli_value("/P", &config.database.password),
            "/DisableStartupDialogs",
            "/DisableStartupMessages",
            &cli_value("/Execute", &epf.to_string_lossy()),
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .context("не удалось запустить ENTERPRISE /Execute smoke-test")?;

    match timeout(step_timeout, child.wait()).await {
        Ok(Ok(status)) if status.success() => Ok(()),
        Ok(Ok(status)) => bail!("smoke-test /Execute завершился с кодом {status}"),
        Ok(Err(err)) => Err(err).context("ошибка ожидания smoke-test /Execute"),
        Err(_) => {
            let _ = child.kill().await;
            bail!("smoke-test /Execute превысил таймаут");
        }
    }
}
