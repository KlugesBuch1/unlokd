#![cfg_attr(windows, windows_subsystem = "windows")]
use clap::Parser;
use eframe::egui;

use unlokd::ui::Boot;

#[derive(Parser)]
#[command(name = "unlokd")]
struct Args {
    #[arg(long)]
    dev_mock: bool,
    #[arg(long)]
    fast_boot: bool,
}

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let args = Args::parse();
    let config = unlokd::config::AppConfig::load()?;
    let path = unlokd::config::config_path()?;
    tracing::info!(path = %path.display(), ?config, "config loaded");

    let boot = if args.dev_mock || args.fast_boot {
        Boot::Mock
    } else {
        match unlokd::auth::load_refresh_token() {
            Ok(Some(refresh)) => Boot::Restore(refresh),
            Ok(None) => Boot::Interactive,
            Err(err) => {
                tracing::warn!(error = %err, "saved session could not be read");
                Boot::Interactive
            }
        }
    };

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_name("unlokd")
        .build()?;
    let handle = runtime.handle().clone();
    let _guard = runtime.enter();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("unlokd")
            .with_icon(app_icon())
            .with_decorations(false)
            .with_inner_size([1120.0, 740.0])
            .with_min_inner_size([860.0, 540.0])
            .with_drag_and_drop(true),
        ..Default::default()
    };

    eframe::run_native(
        "unlokd",
        options,
        Box::new(move |cc| {
            Ok(Box::new(unlokd::ui::UnlokdApp::new(
                cc, handle, config, boot,
            )))
        }),
    )?;

    Ok(())
}

fn app_icon() -> egui::IconData {
    const PNG: &[u8] = include_bytes!("../docs/assets/logo.png");
    const SIZE: u32 = 256;

    let image = image::load_from_memory(PNG).expect("logo.png");
    let icon = image
        .resize_exact(SIZE, SIZE, image::imageops::FilterType::Lanczos3)
        .into_rgba8();

    egui::IconData {
        rgba: icon.into_raw(),
        width: SIZE,
        height: SIZE,
    }
}
