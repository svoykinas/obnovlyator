use std::sync::Arc;

use obnovlyator_common::{AppConfig, StatusSnapshot};
use obnovlyator_core::{should_run_auto_now, UpdatePipeline};
use tokio::sync::{watch, RwLock};
use tracing::info;

use crate::{poll_interval, spawn_scheduled_run};

pub struct Scheduler {
    pipeline: Arc<UpdatePipeline>,
    status: Arc<RwLock<StatusSnapshot>>,
    config: AppConfig,
}

impl Scheduler {
    pub fn new(
        pipeline: Arc<UpdatePipeline>,
        status: Arc<RwLock<StatusSnapshot>>,
        config: AppConfig,
    ) -> Self {
        Self {
            pipeline,
            status,
            config,
        }
    }

    pub fn spawn(self, mut shutdown: watch::Receiver<bool>) {
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(poll_interval());
            loop {
                tokio::select! {
                    _ = ticker.tick() => {
                        if self.pipeline.is_running() {
                            continue;
                        }

                        let last_auto = {
                            self.status
                                .read()
                                .await
                                .last_auto_run_date
                                .clone()
                        };

                        if should_run_auto_now(&self.config, &last_auto) {
                            info!("окно автозапуска 07:00 — старт обновления");
                            spawn_scheduled_run(
                                Arc::clone(&self.pipeline),
                                Arc::clone(&self.status),
                            )
                            .await;
                        }
                    }
                    changed = shutdown.changed() => {
                        if changed.is_ok() && *shutdown.borrow() {
                            break;
                        }
                    }
                }
            }
        });
    }
}
