use std::time::Duration;

use eframe::egui;
use obnovlyator_common::{RunStatus, RunTriggerResponse, StatusSnapshot, DEFAULT_API_PORT};
use reqwest::blocking::Client;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([420.0, 260.0])
            .with_title("Obnovlyator"),
        ..Default::default()
    };

    eframe::run_native(
        "Obnovlyator",
        options,
        Box::new(|_cc| Ok(Box::new(ObnovlyatorApp::default()))),
    )
}

struct ObnovlyatorApp {
    api_base: String,
    client: Client,
    snapshot: StatusSnapshot,
    last_error: Option<String>,
    last_fetch: Option<std::time::Instant>,
    trigger_message: Option<String>,
}

impl Default for ObnovlyatorApp {
    fn default() -> Self {
        Self {
            api_base: format!("http://127.0.0.1:{DEFAULT_API_PORT}"),
            client: Client::builder()
                .no_proxy()
                .timeout(Duration::from_secs(5))
                .build()
                .unwrap_or_default(),
            snapshot: StatusSnapshot::default(),
            last_error: None,
            last_fetch: None,
            trigger_message: None,
        }
    }
}

impl ObnovlyatorApp {
    fn refresh(&mut self) {
        let url = format!("{}/status", self.api_base);
        match self.client.get(&url).send().and_then(|r| r.error_for_status()) {
            Ok(response) => match response.json::<StatusSnapshot>() {
                Ok(snapshot) => {
                    self.snapshot = snapshot;
                    self.last_error = None;
                }
                Err(err) => self.last_error = Some(format!("JSON: {err}")),
            },
            Err(err) => self.last_error = Some(format!("Сервис недоступен: {err}")),
        }
        self.last_fetch = Some(std::time::Instant::now());
    }

    fn trigger_run(&mut self) {
        let url = format!("{}/run", self.api_base);
        match self
            .client
            .post(&url)
            .send()
            .and_then(|r| r.error_for_status())
        {
            Ok(response) => match response.json::<RunTriggerResponse>() {
                Ok(body) => {
                    self.trigger_message = Some(body.message.clone());
                    if body.accepted {
                        self.snapshot.status = RunStatus::Running;
                    }
                }
                Err(err) => self.last_error = Some(format!("JSON: {err}")),
            },
            Err(err) => self.last_error = Some(format!("Запуск не удался: {err}")),
        }
    }
}

impl eframe::App for ObnovlyatorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let should_poll = self
            .last_fetch
            .map(|t| t.elapsed() > Duration::from_secs(2))
            .unwrap_or(true);

        if should_poll {
            self.refresh();
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Obnovlyator — ubd_dev");
            ui.separator();

            ui.label(format!("Статус: {}", self.snapshot.status.label()));
            ui.label(format!("Сообщение: {}", self.snapshot.last_message));

            if let Some(at) = self.snapshot.last_finished_at {
                ui.label(format!("Завершено (UTC): {at}"));
            }

            if let Some(date) = &self.snapshot.last_auto_run_date {
                ui.label(format!("Последний автозапуск: {date}"));
            }

            ui.separator();

            let running = self.snapshot.status == RunStatus::Running;
            ui.add_enabled_ui(!running, |ui| {
                if ui.button("Запустить обновление").clicked() {
                    self.trigger_run();
                }
            });

            if let Some(msg) = &self.trigger_message {
                ui.label(msg);
            }

            if let Some(err) = &self.last_error {
                ui.colored_label(egui::Color32::RED, err);
            }

            ui.separator();
            ui.label(format!("API: {}", self.api_base));
        });

        ctx.request_repaint_after(Duration::from_secs(2));
    }
}
