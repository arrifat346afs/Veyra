//! GPU regression tests. Readback is confined to this test harness, never the blur path.
use gpui::{
    BackdropBlur, BackdropBlurConfig, BorderStyle, Bounds, ContentMask, Corners, DevicePixels,
    Edges, Hsla, PlatformHeadlessRenderer, Quad, ScaledPixels, Scene, point, size,
};
use gpui_wgpu::WgpuHeadlessRenderer;
use image::RgbaImage;

const CASES: [(f32, u32); 6] = [(1., 1), (3., 1), (3., 2), (3., 4), (6., 4), (6., 6)];

fn bounds(x: f32, y: f32, width: f32, height: f32) -> Bounds<ScaledPixels> {
    Bounds {
        origin: point(x.into(), y.into()),
        size: size(width.into(), height.into()),
    }
}

fn quad(rect: Bounds<ScaledPixels>, color: Hsla) -> Quad {
    Quad {
        order: 0,
        bounds: rect,
        content_mask: ContentMask { bounds: rect },
        background: color.into(),
        border_color: color,
        border_style: BorderStyle::Solid,
        border_widths: Edges::default(),
        corner_radii: Corners::default(),
    }
}

fn blur(scene: &mut Scene, rect: Bounds<ScaledPixels>, size: f32, passes: u32, opacity: f32) {
    scene.insert_backdrop_blur(BackdropBlur {
        order: 0,
        bounds: rect,
        content_mask: ContentMask { bounds: rect },
        corner_radii: Corners::default(),
        opacity,
        config: BackdropBlurConfig {
            enabled: true,
            size,
            passes,
            vibrancy: 0.,
            noise: 0.,
        },
    });
}

#[test]
fn uniform_transparent_backdrop_keeps_color_and_alpha_for_every_pass_count() -> anyhow::Result<()> {
    let mut renderer = WgpuHeadlessRenderer::new_transparent()?;
    let rect = bounds(0., 0., 129., 67.);
    let mut original = Scene::default();
    original.insert_primitive(quad(rect, gpui::hsla(0.08, 0.6, 0.55, 0.4)));
    original.finish();
    let expected =
        renderer.render_scene_to_image(&original, size(DevicePixels(129), DevicePixels(67)))?;
    let expected = expected.get_pixel(64, 32).0;
    let mut failures = Vec::new();
    for (size_value, passes) in CASES {
        let mut scene = Scene::default();
        scene.insert_primitive(quad(rect, gpui::hsla(0.08, 0.6, 0.55, 0.4)));
        blur(&mut scene, rect, size_value, passes, 1.);
        scene.finish();
        let image =
            renderer.render_scene_to_image(&scene, size(DevicePixels(129), DevicePixels(67)))?;
        let pixel = image.get_pixel(64, 32).0;
        println!("uniform size={size_value} passes={passes}: {pixel:?}, original={expected:?}");
        if pixel.iter().zip(expected).any(|(a, b)| a.abs_diff(b) > 3) {
            failures.push((size_value, passes, pixel));
        }
    }
    assert!(
        failures.is_empty(),
        "blur changed a uniform backdrop: {failures:?}"
    );
    Ok(())
}

fn text_pattern(scene: &mut Scene, alpha: f32) {
    // Non-overlapping white cards and black text-like strokes, all at the same alpha.
    for y in 0..128 {
        for x in (0..256).step_by(2) {
            let ink = y % 32 >= 8 && y % 32 < 24 && x % 32 >= 6 && x % 32 < 26 && x % 8 < 4;
            scene.insert_primitive(quad(
                bounds(x as f32, y as f32, 2., 1.),
                gpui::hsla(0., 0., if ink { 0. } else { 1. }, alpha),
            ));
        }
    }
}

fn edge_energy(image: &RgbaImage) -> f64 {
    let mut sum = 0.;
    for y in 24..104 {
        for x in 24..232 {
            let a = image.get_pixel(x, y)[0] as f64;
            let b = image.get_pixel(x + 1, y)[0] as f64;
            let c = image.get_pixel(x, y + 1)[0] as f64;
            sum += (a - b).powi(2) + (a - c).powi(2);
        }
    }
    sum / (80. * 208.)
}

