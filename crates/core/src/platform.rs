use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use obnovlyator_common::{config_dir, AppConfig};
use tokio::process::Command;
use tokio::time::timeout;
use tracing::info;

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

    let log_path = designer_log_path(label);
    if let Some(parent) = log_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::remove_file(&log_path);

    let mut args = base_designer_args(config);
    args.extend(extra_args.iter().map(|s| (*s).to_string()));
    args.push(cli_value("/Out", &log_path.to_string_lossy()));

    info!(step = label, log = %log_path.display(), "запуск DESIGNER");

    let output = timeout(
        step_timeout,
        Command::new(&exe)
            .current_dir(&config.platform.bin_dir)
            .args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .output(),
    )
    .await
    .map_err(|_| anyhow::anyhow!("DESIGNER ({label}) превысил таймаут"))?
    .with_context(|| format!("не удалось запустить DESIGNER ({label})"))?;

    let log_text = read_log_text(&log_path);
    evaluate_designer_result(label, &log_text, output.status.success())
}

fn evaluate_designer_result(label: &str, log: &str, exit_success: bool) -> Result<()> {
    for marker in blocking_error_markers() {
        if log.contains(marker) {
            bail!("DESIGNER ({label}): {log}");
        }
    }

    if success_markers(label)
        .iter()
        .any(|marker| log.contains(marker))
    {
        return Ok(());
    }

    if exit_success {
        return Ok(());
    }

    if log.trim().is_empty() {
        bail!("DESIGNER ({label}) завершился с ошибкой, лог пуст");
    }

    bail!("DESIGNER ({label}): {log}");
}

fn blocking_error_markers() -> &'static [&'static str] {
    &[
        "Ошибка блокировки",
        "ошибка блокировки",
        "Ошибка подключения",
        "Ошибка аутентификации",
        "Недостаточно прав",
        "Исключение",
    ]
}

fn success_markers(label: &str) -> &'static [&'static str] {
    match label {
        "bind_repository" => &[
            "Подключение информационной базы к хранилищу успешно завершено",
            "информационная база уже подключена к хранилищу",
        ],
        "update_from_repository" => &[
            "Обновление конфигурации из хранилища успешно завершено",
            "Операция с хранилищем конфигурации завершена",
        ],
        "update_database" => &[
            "Обновление конфигурации базы данных успешно завершено",
            "Конфигурация базы данных успешно обновлена",
        ],
        _ => &[],
    }
}

fn cli_value(key: &str, value: &str) -> String {
    format!(r#"{key}"{value}""#)
}

fn read_log_text(path: &Path) -> String {
    let bytes = std::fs::read(path).unwrap_or_default();
    String::from_utf8_lossy(&bytes).trim().to_string()
}

fn designer_log_path(label: &str) -> PathBuf {
    config_dir().join("logs").join(format!("{label}.log"))
}

fn base_designer_args(config: &AppConfig) -> Vec<String> {
    vec![
        "DESIGNER".into(),
        cli_value("/S", &config.database.connection_string()),
        cli_value("/N", &config.database.user),
        cli_value("/P", &config.database.password),
        "/DisableStartupDialogs".into(),
        "/DisableStartupMessages".into(),
    ]
}

pub fn repository_args(config: &AppConfig) -> Vec<String> {
    vec![
        cli_value("/ConfigurationRepositoryF", &config.repository.url),
        cli_value("/ConfigurationRepositoryN", &config.repository.user),
        cli_value(
            "/ConfigurationRepositoryP",
            &config.repository.password,
        ),
    ]
}

pub async fn bind_repository(config: &AppConfig, step_timeout: Duration) -> Result<()> {
    if !config.repository.bind_before_update {
        info!("bind_repository пропущен (bind_before_update = false)");
        return Ok(());
    }

    let mut args = repository_args(config);
    args.push("/ConfigurationRepositoryBindCfg".into());
    args.push("-forceBindAlreadyBindedUser".into());
    args.push("-forceReplaceCfg".into());
    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    run_designer_step(config, "bind_repository", &arg_refs, step_timeout).await
}

pub async fn update_from_repository(config: &AppConfig, step_timeout: Duration) -> Result<()> {
    let mut args = repository_args(config);
    args.push("/ConfigurationRepositoryUpdateCfg".into());
    args.push("-force".into());
    args.push("-revised".into());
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_value_has_no_trailing_semicolon() {
        assert_eq!(
            cli_value("/S", r"my-server\my_base"),
            r#"/S"my-server\my_base""#
        );
    }

    #[test]
    fn accepts_success_log_despite_failed_exit_code() {
        let log = "Обновление конфигурации из хранилища успешно завершено";
        assert!(evaluate_designer_result("update_from_repository", log, false).is_ok());
    }

    #[test]
    fn rejects_configurator_lock_error() {
        let log = "Ошибка блокировки информационной базы для конфигурирования.";
        assert!(evaluate_designer_result("bind_repository", log, false).is_err());
    }
}
