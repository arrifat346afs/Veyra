mod main_window;
pub(crate) mod tabs;
mod directory_watch;
pub(crate) mod terminal;
pub(crate) mod split_view;

pub use main_window::MainWindow;
pub(crate) use main_window::FileOperationProgress;
pub mod quick_preview;
