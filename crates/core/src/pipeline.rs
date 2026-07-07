use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use chrono::Local;
use obnovlyator_common::AppConfig;
use tokio::sync::Mutex;
use tracing::{error, info};

use crate::mail::notify_safe;
use crate::platform::{
    bind_repository, kill_all_1cv8, update_database, update_from_repository,
};
use crate::sessions::terminate_sessions;
use crate::smoke::smoke_test;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateOutcome {
    Success,
    Failed,
    Killed,
}

pub struct UpdateResult {
    pub outcome: UpdateOutcome,
    pub message: String,
}

pub struct UpdatePipeline {
    config: AppConfig,
    run_lock: Arc<Mutex<()>>,
}

impl UpdatePipeline {
    pub fn new(config: AppConfig) -> Self {
        Self {
            config,
            run_lock: Arc::new(Mutex::new(())),
        }
    }

    pub fn run_lock(&self) -> Arc<Mutex<()>> {
        Arc::clone(&self.run_lock)
    }

    pub fn is_running(&self) -> bool {
        self.run_lock.try_lock().is_err()
    }

    pub async fn run_scheduled(&self) -> UpdateResult {
        self.run(true).await
    }

    pub async fn run_manual(&self) -> UpdateResult {
        self.run(false).await
    }

    async fn run(&self, scheduled: bool) -> UpdateResult {
        let _guard = self.run_lock.lock().await;
        let started = Local::now();

        info!(scheduled, "старт обновления");

        let steps = if scheduled {
            let deadline = match deadline_today(&self.config) {
                Ok(value) => value,
                Err(err) => {
                    return self
                        .finish(
                            UpdateOutcome::Failed,
                            format!("некорректный deadline в конфиге: {err}"),
                            scheduled,
                        )
                        .await;
                }
            };

            tokio::select! {
                outcome = self.execute_steps() => outcome,
                _ = sleep_until(deadline) => {
                    let _ = kill_all_1cv8().await;
                    Err(anyhow::anyhow!("превышен дедлайн, процессы 1cv8 завершены"))
                }
            }
        } else {
            self.execute_steps().await
        };

        match steps {
            Ok(()) => match smoke_test(&self.config, Duration::from_secs(15 * 60)).await {
                Ok(()) => {
                    self.finish(
                        UpdateOutcome::Success,
                        format!(
                            "обновление завершено успешно в {}",
                            started.format("%H:%M:%S")
                        ),
                        scheduled,
                    )
                    .await
                }
                Err(err) => {
                    self.finish(
                        UpdateOutcome::Failed,
                        format!("smoke-test не прошёл: {err:#}"),
                        scheduled,
                    )
                    .await
                }
            },
            Err(err) if scheduled && err.to_string().contains("дедлайн") => {
                self.finish(UpdateOutcome::Killed, err.to_string(), scheduled)
                    .await
            }
            Err(err) => {
                self.finish(
                    UpdateOutcome::Failed,
                    format!("ошибка обновления: {err:#}"),
                    scheduled,
                )
                .await
            }
        }
    }

    async fn execute_steps(&self) -> Result<()> {
        terminate_sessions(&self.config).await?;
        tokio::time::sleep(Duration::from_secs(30)).await;

        let step_timeout = Duration::from_secs(60 * 60);

        // Для ежедневного обновления достаточно UpdateCfg с параметрами хранилища.
        // Bind выполняется только если явно включён bind_before_update.
        bind_repository(&self.config, step_timeout).await?;
        update_from_repository(&self.config, step_timeout).await?;
        update_database(&self.config, step_timeout).await?;

        Ok(())
    }

    async fn finish(
        &self,
        outcome: UpdateOutcome,
        message: String,
        scheduled: bool,
    ) -> UpdateResult {
        let subject = match outcome {
            UpdateOutcome::Success => "[Obnovlyator] OK",
            UpdateOutcome::Failed => "[Obnovlyator] FAIL",
            UpdateOutcome::Killed => "[Obnovlyator] KILLED",
        };

        let body = format!(
            "База: {ref_name}\nСценарий: {mode}\n{message}\n",
            ref_name = self.config.database.reference,
            mode = if scheduled { "auto" } else { "manual" },
        );

        notify_safe(subject, &body).await;

        if matches!(outcome, UpdateOutcome::Failed | UpdateOutcome::Killed) {
            error!(%message, "обновление завершилось с ошибкой");
        } else {
            info!(%message, "обновление завершилось успешно");
        }

        UpdateResult { outcome, message }
    }
}

fn deadline_today(config: &AppConfig) -> Result<chrono::DateTime<Local>> {
    let deadline = config
        .schedule
        .deadline()
        .map_err(|err| anyhow::anyhow!("{err}"))?;
    let today = Local::now().date_naive();
    today
        .and_time(deadline)
        .and_local_timezone(Local)
        .single()
        .ok_or_else(|| anyhow::anyhow!("не удалось построить локальное время deadline"))
}

async fn sleep_until(deadline: chrono::DateTime<Local>) {
    let now = Local::now();
    if deadline > now {
        if let Ok(duration) = (deadline - now).to_std() {
            tokio::time::sleep(duration).await;
        }
    }
}

/// Автозапуск только в минутном окне schedule.auto_time (например 07:00–07:01).
pub fn should_run_auto_now(config: &AppConfig, last_auto_run_date: &Option<String>) -> bool {
    let Ok(auto_time) = config.schedule.auto_time() else {
        return false;
    };

    let now = Local::now();
    let today = now.format("%Y-%m-%d").to_string();

    if last_auto_run_date.as_deref() == Some(today.as_str()) {
        return false;
    }

    let Some(trigger) = now
        .date_naive()
        .and_time(auto_time)
        .and_local_timezone(Local)
        .single()
    else {
        return false;
    };

    let elapsed = now - trigger;
    elapsed >= chrono::Duration::zero() && elapsed < chrono::Duration::minutes(1)
}
