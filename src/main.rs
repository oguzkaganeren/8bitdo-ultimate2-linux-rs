mod app;
mod device;
mod model;
mod protocol;
mod views;

use app::UltimateApp;
use gpui_kit::*;

fn main() {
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
                |_, cx| cx.new(|cx| UltimateApp::new(cx)),
            )
            .detach_and_log_err(cx);
        });
}
