mod app;
mod automation;
mod browser;
mod capture;
mod desktop;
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
    let mut project = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--socket" => socket = args.next().map(std::path::PathBuf::from),
            "--headless" => headless = true,
            "--open" | "--create" | "--demo" => {
                let path = args.next().ok_or("Expected a project path")?;
                let action = match arg.as_str() {
                    "--create"
                        if !std::path::Path::new(&path)
                            .extension()
                            .is_some_and(|e| e.eq_ignore_ascii_case("oxi")) =>
                    {
                        desktop::Action::Folder
                    }
                    "--create" => desktop::Action::New,
                    "--demo" => desktop::Action::Demo,
                    _ => desktop::Action::Open,
                };
                project = Some((action, std::path::absolute(path)?));
            }
            path if path.starts_with("-psn_") => {}
            path if !path.starts_with('-') => {
                project = Some((desktop::Action::Open, std::path::absolute(path)?));
            }
            "--help" => {
                println!("Oxitone [--open | --create | --demo] <project>\noxitone-preview --socket <private unix socket> [--headless]");
                return Ok(());
            }
            _ => return Err(format!("unknown argument: {arg}").into()),
        }
    }
    if headless && socket.is_none() || socket.is_some() && project.is_some() {
        return Err("Use --socket <path> [--headless] or launch Oxitone.app with a project".into());
    }
    let mut desktop = None;
    let mut finder = None;
    let socket = if let Some(path) = socket {
        path
    } else {
        let (service, sender) = desktop::Desktop::new()?;
        finder = Some(sender);
        let path = service.socket();
        desktop = Some(service);
        path
    };
    let backend = engine::backend::Backend::start(
        socket,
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
    let application = gpui_platform::application().with_assets(app::about::BrandAssets);
    if let Some(sender) = finder {
        application.on_open_urls(move |urls| {
            for path in urls.iter().filter_map(|url| desktop::finder_document(url)) {
                let _ = sender.send(path);
            }
        });
    }
    application.run(move |cx: &mut App| {
        let standalone = desktop.is_some();
        if let Some(service) = desktop.as_mut() {
            service.start();
            if let Some((action, path)) = project {
                service.select(action, path);
            }
        }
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
                    title: Some(
                        if standalone {
                            "Oxitone"
                        } else {
                            "Oxitone · Project Preview"
                        }
                        .into(),
                    ),
                    appears_transparent: true,
                    // GPUI expects the traffic-light top-left origin; derive it from the
                    // active macOS close-button frame so controls stay centered in the bar.
                    traffic_light_position: Some(
                        workspace::windows::chrome::traffic_light_position(),
                    ),
                }),
                window_min_size: Some(size(px(1060.), px(720.))),
                ..capture::window_defaults()
            },
            |window, cx| {
                let view = cx.new(|cx| app::preview::Preview::new(backend, desktop, window, cx));
                // gpui-component inputs track focus through a Root window layer.
                cx.new(|cx| gpui_component::Root::new(view, window, cx))
            },
        );
        cx.spawn(async move |_| {
            open.await.expect("open preview window");
        })
        .detach();
        app::native_menu::install(standalone, cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        if !capture::background() {
            cx.activate(true);
        }
    });
    Ok(())
}
