use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use obnovlyator_common::AppConfig;
use tokio::process::Command;
use tokio::time::timeout;
use tracing::{info, warn};

pub async fn run_designer_step(
    config: &AppConfig,
    label: &str,
    extra_args: &[&str],
    step_timeout: Duration,
) -> Result<()> {
    let exe = config.platform.designer_exe();
    if !exe.exists() {
        bail!("не найден 1cv8.exe: {}", exe.display());
    }

    let mut args = base_designer_args(config);
    args.extend(extra_args.iter().map(|s| (*s).to_string()));

    info!(step = label, "запуск DESIGNER");
    let mut child = Command::new(&exe)
        .args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .with_context(|| format!("не удалось запустить DESIGNER ({label})"))?;

    let wait = child.wait();
    match timeout(step_timeout, wait).await {
        Ok(Ok(status)) if status.success() => Ok(()),
        Ok(Ok(status)) => bail!("DESIGNER ({label}) завершился с кодом {status}"),
        Ok(Err(err)) => Err(err).with_context(|| format!("ошибка ожидания DESIGNER ({label})")),
        Err(_) => {
            warn!(step = label, "таймаут DESIGNER, завершение процесса");
            let _ = child.kill().await;
            bail!("DESIGNER ({label}) превысил таймаут");
        }
    }
}

fn base_designer_args(config: &AppConfig) -> Vec<String> {
    vec![
        "DESIGNER".into(),
        format!(r#"/S"{}";"#, config.database.connection_string()),
        format!(r#"/N"{}";"#, config.database.user),
        format!(r#"/P"{}";"#, config.database.password),
        "/DisableStartupDialogs".into(),
        "/DisableStartupMessages".into(),
    ]
}

pub fn repository_args(config: &AppConfig) -> Vec<String> {
    vec![
        format!(r#"/ConfigurationRepositoryF"{}";"#, config.repository.url),
        format!(r#"/ConfigurationRepositoryN"{}";"#, config.repository.user),
        format!(r#"/ConfigurationRepositoryP"{}";"#, config.repository.password),
    ]
}

pub async fn bind_repository(config: &AppConfig, step_timeout: Duration) -> Result<()> {
    let mut args = repository_args(config);
    args.push("/ConfigurationRepositoryBindCfg".into());
    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    run_designer_step(config, "bind_repository", &arg_refs, step_timeout).await
}

pub async fn update_from_repository(config: &AppConfig, step_timeout: Duration) -> Result<()> {
    let mut args = repository_args(config);
    args.push("/ConfigurationRepositoryUpdateCfg".into());
    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    run_designer_step(config, "update_from_repository", &arg_refs, step_timeout).await
}

pub async fn update_database(config: &AppConfig, step_timeout: Duration) -> Result<()> {
    run_designer_step(
        config,
        "update_database",
        &["/UpdateDBCfg", "-force"],
        step_timeout,
    )
    .await
}

pub async fn kill_all_1cv8() -> Result<()> {
    let status = Command::new("taskkill")
        .args(["/F", "/IM", "1cv8.exe", "/T"])
        .status()
        .await
        .context("не удалось выполнить taskkill")?;

    if status.success() || status.code() == Some(128) {
        Ok(())
    } else {
        bail!("taskkill завершился с кодом {status:?}");
    }
}

pub fn platform_bin_dir(config: &AppConfig) -> PathBuf {
    config.platform.bin_dir.clone()
}
