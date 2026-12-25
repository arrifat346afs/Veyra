//! Automatic checks and a shared update offer for file-manager windows.
mod controls;
mod popup;
mod progress;
mod settings;
mod state;
pub(crate) use popup::view;
pub(crate) use settings::{matches, view as settings_view};
pub(crate) use state::start;
