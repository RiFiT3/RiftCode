mod anim;
mod icons;
mod markdown;
mod state;
mod theme;
mod update;
mod view;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use iced::{Size, Subscription};
use riftcode_agent::AgentEvent;
use riftcode_core::{AppConfig, Store, api_key_status};
use state::{AppState, Message};
use tokio::sync::mpsc;

static GLOBAL_EVENT_RX: std::sync::OnceLock<Mutex<Option<mpsc::UnboundedReceiver<AgentEvent>>>> =
    std::sync::OnceLock::new();

fn main() -> iced::Result {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
        )
        .init();

    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!(
            "riftcode {} (pure Rust, zero Electron, zero WebView)",
            env!("CARGO_PKG_VERSION")
        );
        return Ok(());
    }
    if args.iter().any(|a| a == "--check") {
        let cfg = AppConfig::load();
        let db = Store::open(&AppConfig::db_path());
        println!("RiftCode v{}", env!("CARGO_PKG_VERSION"));
        println!("Config path : {}", AppConfig::config_path().display());
        println!(
            "SQLite path : {} ({})",
            AppConfig::db_path().display(),
            if db.is_ok() { "ok" } else { "err" }
        );
        println!("Providers   : {}", cfg.providers.len());
        for p in &cfg.providers {
            let status = if p.protocol == riftcode_core::ProviderProtocol::CliHarness {
                if p.cli_command
                    .as_deref()
                    .is_some_and(riftcode_agent::is_command_available)
                {
                    "CLI found".to_string()
                } else {
                    "CLI not on PATH".to_string()
                }
            } else {
                api_key_status(p).label()
            };
            println!(
                "  - {:<18} {:<10} {}",
                p.name,
                if p.enabled { "enabled" } else { "disabled" },
                status
            );
        }
        return Ok(());
    }

    iced::application(boot, update::update, view::view)
        .title(title)
        .theme(theme)
        .subscription(subscription)
        .window_size(Size::new(1280.0, 800.0))
        .run()
}

fn boot() -> (AppState, iced::Task<Message>) {
    let (mut state, task) = AppState::new();
    if let Some(rx) = state.event_rx.take() {
        let _ = GLOBAL_EVENT_RX.set(Mutex::new(Some(rx)));
    }
    (state, task)
}

fn title(state: &AppState) -> String {
    match state.active_thread() {
        Some(t) => format!("{} — RiftCode", t.title),
        None => "RiftCode".to_string(),
    }
}

fn theme(state: &AppState) -> iced::Theme {
    theme::iced_theme(state.theme_mode())
}

fn subscription(state: &AppState) -> Subscription<Message> {
    let events_sub = Subscription::run(|| {
        iced::stream::channel(128, async move |mut output| {
            let Some(slot) = GLOBAL_EVENT_RX.get() else {
                return;
            };
            let rx_opt = slot.lock().ok().and_then(|mut g| g.take());
            let Some(mut rx) = rx_opt else {
                std::future::pending::<()>().await;
                return;
            };
            while let Some(ev) = rx.recv().await {
                let msg = Message::AgentStreamEvent(Arc::new(Mutex::new(Some(ev))));
                if output.try_send(msg).is_err() {
                    tokio::task::yield_now().await;
                }
            }
        })
    });

    // Zero idle CPU on 4GB laptops: only tick at 60fps when animating or streaming!
    if state.is_animating() {
        let anim_sub = iced::time::every(Duration::from_millis(16)).map(Message::AnimTick);
        Subscription::batch([events_sub, anim_sub])
    } else {
        events_sub
    }
}
