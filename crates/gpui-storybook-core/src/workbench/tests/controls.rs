use super::*;

#[gpui_kit::test]
fn external_story_recreation_rebinds_control_editor_subscriptions(cx: &mut TestAppContext) {
    let window = cx.update(|cx| {
        gpui_kit::init(cx);
        cx.open_window(Default::default(), |window, cx| {
            cx.new(|cx| RecreatedControlWorkbenchFixture::new(window, cx))
        })
        .expect("recreated control fixture window")
    });
    let mut visual_cx = VisualTestContext::from_window(window.into(), cx);
    let fixture = window
        .root(&mut visual_cx)
        .expect("recreated control fixture should be the window root");
    let (story, workbench) = fixture.read_with(&visual_cx, |fixture, _| {
        (fixture.story.clone(), fixture.workbench.clone())
    });
    visual_cx.update(|window, cx| {
        _ = window.draw(cx);
    });
    let original_editor_ids = workbench.read_with(&visual_cx, |workbench, _| {
        workbench
            .editors
            .iter()
            .map(|(key, editor)| {
                let id = match editor {
                    ControlEditor::Text(state) | ControlEditor::Number { state, .. } => {
                        state.entity_id()
                    },
                    ControlEditor::Range { state, .. } => state.entity_id(),
                    ControlEditor::Color(state) => state.entity_id(),
                };
                (key.clone(), id)
            })
            .collect::<BTreeMap<_, _>>()
    });

    visual_cx.update(|window, cx| {
        story.update(cx, |story, cx| {
            assert!(story.recreate_for_scenario(window, cx));
        });
    });
    visual_cx.run_until_parked();
    visual_cx.update(|window, cx| {
        _ = window.draw(cx);
    });

    let (recreated_editor_ids, text, number, range, color) =
        workbench.read_with(&visual_cx, |workbench, _| {
            let ids = workbench
                .editors
                .iter()
                .map(|(key, editor)| {
                    let id = match editor {
                        ControlEditor::Text(state) | ControlEditor::Number { state, .. } => {
                            state.entity_id()
                        },
                        ControlEditor::Range { state, .. } => state.entity_id(),
                        ControlEditor::Color(state) => state.entity_id(),
                    };
                    (key.clone(), id)
                })
                .collect::<BTreeMap<_, _>>();
            let Some(ControlEditor::Text(text)) = workbench.editors.get("label") else {
                panic!("recreated text control editor should exist");
            };
            let Some(ControlEditor::Number { state: number, .. }) = workbench.editors.get("count")
            else {
                panic!("recreated number control editor should exist");
            };
            let Some(ControlEditor::Range { state: range, .. }) = workbench.editors.get("ratio")
            else {
                panic!("recreated range control editor should exist");
            };
            let Some(ControlEditor::Color(color)) = workbench.editors.get("tint") else {
                panic!("recreated color control editor should exist");
            };
            (
                ids,
                text.clone(),
                number.clone(),
                range.clone(),
                color.clone(),
            )
        });
    assert_eq!(original_editor_ids.len(), 4);
    assert_eq!(recreated_editor_ids.len(), 4);
    for (key, original_id) in original_editor_ids {
        assert_ne!(recreated_editor_ids.get(&key), Some(&original_id), "{key}");
    }
    assert_eq!(
        story.read_with(&visual_cx, |story, _| story.recreation_generation()),
        1
    );

    let tint = gpui_kit::Hsla {
        h: 0.5,
        s: 0.6,
        l: 0.4,
        a: 0.8,
    };
    visual_cx.update(|window, cx| {
        text.update(cx, |editor, cx| {
            editor.set_value("rebound", window, cx);
            cx.emit(InputEvent::Change);
        });
        number.update(cx, |editor, cx| {
            editor.set_value("9", window, cx);
            cx.emit(InputEvent::Change);
        });
        range.update(cx, |_, cx| {
            // The f32 slider endpoint rounds above the declared f64 maximum.
            cx.emit(SliderEvent::Change(0.8.into()));
        });
        color.update(cx, |_, cx| {
            cx.emit(ColorPickerEvent::Change(Some(tint)));
        });
    });
    visual_cx.run_until_parked();

    let values = visual_cx.update(|_, cx| {
        let target = story
            .read(cx)
            .control_target()
            .expect("recreated story should expose controls");
        ["label", "count", "ratio", "tint"].map(|key| {
            target
                .value(key, cx)
                .expect("control should remain readable")
        })
    });
    assert_eq!(
        values,
        [
            ControlValue::Text("rebound".to_owned()),
            ControlValue::Integer(9),
            ControlValue::Float(0.8),
            ControlValue::Color(crate::controls::control_color(tint)),
        ]
    );
}

#[gpui_kit::test]
fn checkbox_reports_rejected_edits_and_clears_the_error_on_success(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (fixture, cx) = cx.add_window_view(RecreatedControlWorkbenchFixture::new);
    let (target, workbench) = fixture.read_with(cx, |fixture, cx| {
        (
            fixture.story.read(cx).control_target().unwrap(),
            fixture.workbench.clone(),
        )
    });
    let click_checkbox = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let row = cx
            .debug_bounds("workbench-control-row-enabled")
            .expect("checkbox row");
        // The checkbox sits below the label, just above the row's bottom padding.
        cx.simulate_click(
            row.bottom_left() + point(px(8.), px(-20.)),
            gpui_kit::Modifiers::none(),
        );
        cx.run_until_parked();
    };

    click_checkbox(cx);
    workbench.read_with(cx, |panel, cx| {
        assert_eq!(
            target.value("enabled", cx),
            Ok(ControlValue::Boolean(false))
        );
        assert_eq!(
            panel.last_error.as_deref(),
            Some("story control `enabled` expected multiple items, received one item")
        );
    });
    cx.update(|_, cx| target.set("count", ControlValue::Integer(2), cx).unwrap());
    click_checkbox(cx);
    workbench.read_with(cx, |panel, cx| {
        assert_eq!(target.value("enabled", cx), Ok(ControlValue::Boolean(true)));
        assert_eq!(panel.last_error, None);
    });
}