#[test]
fn more_passes_diffuse_text_without_revealing_the_original_transparent_backdrop()
-> anyhow::Result<()> {
    let mut renderer = WgpuHeadlessRenderer::new_transparent()?;
    let mut energies = Vec::new();
    for (size_value, passes) in CASES {
        let mut scene = Scene::default();
        text_pattern(&mut scene, 0.4);
        blur(
            &mut scene,
            bounds(0., 0., 256., 128.),
            size_value,
            passes,
            1.,
        );
        scene.finish();
        let image =
            renderer.render_scene_to_image(&scene, size(DevicePixels(256), DevicePixels(128)))?;
        let energy = edge_energy(&image);
        let alpha_min = image.pixels().map(|p| p[3]).min().unwrap();
        let alpha_max = image.pixels().map(|p| p[3]).max().unwrap();
        println!(
            "text size={size_value} passes={passes}: edge energy={energy:.4}, alpha={alpha_min}..{alpha_max}"
        );
        energies.push(energy);
        assert!(
            (100..=104).contains(&alpha_min) && (100..=104).contains(&alpha_max),
            "blur opacity changed with size={size_value}, passes={passes}: {alpha_min}..{alpha_max}"
        );
    }
    assert!(energies[2] < energies[1] && energies[3] <= energies[2]);
    assert!(energies[5] <= energies[4]);
    assert!(
        energies[3] < 0.1,
        "four-pass blur retained sharp text: {}",
        energies[3]
    );
    Ok(())
}

fn assert_close(actual: [u8; 4], expected: [u8; 4]) {
    assert!(
        actual.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 3),
        "actual={actual:?}, expected={expected:?}"
    );
}

#[test]
fn opaque_backdrop_is_also_color_neutral_and_survives_resizing() -> anyhow::Result<()> {
    let mut renderer = WgpuHeadlessRenderer::new()?;
    for (width, height) in [(129, 67), (7, 3), (1, 1), (256, 128)] {
        for (size_value, passes) in CASES {
            let mut scene = Scene::default();
            let rect = bounds(0., 0., width as f32, height as f32);
            scene.insert_primitive(quad(rect, gpui::hsla(0., 1., 0.5, 1.)));
            blur(&mut scene, rect, size_value, passes, 1.);
            scene.finish();
            let image = renderer
                .render_scene_to_image(&scene, size(DevicePixels(width), DevicePixels(height)))?;
            for pixel in image.pixels() {
                assert_close(pixel.0, [255, 0, 0, 255]);
            }
        }
    }
    Ok(())
}

#[test]
fn rounded_mask_opacity_and_foreground_use_the_correct_snapshot() -> anyhow::Result<()> {
    let mut renderer = WgpuHeadlessRenderer::new_transparent()?;
    let dimensions = size(DevicePixels(256), DevicePixels(128));
    let mut original = Scene::default();
    text_pattern(&mut original, 0.4);
    original.finish();
    let original = renderer.render_scene_to_image(&original, dimensions)?;
    let mut full_blur = Scene::default();
    text_pattern(&mut full_blur, 0.4);
    blur(&mut full_blur, bounds(0., 0., 256., 128.), 3., 4, 1.);
    full_blur.finish();
    let full_blur = renderer.render_scene_to_image(&full_blur, dimensions)?;

    let mut scene = Scene::default();
    text_pattern(&mut scene, 0.4);
    scene.insert_backdrop_blur(BackdropBlur {
        order: 0,
        bounds: bounds(32.25, 16.25, 192., 96.),
        content_mask: ContentMask {
            bounds: bounds(0., 0., 212., 128.),
        },
        corner_radii: Corners {
            top_left: 16.5.into(),
            top_right: 16.5.into(),
            bottom_left: 16.5.into(),
            bottom_right: 16.5.into(),
        },
        config: BackdropBlurConfig {
            size: 3.,
            passes: 4,
            vibrancy: 0.,
            noise: 0.,
            ..Default::default()
        },
        opacity: 0.35,
    });
    scene.insert_primitive(quad(bounds(96., 64., 8., 8.), gpui::red()));
    scene.finish();
    let actual = renderer.render_scene_to_image(&scene, dimensions)?;
    for (x, y, coverage) in [
        (100, 40, 0.35),
        (100, 16, 0.35 * 0.75),
        (33, 17, 0.),
        (218, 60, 0.),
        (20, 60, 0.),
    ] {
        let expected = std::array::from_fn(|channel| {
            let original = original.get_pixel(x, y)[channel] as f32;
            let blurred = full_blur.get_pixel(x, y)[channel] as f32;
            (original * (1. - coverage) + blurred * coverage).round() as u8
        });
        assert_close(actual.get_pixel(x, y).0, expected);
    }
    assert_close(actual.get_pixel(100, 68).0, [255, 0, 0, 255]);
    Ok(())
}

