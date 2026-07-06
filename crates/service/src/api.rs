use std::sync::Arc;

use axum::routing::{get, post};
use axum::{Json, Router};
use obnovlyator_common::{RunTriggerResponse, StatusSnapshot};
use obnovlyator_core::UpdatePipeline;
use tokio::sync::RwLock;

use crate::spawn_manual_run;

#[derive(Clone)]
pub struct AppState {
    pub pipeline: Arc<UpdatePipeline>,
    pub status: Arc<RwLock<StatusSnapshot>>,
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/status", get(get_status))
        .route("/run", post(post_run))
        .with_state(state)
}

async fn get_status(
    axum::extract::State(state): axum::extract::State<AppState>,
) -> Json<StatusSnapshot> {
    Json(state.status.read().await.clone())
}

async fn post_run(
    axum::extract::State(state): axum::extract::State<AppState>,
) -> Json<RunTriggerResponse> {
    if state.pipeline.is_running() {
        return Json(RunTriggerResponse {
            accepted: false,
            message: "обновление уже выполняется".into(),
        });
    }

    spawn_manual_run(Arc::clone(&state.pipeline), Arc::clone(&state.status)).await;

    Json(RunTriggerResponse {
        accepted: true,
        message: "ручной запуск принят".into(),
    })
}
