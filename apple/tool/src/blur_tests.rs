use super::*;

#[test]
fn a_standalone_build_points_to_the_rejected_filter_before_prebuild() {
    let source = r#"component App:
  state names: string[] = []
  view:
    text "Lake" filter=(names.isEmpty() ? "none" : "blur(2px)")
"#;
    let (app, _) = compile_ios_plan(source);
    let options = build::Options {
        simulator: true,
        development: false,
        reference: false,
    };
    let path = app.path().join("app.contract");
    let error = build::build_preparing(options, &path, |_| panic!("reached prebuild")).unwrap_err();
    let crate::Failure::Admission(findings) = error else {
        panic!("{error:?}");
    };
    assert_eq!(findings.len(), 1);
    let finding = &findings[0];
    let range = finding.range.as_ref().unwrap();
    assert_eq!(&source[range.start..range.end], "filter");
    assert_eq!(finding.actual.as_deref(), Some("style-binding.computed"));
    assert_eq!(finding.expected.as_deref(), Some(link::UIKIT_FILTER_REPAIR));
    assert!(finding.message.contains("paint reader for filter"));
}

#[test]
fn a_query_can_blur_the_image_and_label_in_a_uikit_product() {
    let source = r#"component App:
  state query = " "
  view:
    column:
      image "assets/lake.png" alt="Lake" width=100 height=80 filter=(query.trim().isEmpty() ? "none" : "blur(6px)")
      text "Lake" filter=(query.trim().isEmpty() ? "none" : "blur(2px)")
"#;
    let (app, plan) = compile_ios_plan(source);
    for linked in [false, true] {
        check_ios_plan(&plan, app.path(), false, linked).unwrap();
    }
    let invalid = source.replace("blur(6px)", "brightness(2)");
    let (app, plan) = compile_ios_plan(&invalid);
    let errors = check_ios_plan(&plan, app.path(), false, true).unwrap_err();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].key.as_deref(), Some("style-binding.computed"));
    assert!(
        errors[0].message.contains("paint reader for filter"),
        "{errors:?}"
    );
    assert_eq!(errors[0].nodes, [exact_plan::NodesId(1)]);
    assert!(errors[0].binding.is_some());
    assert!(errors[0].guidance.as_deref().unwrap().contains("blur("));

    let (app, invalid) = compile_ios_plan(&invalid.replace("column:", "column display=query:"));
    let errors = check_ios_plan(&invalid, app.path(), false, true).unwrap_err();
    assert!(
        errors
            .iter()
            .any(|r| r.message.contains(r#""style-binding.computed": 2"#)),
        "{errors:?}"
    );
}

#[test]
fn an_unattached_filter_still_reports_a_plan_error() {
    let (app, mut plan) = compile_ios_plan(
        r#"component App:
  state query = "Lake"
  view:
    text "Lake" filter=(query.trim().isEmpty() ? "none" : query.trim())
"#,
    );
    plan.nodes.to_mut()[0].bindings.len = 0;
    let plan = Plan::decode(&plan.encode()).unwrap();
    let errors = check_ios_plan(&plan, app.path(), false, true).unwrap_err();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].nodes.is_empty());
    assert!(errors[0].message.contains("filter"), "{errors:?}");
}

#[test]
fn a_shared_blur_binding_distinguishes_a_missing_frame_from_an_invalid_choice() {
    let source = r#"component App:
  state query = "Lake"
  view:
    column:
      if true:
        text "Inside"
      text "Outside" filter=(query.trim().isEmpty() ? "none" : "blur(2px)")
"#;
    let check = |src: &str, local: bool| {
        let (app, mut plan) = compile_ios_plan(src);
        let inside = plan.nodes.iter().position(|n| n.arm.is_some()).unwrap();
        let outside = plan.nodes.len() - 1;
        assert!(inside < outside);
        let labels = [inside, outside].map(|i| NodesId(i as u32));
        let bindings = plan.node(labels[1]).bindings;
        plan.nodes.to_mut()[inside].bindings = bindings;
        if local {
            plan.slots[0].owner = plan.node(labels[0]).arm;
        }
        let plan = Plan::decode(&plan.encode()).unwrap();
        let errors = check_ios_plan(&plan, app.path(), false, true).unwrap_err();
        let expected = if local { &labels[1..] } else { &labels[..] };
        assert_eq!(errors.len(), expected.len(), "{errors:?}");
        for (error, &node) in errors.iter().zip(expected) {
            assert_eq!(error.key.as_deref(), Some("style-binding.computed"));
            assert_eq!(error.nodes, [node]);
            assert!(error.binding.is_some());
            assert!(error.guidance.as_deref().unwrap().contains("blur("));
        }
    };
    check(source, true);
    check(&source.replace("blur(2px)", "blur(65px)"), false);
    check(&source.replace(r#""blur(2px)""#, "query.trim()"), false);
}
