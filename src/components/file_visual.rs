//! Compose a file's generated thumbnail with its themed icon fallback.
use std::{path::{Path, PathBuf}, sync::Arc};
use gpui_kit::*;

/// Use a generated preview when available and the themed file icon otherwise.
pub fn view(path: &Path, icon: PathBuf, enabled: bool, size: f32, generation: u64) -> AnyElement {
    let thumbnail = enabled.then(|| path.to_path_buf());
    let fallback: Resource = icon.into();
    let image = ImageSource::Custom(Arc::new(move |window, cx| {
        if let Some(path) = &thumbnail {
            if let Some(image) = crate::thumbnails::load_image(path, generation, window, cx) {
                return Some(image);
            }
        }
        crate::components::file_icon::load_image(&fallback, window, cx)
    }));
    img(image).size(px(size)).object_fit(ObjectFit::Contain).into_any_element()
}

