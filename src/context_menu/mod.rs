//! Background directory menu. Layout, commands and filesystem work live separately.
pub mod actions;
mod clipboard;
pub(crate) mod cut_indicator;
pub mod dialog;
pub mod files;
mod view;
pub use view::{attach, attach_entry};

pub mod application_chooser;
mod folder_icon_picker;
mod scripts;
mod appimage;
