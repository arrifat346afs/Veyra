//! Sidebar layout module.
pub mod sidebar;
mod drops;
mod filesystem;
mod ordering;
pub use sidebar::sidebar;

pub(crate) fn selected_row<E: gpui_kit::Styled>(row: E, primary: gpui_kit::Hsla) -> E {
    row.bg(primary.opacity(0.22)).text_color(primary)
}
