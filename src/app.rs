use gpui_kit::{App, application, init};
use gpui_kit::component::{Theme, ThemeMode};
use crate::{external_open::WindowRequest, windows::MainWindow};

pub fn run(picker: Option<crate::picker::Request>) {
    launch(picker.is_some(), move |cx| MainWindow::open(picker, cx));
}

pub(crate) fn run_external(requests: Vec<WindowRequest>) {
    launch(false, move |cx| {
        for request in requests {
            MainWindow::open_external(request, cx);
        }
    });
}

fn launch(picker_mode: bool, open: impl FnOnce(&mut App) + 'static) {
    application()
        // The default GPUI Kit bundle contains only its standard component
        // icons. This file manager uses additional Lucide icons for its places,
        // so register the full catalog to make every IconName resolvable.
        .with_assets(gpui_kit_assets::AllAssets)
        .run(move |cx| {
            init(cx);
            crate::keyboard_shortcuts::init(cx);
            if !picker_mode { crate::updates::start(cx); }
            crate::context_menu::cut_indicator::start(cx);
            Theme::change(ThemeMode::Dark, None, cx);
            if picker_mode {
                cx.on_window_closed(|cx, _| { if cx.windows().is_empty() { cx.quit(); } }).detach();
            }
            open(cx);
        });
}
