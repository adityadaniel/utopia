use std::time::Duration;

use gpui::{
    point, prelude::*, px, size, AnyWindowHandle, App, Application, AsyncApp, Bounds, Pixels,
    Render, TitlebarOptions, Window, WindowAppearance, WindowBounds, WindowKind, WindowOptions,
};
use utopia_ui::chrome::titlebar;
use utopia_ui::icons::Icons as IconFiles;

use crate::controls::Controls;
use crate::deck::Deck;
use crate::look::{change, install, Backdrop, Icons, Look, Page, Split, Wallpaper, PRESETS, TODAY};
use crate::native;
use crate::preview::{Popover, Preview, WallpaperView};

const STAGE: (f32, f32, f32, f32) = (20., 45., 1420., 880.);

fn at(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
    Bounds::new(point(px(x), px(y)), size(px(w), px(h)))
}

fn open<V: Render>(
    cx: &mut App,
    bounds: Bounds<Pixels>,
    bar: Option<TitlebarOptions>,
    kind: WindowKind,
    focus: bool,
    build: impl FnOnce(&mut Window, &mut gpui::Context<V>) -> V + 'static,
) -> AnyWindowHandle {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: bar,
        focus,
        kind,
        ..Default::default()
    };
    cx.open_window(options, |window, cx| cx.new(|cx| build(window, cx)))
        .expect("the jig window opens")
        .into()
}

#[derive(Default)]
struct Extras {
    wallpaper: Option<AnyWindowHandle>,
    popover: Option<AnyWindowHandle>,
}

fn sync_extras(extras: &mut Extras, preview: AnyWindowHandle, cx: &mut App) {
    let look = *cx.global::<Look>();
    match (look.wallpaper != Wallpaper::Off, extras.wallpaper) {
        (true, None) => {
            let (x, y, w, h) = STAGE;
            extras.wallpaper = Some(open(
                cx,
                at(x, y, w, h),
                None,
                WindowKind::Normal,
                false,
                |_, _| WallpaperView,
            ));
            let _ = preview.update(cx, |_, window, _| window.activate_window());
        }
        (false, Some(handle)) => {
            let _ = handle.update(cx, |_, window, _| window.remove_window());
            extras.wallpaper = None;
        }
        _ => {}
    }
    match (look.popover, extras.popover) {
        (true, None) => {
            let origin = preview
                .update(cx, |_, window, _| window.bounds().origin)
                .unwrap_or_default();
            let (x, y) = (f32::from(origin.x) + 640., f32::from(origin.y) + 380.);
            extras.popover = Some(open(
                cx,
                at(x, y, 260., 180.),
                None,
                WindowKind::PopUp,
                false,
                Popover::new,
            ));
        }
        (false, Some(handle)) => {
            let _ = handle.update(cx, |_, window, _| window.remove_window());
            extras.popover = None;
        }
        _ => {}
    }
}

fn grab(dir: &str, name: &str) {
    let (x, y, w, h) = STAGE;
    let area = format!("{},{},{},{}", x + 24., y + 24., w - 48., h - 48.);
    let done = std::process::Command::new("/usr/sbin/screencapture")
        .args(["-x", "-R", &area])
        .arg(format!("{dir}/{name}.png"))
        .status();
    println!("{name}: {done:?}");
}

