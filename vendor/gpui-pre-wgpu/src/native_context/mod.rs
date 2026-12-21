//! Native graphics startup policy, shared by window creation and device recovery.
//!
//! Initializing the GL backend loads EGL/OpenGL drivers even when Vulkan wins
//! adapter selection. Try hardware Vulkan alone first, then retain the original
//! Vulkan + GL selection as a compatibility fallback (including software on
//! initial startup). Never keep a failed attempt's surface or instance alive.
use crate::{CompositorGpuHint, WgpuContext, WgpuSurfaceConfig};
use anyhow::Context as _;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

mod policy;
use policy::{attempts, initialize};

/// The returned surface owns a clone of the window handle, and always belongs
/// to the returned context's instance. Both are replaced together on fallback.
pub(crate) fn create<W>(
    window: &W,
    config: &WgpuSurfaceConfig,
    compositor_gpu: Option<CompositorGpuHint>,
    reject_software: bool,
) -> anyhow::Result<(WgpuContext, wgpu::Surface<'static>)>
where
    W: HasWindowHandle + HasDisplayHandle + std::fmt::Debug + Send + Sync + Clone + 'static,
{
    let attempts = attempts(wgpu::Backends::from_env(), reject_software);
    initialize(&attempts, |attempt| {
        let instance =
            WgpuContext::instance_with_backends(Some(Box::new(window.clone())), attempt.backends);
        let surface = instance
            .create_surface(window.clone())
            .context("Failed to create surface")?;
        let context = if attempt.reject_software {
            WgpuContext::new_rejecting_software(instance, &surface, config, compositor_gpu)
        } else {
            WgpuContext::new(instance, &surface, config, compositor_gpu)
        }?;
        Ok((context, surface))
    })
}
