use anyhow::anyhow;

use gpui_kit::AssetSource;
use rust_embed::RustEmbed;

pub use gpui_kit::assets::Assets as ComponentAssets;

// Kit fetches component icons on demand on the web. Bundle the gallery's icons
// here so its controls render on the first frame, even when offline.
gpui_kit::assets::icon_assets!(
    GalleryIcons,
    [
        Activity,
        AppWindow,
        ArrowDown,
        ArrowLeft,
        ArrowRight,
        ArrowUp,
        Bell,
        BookOpen,
        Bookmark,
        Calendar,
        Check,
        ChevronDown,
        ChevronRight,
        CirclePlay,
        CircleX,
        Close,
        Command,
        Copy,
        Eye,
        File,
        Folder,
        FolderOpen,
        Grid2x2,
        Grid3x3,
        Heart,
        Image,
        Info,
        Layers,
        LoaderCircle,
        Maximize,
        Minimize,
        Monitor,
        MonitorSmartphone,
        Moon,
        MousePointerClick,
        PaintBucket,
        Palette,
        PanelBottom,
        PanelBottomClose,
        PanelBottomOpen,
        PanelLeftClose,
        PanelLeftOpen,
        PanelRight,
        PanelRightClose,
        PanelRightOpen,
        Plus,
        RotateCcw,
        Scan,
        Search,
        SearchX,
        Settings2,
        SlidersHorizontal,
        Smartphone,
        SquareMousePointer,
        Star,
        Tablet,
        Tags,
    ]
);

#[cfg(target_family = "wasm")]
thread_local! {
    static COMPONENT_ASSETS: ComponentAssets = ComponentAssets::new(
        "https://raw.githubusercontent.com/longbridge/gpui-kit/v1.0.0/crates/assets"
    );
}

#[cfg(not(target_family = "wasm"))]
fn load_component_asset(path: &str) -> gpui_kit::Result<Option<std::borrow::Cow<'static, [u8]>>> {
    ComponentAssets.load(path)
}

#[cfg(target_family = "wasm")]
fn load_component_asset(path: &str) -> gpui_kit::Result<Option<std::borrow::Cow<'static, [u8]>>> {
    COMPONENT_ASSETS.with(|assets| assets.load(path))
}

#[cfg(not(target_family = "wasm"))]
fn list_component_assets(path: &str) -> gpui_kit::Result<Vec<gpui_kit::SharedString>> {
    ComponentAssets.list(path)
}

#[cfg(target_family = "wasm")]
fn list_component_assets(path: &str) -> gpui_kit::Result<Vec<gpui_kit::SharedString>> {
    COMPONENT_ASSETS.with(|assets| assets.list(path))
}

#[derive(RustEmbed)]
#[folder = "assets"]
#[include = "i18n/**/*"]
#[include = "themes/**/*"]
#[exclude = "*.DS_Store"]
pub struct LocalAssets;

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui_kit::Result<Option<std::borrow::Cow<'static, [u8]>>> {
        if path.is_empty() {
            return Ok(None);
        }

        if path.starts_with("icons/") {
            if let Some(icon) = GalleryIcons.load(path)? {
                return Ok(Some(icon));
            }
            return load_component_asset(path);
        }

        LocalAssets::get(path)
            .map(|f| Some(f.data))
            .ok_or_else(|| anyhow!("could not find asset at path \"{path}\""))
    }

    fn list(&self, path: &str) -> gpui_kit::Result<Vec<gpui_kit::SharedString>> {
        let mut results = Vec::new();

        if path.is_empty() || path.starts_with("icons") || "icons".starts_with(path) {
            results.extend(list_component_assets(path)?);
            results.extend(GalleryIcons.list(path)?);
            results.sort_unstable();
            results.dedup();
        }

        results.extend(
            LocalAssets::iter()
                .filter(|asset_path| asset_path.starts_with(path))
                .map(Into::into),
        );

        Ok(results)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gallery_controls_have_embedded_icons_before_the_first_frame() {
        for path in [
            "icons/panel-left-close.svg",
            "icons/panel-left-open.svg",
            "icons/search.svg",
            "icons/book-open.svg",
            "icons/copy.svg",
            "icons/check.svg",
            "icons/settings-2.svg",
            "icons/chevron-down.svg",
        ] {
            assert!(
                matches!(GalleryIcons.load(path), Ok(Some(bytes)) if !bytes.is_empty()),
                "{path} needs a bundled icon"
            );
        }
    }

    #[test]
    fn asset_source_loads_local_and_component_assets() {
        let assets = Assets;

        assert!(
            assets
                .load("")
                .expect("blank path should be valid")
                .is_none()
        );
        assert!(
            assets
                .load("themes/adventure.json")
                .expect("embedded theme should load")
                .is_some()
        );
        assert!(
            assets
                .load("icons/arrow-down.svg")
                .expect("component icon should load")
                .is_some()
        );
        assert!(assets.load("missing.asset").is_err());
    }

    #[test]
    fn asset_lists_support_root_local_and_partial_icon_prefixes() {
        let assets = Assets;
        let root = assets.list("").expect("root assets should list");
        let themes = assets.list("themes/").expect("themes should list");
        let icons = assets
            .list("icon")
            .expect("partial icon prefix should list");

        assert!(root.iter().any(|path| path == "themes/adventure.json"));
        assert!(themes.iter().all(|path| path.starts_with("themes/")));
        assert!(icons.iter().any(|path| path.starts_with("icons/")));
    }
}
