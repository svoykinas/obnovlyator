mod api;
mod scheduler;
mod service;

use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use obnovlyator_common::{
    config_path, load_config, load_state, save_state, RunStatus, StatusSnapshot,
};
use obnovlyator_core::{UpdateOutcome, UpdatePipeline};
use tokio::sync::RwLock;
use tracing::{error, info};
use tracing_subscriber::EnvFilter;

use crate::api::AppState;
use crate::scheduler::Scheduler;

const SERVICE_NAME: &str = "ObnovlyatorService";

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env().add_directive("info".parse()?))
        .init();

    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|arg| arg == "--console") {
        return run_console();
    }

    service::start_dispatcher()
        .context("не удалось запустить диспетчер Windows Service")?;

    Ok(())
}

fn run_console() -> Result<()> {
    info!("режим консоли (--console)");
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("не удалось создать tokio runtime")?;
    runtime.block_on(async {
        let (_tx, shutdown) = tokio::sync::watch::channel(false);
        run_service_body(shutdown).await
    })
}

async fn run_service_body(mut shutdown: tokio::sync::watch::Receiver<bool>) -> Result<()> {
    let config = load_config(config_path()).map_err(|err| anyhow::anyhow!("{err}"))?;
    let pipeline = Arc::new(UpdatePipeline::new(config.clone()));

    let snapshot = load_state(obnovlyator_common::state_path());
    let status = Arc::new(RwLock::new(snapshot));

    let scheduler_shutdown = shutdown.clone();
    let scheduler = Scheduler::new(
        Arc::clone(&pipeline),
        Arc::clone(&status),
        config.clone(),
    );
    scheduler.spawn(scheduler_shutdown);

    let app_state = AppState {
        pipeline,
        status: Arc::clone(&status),
    };

    let addr = format!("127.0.0.1:{}", config.service.api_port);
    info!(%addr, "HTTP API сервиса");

    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .with_context(|| format!("не удалось слушать {addr}"))?;

    let router = api::router(app_state);
    axum::serve(listener, router)
        .with_graceful_shutdown(crate::service::wait_for_shutdown(shutdown))
        .await
        .context("HTTP сервер завершился с ошибкой")?;

    Ok(())
}

pub async fn apply_update_result(status: &Arc<RwLock<StatusSnapshot>>, result: obnovlyator_core::UpdateResult, auto: bool) {
    let mut guard = status.write().await;
    guard.status = match result.outcome {
        UpdateOutcome::Success => RunStatus::Success,
        UpdateOutcome::Failed => RunStatus::Failed,
        UpdateOutcome::Killed => RunStatus::Killed,
    };
    guard.last_message = result.message;
    guard.last_finished_at = Some(chrono::Utc::now());
    if auto {
        guard.last_auto_run_date = Some(obnovlyator_common::today_local());
    }
    let _ = save_state(obnovlyator_common::state_path(), &guard);
}

pub async fn set_running(status: &Arc<RwLock<StatusSnapshot>>) {
    let mut guard = status.write().await;
    guard.status = RunStatus::Running;
    guard.last_message = "обновление выполняется".into();
    let _ = save_state(obnovlyator_common::state_path(), &guard);
}

pub async fn spawn_manual_run(pipeline: Arc<UpdatePipeline>, status: Arc<RwLock<StatusSnapshot>>) {
    if pipeline.is_running() {
        return;
    }

    set_running(&status).await;

    tokio::spawn(async move {
        let result = pipeline.run_manual().await;
        apply_update_result(&status, result, false).await;
    });
}

pub async fn spawn_scheduled_run(pipeline: Arc<UpdatePipeline>, status: Arc<RwLock<StatusSnapshot>>) {
    if pipeline.is_running() {
        return;
    }

    set_running(&status).await;

    tokio::spawn(async move {
        let result = pipeline.run_scheduled().await;
        apply_update_result(&status, result, true).await;
    });
}

pub fn log_service_error(err: impl std::fmt::Display) {
    error!(error = %err, "ошибка сервиса");
}

pub const SERVICE_TYPE: windows_service::service::ServiceType =
    windows_service::service::ServiceType::OWN_PROCESS;

pub fn service_loop(async_main: impl std::future::Future<Output = Result<()>>) -> Result<()> {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("runtime")?
        .block_on(async_main)
}

pub fn poll_interval() -> Duration {
    Duration::from_secs(15)
}
