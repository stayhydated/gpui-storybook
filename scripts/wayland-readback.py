"""Build the examples against a private readback-enabled copy of GPUI 0.3.

No registry edits, workspace patches, or changes to the published lockfile.
The native renderer must render against its own glyph atlas, not a new
headless renderer. Reuse its existing texture-to-RGBA implementation.
"""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys


root = Path(__file__).resolve().parents[1]
if not sys.platform.startswith("linux"):
    sys.exit("Wayland readback requires Linux")
build = root / "target" / "wayland-readback"
workspace = build / "workspace"
packages = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform",
     subprocess.check_output(["rustc", "-vV"], text=True).split("host: ")[1].splitlines()[0]],
    cwd=root,
))["packages"]


def copy_package(name):
    [manifest] = [Path(pkg["manifest_path"]) for pkg in packages
                  if pkg["name"] == name and pkg["version"] == "0.3.0"
                  and (pkg["source"] or "").startswith("registry+")]
    dest = build / name
    shutil.copytree(manifest.parent, dest, dirs_exist_ok=True, copy_function=shutil.copyfile)
    return dest


def insert(source, anchor, addition):
    if source.count(anchor) != 1:
        sys.exit(f"Unsupported GPUI source at {anchor}")
    return source.replace(anchor, addition + anchor)


renderer = copy_package("gpui_renderer_wgpu")
platform = copy_package("gpui_platform_linux")
wgpu = renderer / "src/wgpu_renderer.rs"
source = wgpu.read_text()
start = source.index("        let width = target.texture.width();", source.index("    fn read_image("))
end = source.index("\n    }", start)
readback = source[start:end].replace("self.core", "core").replace("self\n            .core", "core")
readback = readback.replace("target.texture", "texture").replace("self.check_gpu_errors()?;", "")
method = """
    #[cfg(feature = "test-support")]
    pub fn capture_window(&mut self, scene: &Scene) -> anyhow::Result<image::RgbaImage> {
        let RendererState::Ready { core, .. } = &mut self.state else {
            anyhow::bail!("Surface is not ready");
        };
        let width = self.surface_config.width;
        let height = self.surface_config.height;
        anyhow::ensure!(width > 0 && height > 0, "Empty surface");
        anyhow::ensure!(matches!(core.target_format, wgpu::TextureFormat::Bgra8Unorm |
            wgpu::TextureFormat::Rgba8Unorm), "Unsupported readback format");
        let texture = core.resources.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("wayland_readback"),
            size: wgpu::Extent3d {width, height, depth_or_array_layers: 1},
            mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2,
            format: core.target_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[], texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let size = Size {width: DevicePixels(width as i32), height: DevicePixels(height as i32)};
        core.render_frame(scene, &view, size, wgpu::Color::TRANSPARENT, None)?;
""" + readback + "\n    }\n"
wgpu.write_text(insert(source, "    pub fn draw(&mut self, scene: &Scene)", method))
window = platform / "src/linux/wayland/window.rs"
window.write_text(insert(window.read_text(), "    fn draw(&self, scene: &Scene)", """
    #[cfg(feature = "test-support")]
    fn render_to_image(&self, scene: &Scene) -> anyhow::Result<image::RgbaImage> {
        self.borrow_mut().renderer.as_mut()
            .ok_or_else(|| anyhow::anyhow!("No Wayland renderer"))?.capture_window(scene)
    }

"""))
manifest = platform / "Cargo.toml"
manifest.write_text(manifest.read_text().replace(
    'test-support = ["gpui/test-support"]',
    'test-support = ["gpui/test-support", "gpui_renderer_wgpu/test-support", "dep:image"]'
) + '\n[dependencies.image]\nversion="0.25"\ndefault-features=false\noptional=true\n')
# Preserve local preferences and review artifacts across builds. Remove only
# stale copies previously managed by this script.
manifest_list = build / "workspace-files.json"
old = set(json.loads(manifest_list.read_text())) if manifest_list.exists() else set()
copied = set()
for name in subprocess.check_output(
        ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"], cwd=root
).decode().split("\0"):
    if name and (root / name).is_file():
        (workspace / name).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(root / name, workspace / name)
        copied.add(name)
for stale in old - copied:
    candidate = workspace / stale
    if candidate.resolve().is_relative_to(workspace.resolve()) and candidate.is_file():
        candidate.unlink()
manifest_list.write_text(json.dumps(sorted(copied)))
with (workspace / "Cargo.toml").open("a") as out:
    out.write('\n[patch.crates-io]\ngpui_renderer_wgpu={path="../gpui_renderer_wgpu"}\n'
              'gpui_platform_linux={path="../gpui_platform_linux"}\n')
with (workspace / "examples/story/Cargo.toml").open("a") as out:
    out.write('\n[dependencies.gpui_platform_linux]\nversion="=0.3.0"\nfeatures=["test-support"]\n')
subprocess.run(["cargo", "build", "--offline", "-p", "gpui-storybook-example-story",
                "--all-features", "--message-format", "short"],
               cwd=workspace, env={**os.environ, "CARGO_TARGET_DIR": str(build / "bin")}, check=True)
print(build / "bin/debug/gpui-storybook-example-story")
