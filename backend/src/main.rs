//! Main entry point of the `reacher_backend` binary. It has two `main`
//! functions, depending on whether the `bulk` feature is enabled or not.

use check_if_email_exists::{setup_sentry, LOG_TARGET};
use reacher_backend::config::load_config;
use reacher_backend::http::run_warp_server;
use reacher_backend::worker::run_worker;
use std::sync::Arc;
use tokio::sync::oneshot;
use tracing::{debug, info};

const CARGO_PKG_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Run a HTTP server using warp with bulk endpoints.
#[tokio::main]
async fn main() -> Result<(), anyhow::Error> {
	// Initialize logging.
	tracing_subscriber::fmt::init();

	info!(target: LOG_TARGET, version=?CARGO_PKG_VERSION, "Running Reacher");
	let mut config = load_config().await?;
	config.connect().await?;

	// SECURITY: Don't log full config as it likely contains secrets (DB_URL, etc)
	debug!(target: LOG_TARGET, "{:#?}", config.get_verif_method());

	// Setup sentry bug tracking.
	let _guard: sentry::ClientInitGuard;
	if let Some(sentry_config) = &config.sentry_dsn {
		_guard = setup_sentry(sentry_config);
	}

	let config = Arc::new(config);

	// The worker runs until this sender is dropped.
	let (stop_worker, worker_shutdown) = oneshot::channel();
	let worker = if config.worker.enable {
		Some(run_worker(Arc::clone(&config), worker_shutdown).await?)
	} else {
		None
	};

	run_warp_server(Arc::clone(&config), shutdown_signal()).await?;

	// Stop the worker after the HTTP server, because pending HTTP requests might
	// still wait for a result from the worker.
	drop(stop_worker);
	if let Some(worker) = worker {
		worker.await??;
	}

	if let Some(pg_pool) = config.get_pg_pool() {
		pg_pool.close().await;
	}

	info!(target: LOG_TARGET, "Shutdown complete");

	Ok(())
}

/// Completes when the process receives a SIGINT or a SIGTERM. A second signal
/// exits the process right away, without waiting for pending work.
async fn shutdown_signal() {
	wait_for_signal().await;
	info!(target: LOG_TARGET, "Shutting down, waiting for pending work...");

	tokio::spawn(async {
		wait_for_signal().await;
		std::process::exit(1);
	});
}

#[cfg(unix)]
async fn wait_for_signal() {
	use tokio::signal::unix::{signal, SignalKind};

	let mut sigterm = signal(SignalKind::terminate()).expect("cannot listen to SIGTERM");
	tokio::select! {
		_ = tokio::signal::ctrl_c() => {}
		_ = sigterm.recv() => {}
	}
}

#[cfg(not(unix))]
async fn wait_for_signal() {
	let _ = tokio::signal::ctrl_c().await;
}