async fn shoot(dir: String, preview: AnyWindowHandle, cx: &mut AsyncApp) {
    let own = std::env::var("JIG_OWN").is_ok();
    let timers = cx.background_executor().clone();
    let wait = |ms| timers.timer(Duration::from_millis(ms));
    wait(1200).await;
    let mut shots: Vec<(String, Look)> = Vec::new();
    for dark in [false, true] {
        let mode = if dark { "dark" } else { "light" };
        for (name, preset) in PRESETS {
            let look = Look {
                dark,
                wallpaper: Wallpaper::Blue,
                follows_focus: false,
                ..preset
            };
            shots.push((format!("{}-{mode}", name.to_lowercase()), look));
        }
    }
    let craft = shots[1].1;
    for (name, backdrop) in [
        ("gpui-blur", Backdrop::GpuiBlur),
        ("under-window", Backdrop::UnderWindow),
    ] {
        shots.push((
            format!("material-{name}"),
            Look {
                backdrop,
                popover: false,
                ..craft
            },
        ));
    }
    for dark in [false, true] {
        let mode = if dark { "dark" } else { "light" };
        shots.push((
            format!("craft-stripes-{mode}"),
            Look {
                dark,
                wallpaper: Wallpaper::Stripes,
                popover: false,
                ..craft
            },
        ));
    }
    for (name, change) in [
        ("craft-single-light", Look { panes: 1, ..craft }),
        (
            "craft-single-dark",
            Look {
                panes: 1,
                dark: true,
                ..craft
            },
        ),
        ("craft-three-panes", Look { panes: 3, ..craft }),
        (
            "craft-one-card",
            Look {
                split: Split::Joined,
                ..craft
            },
        ),
        (
            "craft-icons-off",
            Look {
                icons: Icons::Off,
                title_icon: false,
                ..craft
            },
        ),
        (
            "craft-icons-gray",
            Look {
                icons: Icons::Gray,
                title_icon: false,
                ..craft
            },
        ),
        (
            "things-single-light",
            Look {
                panes: 1,
                page: Page::Daily,
                ..shots[2].1
            },
        ),
        (
            "craft-popover",
            Look {
                popover: true,
                ..craft
            },
        ),
    ] {
        shots.push((name.into(), change));
    }
    for at in [0, 140, 420, 900, 1100] {
        shots.push((format!("stack-light-at-{at}"), craft));
        shots.push((
            format!("stack-dark-at-{at}"),
            Look {
                dark: true,
                ..craft
            },
        ));
    }
    let deep = Look { panes: 6, ..craft };
    shots.push(("stack-six".into(), deep));
    shots.push(("stack-six-steps".into(), Look { step: 6, ..deep }));
    let only = std::env::var("JIG_ONLY").unwrap_or_default();
    shots.retain(|(name, _)| only.is_empty() || only.split(',').any(|o| o == name));
    for (name, look) in shots {
        let part = name
            .rsplit_once("-at-")
            .and_then(|(_, n)| n.parse::<f32>().ok());
        let _ = cx.update(|cx| {
            cx.set_global(Deck::jump(part.unwrap_or(f32::MAX), look.panes as usize));
            change(cx, |l| *l = look);
        });
        if !own {
            native::keep_in_front();
        }
        wait(700).await;
        if own {
            let view = preview.update(cx, |_, window, _| native::view_of(window));
            let saved = view
                .ok()
                .flatten()
                .and_then(|v| native::save_window(v, &format!("{dir}/{name}.png")));
            println!("{name}: {saved:?}");
        } else {
            grab(&dir, &name);
        }
    }
    if own {
        let _ = cx.update(|cx| cx.quit());
        return;
    }
    let (x, y, _, _) = STAGE;
    let _ = cx.update(|cx| {
        change(cx, |l| {
            *l = Look {
                popover: false,
                ..craft
            }
        });
        open(
            cx,
            at(x + 60., y + 30., 320., 820.),
            Some(titlebar("Jig controls")),
            WindowKind::Normal,
            false,
            |_, _| Controls,
        )
    });
    native::keep_in_front();
    wait(700).await;
    grab(&dir, "controls");
    let _ = cx.update(|cx| cx.quit());
}

pub fn run() {
    let shots = std::env::var("JIG_SHOT").ok();
    Application::new().with_assets(IconFiles).run(move |cx| {
        let dark = matches!(
            cx.window_appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        );
        cx.set_global(Deck::default());
        let start = PRESETS[1].1;
        install(
            Look {
                dark,
                wallpaper: if shots.is_some() {
                    Wallpaper::Blue
                } else {
                    Wallpaper::Off
                },
                ..TODAY.with_preset(start)
            },
            cx,
        );
        let (x, y, _, _) = STAGE;
        if shots.is_none() {
            open(
                cx,
                at(1150., 50., 320., 860.),
                Some(titlebar("Jig controls")),
                WindowKind::Normal,
                false,
                |_, _| Controls,
            );
        }
        let preview = open(
            cx,
            if shots.is_some() {
                at(x + 60., y + 50., 1300., 780.)
            } else {
                at(20., 50., 1120., 860.)
            },
            Some(titlebar("Chrome jig")),
            WindowKind::Normal,
            shots.is_none(),
            Preview::new,
        );
        let mut extras = Extras::default();
        sync_extras(&mut extras, preview, cx);
        cx.observe_global::<Look>(move |cx| sync_extras(&mut extras, preview, cx))
            .detach();
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        if let Some(dir) = shots {
            cx.spawn(async move |cx| shoot(dir, preview, cx).await)
                .detach();
        } else {
            cx.activate(true);
        }
    });
}
