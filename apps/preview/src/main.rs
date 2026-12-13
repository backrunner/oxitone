mod app;
mod automation;
mod browser;
mod capture;
mod document;
mod engine;
mod export;
mod generator;
mod mixer;
mod pattern;
mod piano;
mod playlist;
mod plugin;
mod transport;
mod ui;
mod visualizer;
mod vst3;
mod workspace;

use gpui::{prelude::*, *};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let mut args = std::env::args().skip(1);
    let mut socket = None;
    let mut headless = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--socket" => socket = args.next().map(std::path::PathBuf::from),
            "--headless" => headless = true,
            "--help" => {
                println!("oxitone-preview --socket <private unix socket> [--headless]");
                return Ok(());
            }
            _ => return Err(format!("unknown argument: {arg}").into()),
        }
    }
    let backend = engine::backend::Backend::start(
        socket.ok_or("--socket is required; launch with oxitone preview <entry.ts>")?,
        headless
            || std::env::var_os("OXITONE_PREVIEW_CAPTURE").is_some()
            || std::env::var("OXITONE_PREVIEW_SIMULATED").is_ok_and(|value| value == "1"),
    )?;
    if headless {
        while !backend.stopped() {
            match backend
                .events
                .recv_timeout(std::time::Duration::from_millis(100))
            {
                Ok(engine::model::UiEvent::Shutdown) => break,
                Ok(_) | Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(_) => break,
            }
        }
        return Ok(());
    }
    gpui_platform::application()
        .with_assets(app::about::BrandAssets)
        .run(move |cx: &mut App| {
            assert!(
                !cx.text_system().all_font_names().is_empty(),
                "Preview requires GPUI's native font-kit backend"
            );
            gpui_component::init(cx);
            // Root's focus-cycling Tab would pre-empt menu and transport key handling;
            // editors keep their own Tab binding in the deeper Input context.
            cx.bind_keys([
                KeyBinding::new("tab", NoAction, Some("Root")),
                KeyBinding::new("shift-tab", NoAction, Some("Root")),
            ]);
            document::code::theme::register_language();
            let bounds = Bounds::centered(None, capture::runner::window_size(), cx);
            let open = cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some("Oxitone · Project Preview".into()),
                        appears_transparent: true,
                        // GPUI expects the traffic-light top-left origin; derive it from the
                        // active macOS close-button frame so controls stay centered in the bar.
                        traffic_light_position: Some(
                            workspace::windows::chrome::traffic_light_position(),
                        ),
                    }),
                    window_min_size: Some(size(px(1060.), px(720.))),
                    ..Default::default()
                },
                |window, cx| {
                    let view = cx.new(|cx| app::preview::Preview::new(backend, window, cx));
                    // gpui-component inputs track focus through a Root window layer.
                    cx.new(|cx| gpui_component::Root::new(view, window, cx))
                },
            );
            cx.spawn(async move |_| {
                open.await.expect("open preview window");
            })
            .detach();
            app::native_menu::install(cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            cx.activate(true);
        });
    Ok(())
}
