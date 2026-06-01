use std::sync::{Arc, Mutex};

use hyper::server::conn::http1;
use hyper_util::rt::TokioIo;
use tokio::net::TcpListener;

use pswitch_core::{AppConfig, BindingsConfig, PortAllocator, ProvidersConfig, daemon};
use pswitch_proxy::{ProxyState, SharedState, router, watcher};

/// Daemon entrypoint for the pswitch reverse proxy.
///
/// For each configured binding that has a port assigned, a TCP listener is
/// started on `127.0.0.1:{port}`. Incoming requests are forwarded to the
/// provider configured for that binding, with auth headers replaced.
#[tokio::main]
async fn main() {
    // -- tracing -------------------------------------------------------------
    let filter = tracing_subscriber::EnvFilter::try_from_env("PSWITCH_PROXY_LOG")
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("pswitch_proxy=info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .init();

    // -- load config ---------------------------------------------------------
    let config = AppConfig::load().unwrap_or_else(|e| {
        tracing::error!(error = %e, "failed to load config");
        std::process::exit(1);
    });

    let providers = ProvidersConfig::load().unwrap_or_else(|e| {
        tracing::error!(error = %e, "failed to load providers");
        std::process::exit(1);
    });

    let mut bindings = BindingsConfig::load().unwrap_or_else(|e| {
        tracing::error!(error = %e, "failed to load bindings");
        std::process::exit(1);
    });

    // -- assign ports --------------------------------------------------------
    let mut allocator = PortAllocator::new(&config);
    if let Err(e) = allocator.assign_missing(&mut bindings) {
        tracing::error!(error = %e, "failed to assign ports");
        std::process::exit(1);
    }

    // Save bindings back so the CLI can see the assigned ports.
    if let Err(e) = bindings.save() {
        tracing::warn!(error = %e, "failed to save bindings after port assignment");
    }

    // -- write PID file ------------------------------------------------------
    if let Err(e) = daemon::write_pid() {
        tracing::error!(error = %e, "failed to write PID file");
        std::process::exit(1);
    }

    tracing::info!(pid = std::process::id(), "pswitch proxy daemon started");

    // -- build shared state --------------------------------------------------
    let state: SharedState = Arc::new(Mutex::new(ProxyState {
        providers,
        bindings,
        config,
    }));

    // -- start file watcher --------------------------------------------------
    match watcher::start_watcher(Arc::clone(&state)) {
        Ok(_watcher) => {
            // _watcher must stay alive for the duration of the process; dropping
            // it would stop watching. We intentionally leak it so it never gets
            // dropped (graceful shutdown terminates the process anyway).
            std::mem::forget(_watcher);
        }
        Err(e) => {
            tracing::warn!(error = %e, "failed to start config file watcher; hot-reload disabled");
        }
    }

    // -- spawn listeners -----------------------------------------------------
    let mut handles = Vec::new();

    {
        let guard = state.lock().unwrap_or_else(|e| e.into_inner());
        for (dir, binding) in guard.bindings.all() {
            let port = match binding.port {
                Some(p) => p,
                None => continue,
            };

            let dir = dir.clone();
            let provider = binding.provider.clone();
            let state = Arc::clone(&state);

            let handle = tokio::spawn(async move {
                start_proxy_listener(dir, provider, port, state).await;
            });

            handles.push(handle);
        }
    }

    if handles.is_empty() {
        tracing::warn!("no bindings with ports assigned; nothing to listen on");
    }

    // -- graceful shutdown ---------------------------------------------------
    // Wait for SIGTERM or Ctrl+C. On Unix, also listen for SIGTERM.
    #[cfg(unix)]
    let mut sigterm = {
        use tokio::signal::unix::{SignalKind, signal};
        signal(SignalKind::terminate()).unwrap()
    };

    #[cfg(unix)]
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = sigterm.recv() => {}
    }
    #[cfg(not(unix))]
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("shutting down gracefully");

    // Signal all listeners to stop accepting new connections.
    for handle in &handles {
        handle.abort();
    }

    // Wait up to 5 seconds for in-flight requests to complete.
    let deadline = tokio::time::sleep(std::time::Duration::from_secs(5));
    tokio::pin!(deadline);

    for handle in handles {
        tokio::select! {
            _ = &mut deadline => {
                tracing::warn!("graceful shutdown timed out after 5s, forcing exit");
                break;
            }
            _ = handle => {
                // Listener stopped cleanly
            }
        }
    }

    // Clean up PID file.
    if let Err(e) = daemon::remove_pid() {
        tracing::warn!(error = %e, "failed to remove PID file on shutdown");
    }

    tracing::info!("shutdown complete");
}

/// Bind a TCP listener on `127.0.0.1:{port}` and serve proxy requests.
async fn start_proxy_listener(
    dir: String,
    provider: String,
    port: u16,
    state: SharedState,
) {
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let listener = match TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(e) => {
            tracing::error!(port, dir = %dir, error = %e, "failed to bind TCP listener");
            return;
        }
    };

    tracing::info!(
        port,
        dir = %dir,
        provider = %provider,
        "listening",
    );

    loop {
        let (stream, _remote) = match listener.accept().await {
            Ok(s) => s,
            Err(e) => {
                tracing::error!(port, error = %e, "failed to accept connection");
                continue;
            }
        };

        let io = TokioIo::new(stream);
        let state = Arc::clone(&state);

        tokio::spawn(async move {
            let service = hyper::service::service_fn(move |req| {
                let state = Arc::clone(&state);
                async move {
                    router::handle_request(req, &state, port).await
                }
            });

            if let Err(e) = http1::Builder::new().serve_connection(io, service).await {
                tracing::error!(port, error = %e, "HTTP connection error");
            }
        });
    }
}
