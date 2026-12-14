use super::*;
use crate::{controls::ControlValue, presentation::StoryPresentation};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use gpui_kit::ClipboardItem;

const PREFIX: &str = "gpui-storybook://preview/";

/// Reproducible presentation of one concrete story, without executable input.
#[derive(Clone, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Preset {
    story_key: String,
    presentation: StoryPresentation,
    size: Option<(f32, f32)>,
    controls: BTreeMap<String, ControlValue>,
}

impl Gallery {
    pub(super) fn current_preset(&self, cx: &App) -> anyhow::Result<Preset> {
        let state = self.workbench_state.read(cx);
        let owner = state
            .active_story()
            .ok_or_else(|| anyhow::anyhow!("No active story"))?;
        let story = owner.read(cx);
        let key = story
            .story_key_label()
            .ok_or_else(|| anyhow::anyhow!("Story has no registration key"))?;
        let controls = story
            .control_target()
            .map(|target| target.snapshots(cx))
            .transpose()?
            .unwrap_or_default()
            .into_iter()
            .map(|snap| (snap.spec.key, snap.value))
            .collect();
        Ok(Preset {
            story_key: key.to_owned(),
            presentation: state.presentation(),
            size: state
                .responsive_size()
                .map(|s| (s.width.as_f32(), s.height.as_f32())),
            controls,
        })
    }

    pub(super) fn preview_link(&self, cx: &App) -> anyhow::Result<String> {
        Ok(format!(
            "{PREFIX}{}",
            URL_SAFE_NO_PAD.encode(serde_json::to_vec(&self.current_preset(cx)?)?)
        ))
    }

    pub(super) fn save_preset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.naming.read(cx).value().trim().to_owned();
        if name.is_empty() {
            return;
        }
        match self.preview_link(cx) {
            Ok(link) => {
                self.workspace.presets.insert(name, link);
                self.persist(cx);
                self.preview_error = None;
            },
            Err(err) => self.preview_error = Some(err.to_string().into()),
        }
        self.save_dialog = false;
        window.focus(&self.preview_focus, cx);
        cx.notify();
    }

    fn apply_preset(
        &mut self,
        preset: &Preset,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        if let Some((w, h)) = preset.size {
            anyhow::ensure!(
                (1.0..=16384.).contains(&w) && (1.0..=16384.).contains(&h),
                "Invalid preview size"
            );
        }
        let key = &preset.story_key;
        let (index, story) = self
            .stories
            .iter()
            .enumerate()
            .find_map(|(index, group)| {
                std::iter::once(group)
                    .chain(group.read(cx).variants.iter())
                    .find(|s| s.read(cx).story_key_label() == Some(key.as_str()))
                    .map(|s| (index, s.clone()))
            })
            .ok_or_else(|| anyhow::anyhow!("Preview story is unavailable"))?;
        let target = story.read(cx).control_target();
        let specs = target.as_ref().map(|t| t.specs()).unwrap_or_default();
        anyhow::ensure!(
            specs.len() == preset.controls.len(),
            "Preview control schema changed"
        );
        crate::controls::validate_control_values(specs, &preset.controls)?;
        let _lease = self
            .automation
            .as_ref()
            .map(|a| a.begin_operation())
            .transpose()?;
        self.active_index = Some(index);
        self.docs = false;
        self.workbench_state.update(cx, |state, cx| {
            story.read(cx).scroll_to_origin();
            state.set_active_story(Some(story), cx);
            state.fit_canvas(cx);
            if let Some((w, h)) = preset.size {
                state.resize_canvas(gpui_kit::size(px(w), px(h)), cx);
            }
            state.set_viewport(preset.presentation.viewport, cx);
            state.set_background(preset.presentation.background, cx);
            state.apply_controls(&preset.controls, cx)
        })?;
        self.reveal_selection(window, cx);
        self.confirm_active_story(cx);
        window.refresh();
        Ok(())
    }

    pub(super) fn load_preview(&mut self, link: &str, window: &mut Window, cx: &mut Context<Self>) {
        let result = (|| -> anyhow::Result<()> {
            let data = link
                .trim()
                .strip_prefix(PREFIX)
                .ok_or_else(|| anyhow::anyhow!("Copy a GPUI Storybook preview link first"))?;
            let preset = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(data)?)?;
            self.apply_preset(&preset, window, cx)
        })();
        self.preview_error = result.err().map(|e| e.to_string().into());
        cx.notify();
    }

    pub(super) fn presets_button(&self, cx: &Context<Self>) -> impl IntoElement {
        let gallery = cx.entity();
        Button::new("gallery-presets")
            .ghost()
            .small()
            .icon(Icon::new(IconName::Bookmark).size_4())
            .tooltip("Preview presets")
            .accessibility_label("Preview presets")
            .dropdown_menu(move |menu, _, cx| {
                let save = gallery.clone();
                let copy = gallery.clone();
                let paste = gallery.clone();
                let clear = gallery.clone();
                let menu = menu
                    .item(
                        PopupMenuItem::new("Save preset").on_click(move |_, window, cx| {
                            save.update(cx, |this, cx| {
                                this.save_dialog = true;
                                this.naming
                                    .update(cx, |input, cx| input.set_value("", window, cx));
                                let focus = this.naming.focus_handle(cx);
                                window.on_next_frame(move |window, cx| window.focus(&focus, cx));
                                cx.notify();
                            })
                        }),
                    )
                    .item(
                        PopupMenuItem::new("Copy preview link").on_click(move |_, _, cx| {
                            copy.update(cx, |this, cx| {
                                let result = this.preview_link(cx);
                                match result {
                                    Ok(link) => {
                                        cx.write_to_clipboard(ClipboardItem::new_string(link));
                                        this.preview_error = None;
                                    },
                                    Err(err) => this.preview_error = Some(err.to_string().into()),
                                }
                                cx.notify();
                            })
                        }),
                    )
                    .item(PopupMenuItem::new("Open copied preview").on_click(
                        move |_, window, cx| {
                            let text = cx
                                .read_from_clipboard()
                                .and_then(|item| item.text())
                                .unwrap_or_default();
                            paste.update(cx, |this, cx| this.load_preview(&text, window, cx));
                        },
                    ));
                let presets = &gallery.read(cx).workspace.presets;
                if presets.is_empty() {
                    return menu;
                }
                presets
                    .iter()
                    .fold(menu.separator(), |menu, (name, preset)| {
                        let owner = gallery.clone();
                        let preset = preset.clone();
                        menu.item(PopupMenuItem::new(name.clone()).on_click(
                            move |_, window, cx| {
                                owner.update(cx, |this, cx| {
                                    this.load_preview(&preset, window, cx);
                                })
                            },
                        ))
                    })
                    .separator()
                    .item(
                        PopupMenuItem::new("Clear saved presets").on_click(move |_, _, cx| {
                            clear.update(cx, |this, cx| {
                                this.workspace.presets.clear();
                                this.persist(cx);
                                cx.notify();
                            })
                        }),
                    )
            })
    }
}
