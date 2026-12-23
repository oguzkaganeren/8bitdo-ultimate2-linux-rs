mod app;
mod cli;
mod device;
mod model;
mod presets;
mod protocol;
mod views;

use app::UltimateApp;
use gpui_kit::*;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match cli::parse_args(&args) {
        Ok(Some(cmd)) => std::process::exit(cli::run(cmd)),
        Err(msg) => {
            eprintln!("Error: {msg}");
            std::process::exit(2);
        }
        Ok(None) => {}
    }

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(
                WindowOptions {
                    titlebar: Some(TitlebarOptions {
                        title: Some("8BitDo Ultimate 2 — Configurator".into()),
                        ..Default::default()
                    }),
                    window_bounds: Some(WindowBounds::Windowed(Bounds {
                        origin: point(px(100.0), px(60.0)),
                        size: size(px(1260.0), px(780.0)),
                    })),
                    ..Default::default()
                },
                cx,
                |_, cx| cx.new(UltimateApp::new),
            )
            .detach_and_log_err(cx);
        });
}
