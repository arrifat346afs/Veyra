//! Asynchronous, cached previews using image-rs and installed desktop thumbnailers.
mod cache;
mod appimage;
mod builtin;
mod office;
mod providers;
mod workers;
use gpui_kit::*;
use std::{collections::HashSet, path::PathBuf, sync::Arc};
use cache::Source;
pub fn clear_cache() -> std::io::Result<()> { cache::clear() }
pub fn release_candidates(visible: &[PathBuf], other_pane: Option<&[PathBuf]>, enabled: bool) -> Vec<PathBuf> {
    let shared: HashSet<_> = other_pane.into_iter().flatten().collect();
    visible.iter().filter(|path| {
        (enabled || path.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| ext.eq_ignore_ascii_case("appimage")))
            && !path.is_dir()
            && !shared.contains(path)
    }).cloned().collect()
}
/// Release previews from a pane that is leaving its folder. GPUI otherwise
/// retains both asset results and decoded images for the life of the process.
pub fn release(paths: &[PathBuf], generation: u64, window: &mut Window, cx: &mut App) {
    for path in paths {
        let source = Source::new(path.clone(), generation);
        if let Some(Some(thumbnail)) = cx.fetch_asset::<ThumbnailAsset>(&source) {
            let resource: Resource = thumbnail.into();
            if let Some(Ok(image)) = cx.fetch_asset::<ImgResourceLoader>(&resource) {
                cx.drop_image(image, Some(window));
            }
            cx.remove_asset::<ImgResourceLoader>(&resource);
        }
        cx.remove_asset::<ThumbnailAsset>(&source);
    }
}
struct ThumbnailAsset;
impl Asset for ThumbnailAsset {
    type Source = Source;
    type Output = Option<PathBuf>;
    fn load(source: Source, _cx: &mut App) -> impl std::future::Future<Output=Self::Output> + Send + 'static {
        async move { workers::generate(source).await }
    }
}
/// Show the themed icon while loading and whenever a provider cannot preview the file.
pub fn preview(path: &std::path::Path, icon: PathBuf, enabled: bool, size: f32, generation: u64) -> AnyElement {
    let source = enabled.then(|| Source::new(path.to_path_buf(), generation));
    let fallback: Resource = icon.into();
    let image = ImageSource::Custom(Arc::new(move |window,cx| {
        if let Some(source)=&source {
            if let Some(Some(path)) = window.use_asset::<ThumbnailAsset>(source,cx) {
                if let Some(Ok(image)) = window.use_asset::<ImgResourceLoader>(&Resource::from(path),cx) {return Some(Ok(image));}
            }
        }
        window.use_asset::<ImgResourceLoader>(&fallback,cx)
    }));
    img(image).max_w(px(size)).max_h(px(size)).object_fit(ObjectFit::Contain).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::release_candidates;

    #[test]
    fn cleanup_keeps_shared_and_disabled_previews() {
        let folder = tempfile::tempdir().unwrap();
        let image = folder.path().join("image.png");
        let shared = folder.path().join("shared.png");
        let appimage = folder.path().join("program.AppImage");
        let paths = vec![image.clone(), shared.clone(), appimage.clone(), folder.path().to_path_buf()];
        assert_eq!(release_candidates(&paths, Some(&[shared]), true), vec![image, appimage.clone()]);
        assert_eq!(release_candidates(&paths, None, false), vec![appimage]);
    }
}
