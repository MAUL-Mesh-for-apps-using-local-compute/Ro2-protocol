//! Running under the Windows service control manager.

use std::path::PathBuf;
use std::sync::Arc;
use std::thread::JoinHandle;

use tokio::sync::Notify;
use windows_services::{Command, Service};

/// Hands this process to the service manager and returns once it stops.
///
/// A service has no console, so a failure is written to `service-error.log`
/// beside the config file and the process exits with status 1.
pub fn run(config: Option<PathBuf>) -> anyhow::Result<()> {
    let stop = Arc::new(Notify::new());
    let mut worker: Option<JoinHandle<()>> = None;
    Service::new()
        .can_stop()
        .run(move |_service, command| match command {
            Command::Start => {
                let (config, stop) = (config.clone(), stop.clone());
                worker = Some(std::thread::spawn(move || work(config, stop)));
            }
            Command::Stop => {
                stop.notify_one();
                if let Some(worker) = worker.take() {
                    let _ = worker.join();
                }
            }
            _ => {}
        })
        .map_err(anyhow::Error::msg)
}

fn work(config: Option<PathBuf>, stop: Arc<Notify>) {
    let log = config
        .as_ref()
        .map(|path| path.with_file_name("service-error.log"));
    let result = crate::load_config(config)
        .and_then(|config| crate::serve(config, async move { stop.notified().await }));
    if let Err(error) = result {
        if let Some(log) = log {
            let _ = std::fs::write(log, format!("{error:#}\n"));
        }
        std::process::exit(1);
    }
}
