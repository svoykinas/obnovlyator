mod mail;
mod pipeline;
mod platform;
mod sessions;
mod smoke;

pub use pipeline::{should_run_auto_now, UpdateOutcome, UpdatePipeline, UpdateResult};
