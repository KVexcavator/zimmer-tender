//! Работа API от запуска до остановки.

use std::{future::Future, io, time::Duration};

use tokio::{net::TcpListener, sync::oneshot, task::JoinHandle, time::timeout};

use crate::{AppState, http::router};

/// Docker ждёт остановки 10 секунд, оба срока вместе должны быть меньше.
const FINISH_REQUESTS: Duration = Duration::from_secs(7);
const FINISH_ERROR_LOG: Duration = Duration::from_secs(2);

/// Отвечает на запросы до сигнала `shutdown`, затем завершает начатые и дописывает сбои.
pub async fn serve(
    listener: TcpListener,
    state: AppState,
    error_writer: JoinHandle<()>,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> io::Result<()> {
    let (stopping, stopped) = oneshot::channel();
    let server = axum::serve(listener, router(state)).with_graceful_shutdown(async move {
        shutdown.await;
        tracing::info!("shutting down");
        stopping.send(()).ok();
    });
    let deadline = async {
        if stopped.await.is_err() {
            std::future::pending::<()>().await;
        }
        tokio::time::sleep(FINISH_REQUESTS).await;
    };
    tokio::select! {
        result = server.into_future() => result?,
        () = deadline => tracing::warn!("some requests did not finish before shutdown"),
    }
    match timeout(FINISH_ERROR_LOG, error_writer).await {
        Ok(Ok(())) => tracing::info!("shutdown completed"),
        Ok(Err(error)) => tracing::error!(%error, "error_log writer failed"),
        Err(_) => tracing::warn!("some failures were not saved to error_log"),
    }
    Ok(())
}

/// Ждёт `docker stop` или Ctrl+C.
pub fn shutdown_signal() -> io::Result<impl Future<Output = ()> + Send + 'static> {
    use tokio::signal::unix::{SignalKind, signal};
    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    Ok(async move {
        tokio::select! {
            _ = terminate.recv() => {}
            _ = interrupt.recv() => {}
        }
    })
}
