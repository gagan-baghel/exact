use super::*;

#[test]
fn seeded_scroll_updates_never_postpone_the_last_viewport() {
    let mut updates = ScrollUpdates::default();
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    assert!(updates.publish(true, start));
    assert_eq!(updates.deadline(), None);
    for ms in [1, 8, 16, 31] {
        assert!(!updates.publish(true, at(ms)));
        assert_eq!(updates.deadline(), Some(at(32)));
    }
    assert!(updates.publish(true, at(32)));
    assert_eq!(updates.deadline(), None);
    assert!(!updates.publish(true, at(33)));
    assert!(updates.publish(false, at(34)));
    assert_eq!(updates.deadline(), None);
    assert!(updates.publish(true, at(35)));
}

#[test]
fn seeded_assistive_offsets_refuse_stale_and_partial_ranges() {
    let position = |id, n| TextPosition {
        node: NodeId(id),
        character_index: n,
    };
    let offsets =
        |anchor, focus| selected_bytes("aé😀c", NodeId(7), TextSelection { anchor, focus });
    assert_eq!(offsets(position(7, 3), position(7, 1)), Some((7, 1)));
    assert_eq!(offsets(position(7, 0), position(7, 4)), Some((0, 8)));
    assert_eq!(offsets(position(7, 2), position(7, 2)), Some((3, 3)));
    assert_eq!(offsets(position(6, 1), position(7, 3)), None);
    assert_eq!(offsets(position(7, 1), position(6, 3)), None);
    assert_eq!(offsets(position(7, 1), position(7, 5)), None);
}

#[test]
fn seeded_reading_words_uses_character_offsets_without_wrapping() {
    let starts = |s: &str| {
        let field = Field {
            run: NodeId(7),
            value: s.to_owned(),
            session: None,
        };
        let mut node = Node::new(Role::TextInput);
        let text = field.expose(&mut node, None);
        assert_eq!(text.character_lengths().len(), s.chars().count());
        text.word_starts().to_vec()
    };
    assert_eq!(starts("abc  def.ghi jkl"), [5, 9, 13]);
    assert_eq!(starts("🚀 ok e\u{301}cole  12"), [2, 5, 13]);
    assert_eq!(starts("שלום עולם"), [5]);
    assert!(starts("   ").is_empty());
    assert_eq!(starts(&format!("{} x", "é".repeat(253))), [254]);
    // The reader narrows even a query at the end of the run to one byte.
    assert!(starts(&"x ".repeat(128)).is_empty());
}

#[test]
fn seeded_static_text_is_read_without_changing_button_or_field_names() {
    let text = named(Role::Label, "Hello world");
    assert_eq!(text.value(), Some("Hello world"));
    assert!(!text.supports_action(Request::Focus));
    let button = named(Role::Button, "Open");
    assert_eq!(button.label(), Some("Open"));
    assert!(button.supports_action(Request::Focus));
    assert!(button.supports_action(Request::Click));
    let mut field = named(Role::TextInput, "Title");
    field.set_value("草稿");
    assert_eq!(field.label(), Some("Title"));
    assert_eq!(field.value(), Some("草稿"));
    assert!(field.supports_action(Request::Focus));
    assert!(!field.supports_action(Request::Click));
}
