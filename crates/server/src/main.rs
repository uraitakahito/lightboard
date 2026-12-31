//! server を起こす binary。
//! - 設定は環境変数（[`lightboard::config`]）。形が違えば、訳を出して起きない。
//! - 記録は stdout だけ（data も volume も持たない）。
//! - 止める合図（SIGTERM・SIGINT）で新しい問い合わせを断り、走っている物を終えてから閉じる。
use std::process::ExitCode;

use lightboard::config::{self, Settings};
use tokio::signal::unix::{SignalKind, signal};

#[tokio::main]
async fn main() -> ExitCode {
    if std::env::args().len() > 1 {
        eprintln!(
            "使い方: lightboard-server（引数は無い。設定は環境変数で渡す）\n要る: {}\n任意: {}",
            config::NEEDED.join("・"),
            config::OPTIONAL.join("・"),
        );
        return ExitCode::from(2);
    }
    tracing_subscriber::fmt().with_ansi(false).init();
    match serve().await {
        Ok(()) => {
            tracing::info!("lightboard stopped");
            ExitCode::SUCCESS
        }
        Err(e) => {
            tracing::error!("lightboard: {e}");
            ExitCode::FAILURE
        }
    }
}

/// 起きて、止める合図まで受け続ける。
async fn serve() -> Result<(), Box<dyn std::error::Error>> {
    let settings = Settings::from_env()?;
    // container の中では PID 1 になる。PID 1 は、受け口を作らないと止める合図を無視する。待ち受ける前に作るので、
    // 起きた行を見てすぐ送られた合図も、受けてから閉じる。
    let mut term = signal(SignalKind::terminate())?;
    let mut int = signal(SignalKind::interrupt())?;
    let listener = tokio::net::TcpListener::bind(&settings.listen).await?;
    // 待ち受けた所を出す（port を 0 にして空いた port を取らせた時も、取れた port が読める）。
    tracing::info!(
        "lightboard {} listen={} castlist={} message-records={} artifact-shelf={} actions-stopwatch={}",
        lightboard::VERSION,
        listener.local_addr()?,
        settings.castlist,
        settings.message_records,
        settings.artifact_shelf,
        settings.actions_stopwatch.as_deref().unwrap_or("-"),
    );
    let mut config = lightboard::Config::new(&settings);
    config.github_mark = lightboard::mark::start(settings.github_mark_file.as_deref()).await;
    config.model = lightboard::model::start(settings.model_file.as_deref()).await;
    let closing = config.closing.clone();
    axum::serve(listener, lightboard::app_with(&settings, &config))
        .with_graceful_shutdown(async move {
            let name = tokio::select! {
                _ = term.recv() => "SIGTERM",
                _ = int.recv() => "SIGINT",
            };
            tracing::info!("signal {name}");
            closing.cancel();
        })
        .await?;
    Ok(())
}
