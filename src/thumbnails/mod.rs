//! Asynchronous, cached previews using image-rs and installed desktop thumbnailers.
mod cache;
mod appimage;
mod builtin;
mod office;
mod providers;
mod svg;
mod workers;
mod recent;
use gpui_kit::*;
use std::{collections::HashSet, path::PathBuf, sync::Arc};
use cache::Source;
use recent::Recent;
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
        if let Some(Some(thumbnail)) = cx.cached_asset::<ThumbnailAsset>(&source) {
            let resource = Resource::from(thumbnail);
            let retained = cx.try_global::<Recent>().and_then(|recent| recent.get(path));
            if retained != Some(&resource) {
                release_image(&resource, Some(window), cx);
            }
        }
        cx.remove_asset::<ThumbnailAsset>(&source);
    }
}

fn release_image(resource: &Resource, window: Option<&mut Window>, cx: &mut App) {
    if let Some(Ok(image)) = cx.cached_asset::<ImgResourceLoader>(resource) {
        cx.drop_image(image, window);
    }
    cx.remove_asset::<ImgResourceLoader>(resource);
}

/// Keep only completed previews from the tab we are leaving. The next visit
/// still validates each file in the background before using its current key.
pub(crate) fn retain_tab_previews<'a>(
    paths: impl IntoIterator<Item = &'a PathBuf>,
    generation: u64,
    window: &mut Window,
    cx: &mut App,
) {
    // Multiple windows can share a GPUI asset request.
    let release_sources = cx.windows().len() == 1;
    for path in paths {
        let source = Source::new(path.clone(), generation);
        if let Some(Some(thumbnail)) = cx.cached_asset::<ThumbnailAsset>(&source) {
            let resource = Resource::from(thumbnail);
            if matches!(cx.cached_asset::<ImgResourceLoader>(&resource), Some(Ok(_))) {
                let evicted = cx.default_global::<Recent>().retain(path, resource);
                if let Some(evicted) = evicted {
                    release_image(&evicted, Some(window), cx);
                }
            } else if release_sources {
                cx.remove_asset::<ImgResourceLoader>(&resource);
            }
        }
        if release_sources {
            cx.remove_asset::<ThumbnailAsset>(&source);
        }
    }
}

pub(crate) fn forget_recent(cx: &mut App) {
    let resources: Vec<_> = cx.default_global::<Recent>().drain().collect();
    for resource in &resources {
        release_image(resource, None, cx);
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
/// Load a generated preview, if one is ready. Icon fallback belongs to file_icon.
pub(crate) fn load_image(path: &std::path::Path, generation: u64, window: &mut Window, cx: &mut App)
    -> Option<Result<Arc<RenderImage>, ImageCacheError>>
{
    let source = Source::new(path.to_path_buf(), generation);
    match window.use_asset::<ThumbnailAsset>(&source, cx) {
        Some(Some(thumbnail)) => window
            .use_asset::<ImgResourceLoader>(&Resource::from(thumbnail), cx)
            .and_then(Result::ok)
            .map(Ok),
        Some(None) => None,
        None => {
            let previous = cx.try_global::<Recent>()?.get(path)?;
            cx.cached_asset::<ImgResourceLoader>(previous)
        }
    }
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
