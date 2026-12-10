//! Render standalone and embedded SVG thumbnails at their source aspect ratio.
use std::{io::{Read, Write}, path::Path, process::{Command, Stdio}, time::Duration};

const MAX_RENDER_BYTES: u64 = 16 * 1024 * 1024;

fn command() -> Command {
    let mut command = Command::new("rsvg-convert");
    command.args(["-a", "-w", "256", "-h", "256"]);
    command
}

pub fn generate(input: &Path, output: &Path) -> bool {
    super::builtin::run(command().arg("-o").arg(output).arg(input), Duration::from_secs(20))
}

pub fn render(svg: &[u8]) -> Option<Vec<u8>> {
    let mut child = command().stdin(Stdio::piped()).stdout(Stdio::piped())
        .stderr(Stdio::null()).spawn().ok()?;
    child.stdin.take()?.write_all(svg).ok()?;
    let mut data = Vec::new();
    child.stdout.take()?.take(MAX_RENDER_BYTES + 1).read_to_end(&mut data).ok()?;
    if data.len() as u64 > MAX_RENDER_BYTES { let _ = child.kill(); let _ = child.wait(); return None; }
    child.wait().ok()?.success().then_some(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standalone_and_embedded_svg_preserve_source_aspect_ratio() {
        if Command::new("rsvg-convert").arg("--version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_err() { return; }
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="200"><rect width="400" height="200"/></svg>"#;
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("wide.svg");
        let output = dir.path().join("wide.png");
        std::fs::write(&input, svg).unwrap();
        assert!(generate(&input, &output));
        assert_eq!(image::image_dimensions(&output).unwrap(), (256, 128));
        let png = render(svg).unwrap();
        assert_eq!(image::load_from_memory(&png).unwrap().to_rgba8().dimensions(), (256, 128));
    }
}