#[test]
fn different_blur_configs_in_one_frame_do_not_share_the_last_parameters() -> anyhow::Result<()> {
    let mut renderer = WgpuHeadlessRenderer::new_transparent()?;
    let dimensions = size(DevicePixels(256), DevicePixels(128));
    let mut reference = Vec::new();
    for (size_value, passes) in [(1., 1), (6., 6)] {
        let mut scene = Scene::default();
        text_pattern(&mut scene, 0.4);
        if passes == 6 {
            blur(&mut scene, bounds(0., 0., 96., 128.), 1., 1, 1.);
        }
        blur(
            &mut scene,
            bounds(0., 0., 256., 128.),
            size_value,
            passes,
            1.,
        );
        scene.finish();
        reference.push(renderer.render_scene_to_image(&scene, dimensions)?);
    }
    let mut scene = Scene::default();
    text_pattern(&mut scene, 0.4);
    blur(&mut scene, bounds(0., 0., 96., 128.), 1., 1, 1.);
    blur(&mut scene, bounds(64., 0., 192., 128.), 6., 6, 1.);
    scene.finish();
    let actual = renderer.render_scene_to_image(&scene, dimensions)?;
    for (x, y) in [(12, 40), (40, 60)] {
        assert_close(actual.get_pixel(x, y).0, reference[0].get_pixel(x, y).0);
    }
    // This reference has the identical first blur in its snapshot, followed by
    // a full-frame second blur. Only the composite bounds differ.
    for (x, y) in [(80, 80), (160, 40), (230, 60)] {
        assert_close(actual.get_pixel(x, y).0, reference[1].get_pixel(x, y).0);
    }
    // A regression in the composite used to raise alpha after each overlapping blur.
    for pixel in actual.pixels() {
        assert!((100..=104).contains(&pixel[3]));
    }
    Ok(())
}

// A deliberately small scalar oracle for the published Hyprland kernels. This
// runs only in tests and includes the UNORM rounding between GPU render passes.
fn reference_level(source: &RgbaImage, width: u32, height: u32, size: f32, up: bool) -> RgbaImage {
    let taps: &[(f32, f32, f32)] = if up {
        &[
            (-2., 0., 1.),
            (-1., 1., 2.),
            (0., 2., 1.),
            (1., 1., 2.),
            (2., 0., 1.),
            (1., -1., 2.),
            (0., -2., 1.),
            (-1., -1., 2.),
        ]
    } else {
        &[
            (0., 0., 4.),
            (-1., -1., 1.),
            (1., -1., 1.),
            (-1., 1., 1.),
            (1., 1., 1.),
        ]
    };
    let offset = size * if up { 0.25 } else { 1.0 };
    RgbaImage::from_fn(width, height, |x, y| {
        let sx = (x as f32 + 0.5) * source.width() as f32 / width as f32 - 0.5;
        let sy = (y as f32 + 0.5) * source.height() as f32 / height as f32 - 0.5;
        image::Rgba(std::array::from_fn(|channel| {
            let mut value = 0.;
            for &(dx, dy, weight) in taps {
                let tx = sx + dx * offset;
                let ty = sy + dy * offset;
                let ix = tx.floor() as i32;
                let iy = ty.floor() as i32;
                let fx = tx - tx.floor();
                let fy = ty - ty.floor();
                for (ox, wx) in [(0, 1. - fx), (1, fx)] {
                    for (oy, wy) in [(0, 1. - fy), (1, fy)] {
                        let px = (ix + ox).clamp(0, source.width() as i32 - 1) as u32;
                        let py = (iy + oy).clamp(0, source.height() as i32 - 1) as u32;
                        value += source.get_pixel(px, py)[channel] as f32 * wx * wy * weight;
                    }
                }
            }
            (value / if up { 12. } else { 8. }).round() as u8
        }))
    })
}

#[test]
fn every_texture_chain_matches_the_normalized_kernel_reference() -> anyhow::Result<()> {
    let mut renderer = WgpuHeadlessRenderer::new_transparent()?;
    let dimensions = size(DevicePixels(256), DevicePixels(128));
    let mut source = Scene::default();
    text_pattern(&mut source, 0.4);
    source.finish();
    let source = renderer.render_scene_to_image(&source, dimensions)?;
    for (size_value, passes) in CASES {
        let mut reference = source.clone();
        let mut sizes = vec![(source.width(), source.height())];
        for _ in 0..passes {
            let width = reference.width().div_ceil(2);
            let height = reference.height().div_ceil(2);
            reference = reference_level(&reference, width, height, size_value, false);
            sizes.push((width, height));
        }
        for &(width, height) in sizes[..passes as usize].iter().rev() {
            reference = reference_level(&reference, width, height, size_value, true);
        }
        let mut scene = Scene::default();
        text_pattern(&mut scene, 0.4);
        blur(
            &mut scene,
            bounds(0., 0., 256., 128.),
            size_value,
            passes,
            1.,
        );
        scene.finish();
        let actual = renderer.render_scene_to_image(&scene, dimensions)?;
        let max_error = actual
            .pixels()
            .zip(reference.pixels())
            .flat_map(|(a, b)| a.0.into_iter().zip(b.0).map(|(a, b)| a.abs_diff(b)))
            .max()
            .unwrap();
        println!("kernel size={size_value} passes={passes}: maximum channel error={max_error}");
        assert!(
            max_error <= 3,
            "incorrect kernel or source texture at size={size_value}, passes={passes}"
        );
    }
    Ok(())
}
