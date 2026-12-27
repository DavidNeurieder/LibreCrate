use super::*;
use crate::vault::tests::make_test_vault_with_dir;

fn fixture_path(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("test_resources")
        .join(name)
}

fn import_sample(vault: &Vault, name: &str) -> DocumentRow {
    let path = fixture_path(name);
    assert!(path.exists(), "fixture missing: {}", path.display());
    let id = vault.import_file(&path).unwrap();
    vault
        .list_documents()
        .unwrap()
        .into_iter()
        .find(|d| d.id == id)
        .unwrap()
}

fn loaded_state(vault: &Arc<Vault>, doc: DocumentRow) -> State {
    let (mut state, _task) = State::new(doc.clone(), vault.clone(), None);
    assert!(state.loading);
    let loaded = load_document(vault, &doc, 1.0).unwrap();
    let _ = state.update(Message::Loaded(Ok(loaded)));
    assert!(!state.loading);
    assert!(state.error.is_none());
    state
}

#[test]
fn test_load_document_opens_real_pdf() {
    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "search_3page.pdf");
    let loaded = load_document(&vault, &doc, 1.0).unwrap();
    assert_eq!(loaded.page_count, 3);
    assert_eq!(loaded.first.index, 0);
    assert!(!loaded.first.data.is_empty());
    assert!(loaded.first.width > 0 && loaded.first.height > 0);
}

#[test]
fn test_load_document_rejects_fake_pdf() {
    let (vault, _dir) = make_test_vault_with_dir();
    let tmp = tempfile::tempdir().unwrap();
    let fake = tmp.path().join("fake.pdf");
    std::fs::write(&fake, b"%PDF-1.4 fake content for testing").unwrap();
    let id = vault.import_file(&fake).unwrap();
    let doc = vault
        .list_documents()
        .unwrap()
        .into_iter()
        .find(|d| d.id == id)
        .unwrap();
    assert!(load_document(&vault, &doc, 1.0).is_err());
}

#[test]
fn test_load_document_opens_epub() {
    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "mini.epub");
    assert_eq!(doc.mime_type, "application/epub+zip");
    let loaded = load_document(&vault, &doc, 1.0).unwrap();
    assert!(loaded.page_count > 0);
    assert_eq!(loaded.first.index, 0);
    assert!(!loaded.first.data.is_empty());
    assert!(loaded.first.width > 0 && loaded.first.height > 0);

    let text = loaded.handle.extract_text(0).unwrap();
    assert!(
        text.contains("LibreCrateMiniEpub"),
        "epub text was: {text:?}"
    );

    let non_white = loaded
        .first
        .data
        .chunks(4)
        .filter(|p| **p != [255, 255, 255, 255])
        .count();
    assert!(
        non_white > 0,
        "epub page rendered blank (font source issue?)"
    );
}

#[test]
fn test_load_document_opens_script_epub() {
    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "mini_scripts.epub");
    let loaded = load_document(&vault, &doc, 1.0).unwrap();
    assert!(loaded.page_count > 0);
    assert_eq!(loaded.first.index, 0);
    assert!(!loaded.first.data.is_empty());
    assert!(loaded.first.width > 0 && loaded.first.height > 0);

    let text = loaded.handle.extract_text(0).unwrap();
    assert!(
        text.contains("LibreCrateMiniEpub"),
        "epub text was: {text:?}"
    );
}

#[test]
fn test_load_document_opens_cbz() {
    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "mini.cbz");
    assert_eq!(doc.mime_type, "application/x-cbr");
    let loaded = load_document(&vault, &doc, 1.0).unwrap();
    assert_eq!(loaded.page_count, 2);
    let p0 = render_page(&loaded.handle, 0, target_width(1.0)).unwrap();
    assert!(p0.width > 0 && p0.height > 0 && !p0.data.is_empty());
    let p1 = render_page(&loaded.handle, 1, target_width(1.0)).unwrap();
    assert!(p1.width > 0 && p1.height > 0 && !p1.data.is_empty());
}

#[test]
fn test_load_document_opens_fb2() {
    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "mini.fb2");
    let loaded = load_document(&vault, &doc, 1.0).unwrap();
    assert!(loaded.page_count > 0);
    let text = loaded.handle.extract_text(0).unwrap();
    assert!(
        text.contains("LibreCrateMiniEpub"),
        "fb2 text was: {text:?}"
    );
}

#[test]
fn test_state_loads_and_renders_all_pages() {
    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "search_3page.pdf");
    let mut state = loaded_state(&vault, doc);

    assert_eq!(state.page_count, 3);
    assert_eq!(state.pages.len(), 1);
    // First page is rendered once at the actual display width.
    assert!(state.heights[0].is_some());
    assert_eq!(state.page_widths[&0], target_width(state.zoom));
    assert_eq!(state.render_limit, 3);

    let handle = state.handle.clone().unwrap();
    let width = target_width(state.zoom);
    for i in 0..state.page_count {
        let page = render_page(&handle, i, width).unwrap();
        let _ = state.update(Message::PageRendered(Ok(page)));
    }
    assert_eq!(state.pages.len(), 3);
    assert!(state.heights.iter().all(|h| h.is_some()));
}

#[test]
fn test_page_offset_math() {
    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "search_3page.pdf");
    let mut state = loaded_state(&vault, doc);
    let handle = state.handle.clone().unwrap();
    let width = target_width(state.zoom);
    for i in 0..state.page_count {
        let page = render_page(&handle, i, width).unwrap();
        let _ = state.update(Message::PageRendered(Ok(page)));
    }

    assert_eq!(state.page_at_y(0.0), 0);
    assert_eq!(state.exact_offset_of(0), PAD_TOP);
    let h0 = state.heights[0].unwrap();
    let y1 = state.exact_offset_of(1);
    assert!((y1 - (PAD_TOP + h0 + PAGE_GAP)).abs() < 0.5);
    assert_eq!(state.page_at_y(y1), 1);
}

#[test]
fn test_zoom_clears_and_rerenders_at_new_width() {
    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "search_3page.pdf");
    let mut state = loaded_state(&vault, doc);
    assert_eq!(state.zoom, 1.0);

    let handle = state.handle.clone().unwrap();
    let width = target_width(state.zoom);
    for i in 0..state.page_count {
        let page = render_page(&handle, i, width).unwrap();
        let _ = state.update(Message::PageRendered(Ok(page)));
    }
    let h0 = state.heights[0].unwrap();

    let _ = state.update(Message::ZoomOut);
    assert!((state.zoom - 0.75).abs() < 1e-5);
    // Old images stay visible (stretched) until the visible pages re-render.
    assert!(!state.pages.is_empty());
    assert!(state
        .page_widths
        .values()
        .all(|width| *width != target_width(state.zoom)));
    assert!(state.heights.iter().all(|h| h.is_some()));
    assert!((state.heights[0].unwrap() - h0 * 0.75).abs() < 0.5);
    assert_eq!(state.pending_jump, None);

    let page = render_page(&handle, 0, target_width(state.zoom)).unwrap();
    let _ = state.update(Message::PageRendered(Ok(page)));
    assert!(state.pages.contains_key(&0));
    assert!(state.heights[0].is_some());

    let _ = state.update(Message::ResetZoom);
    assert_eq!(state.zoom, 1.0);
    assert!(state.heights.iter().all(|h| h.is_some()));
    assert!((state.heights[0].unwrap() - h0).abs() < 0.5);
}

#[test]
fn test_zoom_center_target_keeps_center_fixed() {
    let anchor_exact = 100.0;
    let offset_within_anchor = 250.0;
    let ratio = 2.0;
    let visible = 600.0;
    let center_old = anchor_exact + offset_within_anchor;
    let target = zoom_center_target(anchor_exact, offset_within_anchor, ratio, visible);
    let center_new = target + visible / 2.0;
    assert!((center_new - (anchor_exact + offset_within_anchor * ratio)).abs() < 1e-4);
    assert_eq!(center_old, 350.0);
    assert!((target - 300.0).abs() < 1e-4);

    let shrink = zoom_center_target(100.0, 250.0, 0.5, 600.0);
    assert!((shrink + 75.0).abs() < 1e-4);
    let center_shrink = shrink + 600.0 / 2.0;
    assert!((center_shrink - (100.0 + 250.0 * 0.5)).abs() < 1e-4);
}

#[test]
fn test_zoom_preserves_vertical_anchor() {
    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "search_3page.pdf");
    let mut state = loaded_state(&vault, doc);
    let handle = state.handle.clone().unwrap();
    let width = target_width(state.zoom);
    for i in 0..state.page_count {
        let page = render_page(&handle, i, width).unwrap();
        let _ = state.update(Message::PageRendered(Ok(page)));
    }

    let y2 = state.exact_offset_of(2);
    let _ = state.update(Message::ViewportChanged(y2, 600.0));
    assert_eq!(state.current_page, 2);
    assert_eq!(state.page_at_y(y2 + 300.0), 2);

    let center_old = y2 + 300.0;
    let anchor = state.page_at_y(center_old);
    let offset_within_anchor = center_old - state.exact_offset_of(anchor);
    assert_eq!(anchor, 2);
    assert!(offset_within_anchor > 0.0 && offset_within_anchor < 600.0);

    let heights_before: Vec<f32> = state.heights.iter().map(|h| h.unwrap()).collect();
    let _ = state.update(Message::ZoomOut);
    let ratio = state.zoom / 1.0;
    assert!((ratio - 0.75).abs() < 1e-5);
    // Old images stay visible until the visible pages re-render.
    assert!(!state.pages.is_empty());
    assert!(state
        .page_widths
        .values()
        .all(|width| *width != target_width(state.zoom)));
    assert!(state.heights.iter().all(|h| h.is_some()));
    assert_eq!(state.pending_jump, None);
    for (before, after) in heights_before.iter().zip(state.heights.iter()) {
        let after = after.unwrap();
        assert!(
            (after - before * ratio).abs() < 0.5,
            "heights should scale with zoom"
        );
    }
    let new_exact = state.exact_offset_of(anchor);
    let target = zoom_center_target(new_exact, offset_within_anchor, ratio, 600.0);
    let new_center = target + 600.0 / 2.0;
    assert!(
        (new_center - (new_exact + offset_within_anchor * ratio)).abs() < 1e-4,
        "viewport center must stay on the same content point"
    );
}

#[test]
fn test_sparse_heights_are_estimated() {
    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "search_3page.pdf");
    let mut state = loaded_state(&vault, doc);
    let handle = state.handle.clone().unwrap();
    let width = target_width(state.zoom);
    for i in 0..state.page_count {
        let page = render_page(&handle, i, width).unwrap();
        let _ = state.update(Message::PageRendered(Ok(page)));
    }

    let _h1 = state.heights[1].unwrap();
    state.heights[1] = None;

    let avg = (state.heights[0].unwrap() + state.heights[2].unwrap()) / 2.0;
    assert!((state.avg_page_height() - avg).abs() < 0.5);

    let y2 = state.exact_offset_of(2);
    let expected_y2 = PAD_TOP + state.heights[0].unwrap() + PAGE_GAP + avg + PAGE_GAP;
    assert!(
        (y2 - expected_y2).abs() < 0.5,
        "gap height must be estimated, not zero"
    );

    let y1_mid = PAD_TOP + state.heights[0].unwrap() + PAGE_GAP + avg * 0.5;
    assert_eq!(
        state.page_at_y(y1_mid),
        1,
        "page_at_y must locate pages across gaps"
    );
    assert_eq!(state.page_at_y(y2), 2);
    assert_eq!(state.page_at_y(0.0), 0);

    let _ = state.pages_view();
}

#[test]
fn test_zoom_with_sparse_heights_keeps_viewport_center() {
    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "search_3page.pdf");
    let mut state = loaded_state(&vault, doc);
    let handle = state.handle.clone().unwrap();
    let width = target_width(state.zoom);
    for i in 0..state.page_count {
        let page = render_page(&handle, i, width).unwrap();
        let _ = state.update(Message::PageRendered(Ok(page)));
    }

    state.heights[1] = None;
    let y2 = state.exact_offset_of(2);
    let _ = state.update(Message::ViewportChanged(y2, 600.0));
    assert_eq!(
        state.current_page, 2,
        "current page must be found across gaps"
    );

    let center_old = y2 + 300.0;
    let anchor = state.page_at_y(center_old);
    let offset_within_anchor = center_old - state.exact_offset_of(anchor);
    assert_eq!(anchor, 2);

    let heights_before: Vec<f32> = state
        .heights
        .iter()
        .enumerate()
        .filter(|(i, h)| *i != 1 && h.is_some())
        .map(|(_, h)| h.unwrap())
        .collect();
    let _ = state.update(Message::ZoomOut);
    let ratio = state.zoom / 1.0;
    assert!((ratio - 0.75).abs() < 1e-5);
    // Old images stay visible until the visible pages re-render.
    assert!(!state.pages.is_empty());
    assert!(state
        .page_widths
        .values()
        .all(|width| *width != target_width(state.zoom)));
    assert!(state.heights[0].is_some() && state.heights[1].is_none() && state.heights[2].is_some());
    assert_eq!(state.pending_jump, None);
    assert!((state.heights[0].unwrap() - heights_before[0] * ratio).abs() < 0.5);
    assert!((state.heights[2].unwrap() - heights_before[1] * ratio).abs() < 0.5);

    let new_exact = state.exact_offset_of(anchor);
    let target = zoom_center_target(new_exact, offset_within_anchor, ratio, 600.0);
    let new_center = target + 600.0 / 2.0;
    assert!(
        (new_center - (new_exact + offset_within_anchor * ratio)).abs() < 1e-4,
        "zoom must keep viewport center fixed even with sparse heights"
    );
}

#[test]
fn test_search_finds_real_text_and_wraps() {
    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "search_3page.pdf");
    let mut state = loaded_state(&vault, doc);

    let handle = state.handle.clone().unwrap();
    let t0 = handle.extract_text(0).unwrap().to_lowercase();
    let t1 = handle.extract_text(1).unwrap().to_lowercase();
    let t2 = handle.extract_text(2).unwrap().to_lowercase();
    assert!(t0.contains("page 1"), "page 1 text was: {t0:?}");
    assert!(t1.contains("page 2"), "page 2 text was: {t1:?}");
    assert!(t2.contains("page 3"), "page 3 text was: {t2:?}");

    let _ = state.update(Message::SearchDone(Ok(SearchData {
        pages: vec![0, 2],
        ..Default::default()
    })));
    assert_eq!(state.search_results, vec![0, 2]);
    assert_eq!(state.search_index, 0);
    assert!(state.search_status.is_none());
    assert!(state.search_results_open);

    let _ = state.update(Message::JumpToSearchResult(1));
    assert_eq!(state.search_index, 1);

    let _ = state.update(Message::SearchNext);
    assert_eq!(state.search_index, 0);
    let _ = state.update(Message::SearchNext);
    assert_eq!(state.search_index, 1);
    let _ = state.update(Message::SearchPrev);
    assert_eq!(state.search_index, 0);
}

#[test]
fn test_search_no_matches() {
    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "search_3page.pdf");
    let mut state = loaded_state(&vault, doc);
    let _ = state.update(Message::SearchDone(Ok(SearchData::default())));
    assert!(state.search_results.is_empty());
    assert!(!state.search_results_open);
    assert_eq!(state.search_status, Some("No matches".to_string()));
}

#[test]
fn test_toggle_reading_mode_saves_and_restores_panels() {
    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "search_3page.pdf");
    let mut state = loaded_state(&vault, doc);
    state.thumbnails_open = true;
    state.search_results_open = true;
    state.last_scroll_y = 123.0;

    let task = state.toggle_reading_mode();
    assert!(state.is_reading_mode());
    assert!(state.reading_controls_visible());
    assert!(!state.outline_open);
    assert!(!state.thumbnails_open);
    assert!(!state.search_results_open);
    // Includes scroll-position restore and viewport-size refresh.
    assert!(task.units() > 0);

    let _ = state.toggle_reading_mode();
    assert!(!state.is_reading_mode());
    assert!(!state.reading_controls_visible());
    assert!(state.outline_open);
    assert!(state.thumbnails_open);
    assert!(state.search_results_open);
}

#[test]
fn test_reading_controls_auto_hide_and_reappear() {
    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "search_3page.pdf");
    let mut state = loaded_state(&vault, doc);

    let _ = state.toggle_reading_mode();
    assert!(state.reading_controls_visible());

    // Still inside the timeout: controls remain visible.
    let _ = state.update(Message::ReadingInactivityTick);
    assert!(state.reading_controls_visible());

    state.last_activity = std::time::Instant::now()
        - READING_CONTROLS_TIMEOUT
        - std::time::Duration::from_millis(100);
    let _ = state.update(Message::ReadingInactivityTick);
    assert!(!state.reading_controls_visible());

    let _ = state.update(Message::ReadingActivity);
    assert!(state.reading_controls_visible());
}

#[test]
fn test_reading_view_hides_chrome_and_shows_hud() {
    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "search_3page.pdf");
    let mut state = loaded_state(&vault, doc);

    let _ = state.toggle_reading_mode();
    {
        let mut ui = iced_test::simulator(state.view());
        assert!(ui.find("Exit fullscreen").is_ok());
        assert!(ui.find("Page 1/3").is_ok());
        assert!(ui.find("Open externally").is_err());
        assert!(ui.find("←").is_err());
        assert!(ui.find("Contents").is_err());
    }

    state.reading_controls_visible = false;
    {
        let mut ui = iced_test::simulator(state.view());
        assert!(ui.find("Exit fullscreen").is_err());
    }

    {
        let _ = state.toggle_reading_mode();
    }
    {
        let mut ui = iced_test::simulator(state.view());
        assert!(ui.find("Open externally").is_ok());
        assert!(ui.find("←").is_ok());
        assert!(ui.find("Exit fullscreen").is_err());
    }
}

#[test]
fn test_view_toolbar_when_loaded() {
    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "search_3page.pdf");
    let state = loaded_state(&vault, doc);
    let mut ui = iced_test::simulator(state.view());
    assert!(ui.find("Open externally").is_ok());
    assert!(ui.find("Reset").is_ok());
    assert!(ui.find("Search in this document…").is_ok());
    let subtitle = subtitle_for(&state.doc, state.page_count);
    assert!(ui.find(subtitle.as_str()).is_ok());
    assert!(ui.find("100%").is_ok());
    assert!(ui.find("←").is_ok());
    assert!(ui.find("Back").is_ok());
}

#[test]
fn test_view_loading_and_error_states() {
    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "search_3page.pdf");
    let (state, _task) = State::new(doc.clone(), vault.clone(), None);
    let mut ui = iced_test::simulator(state.view());
    assert!(ui.find("Opening document…").is_ok());

    let (mut state, _task) = State::new(doc, vault.clone(), None);
    state.loading = false;
    state.error = Some("boom".into());
    let mut ui = iced_test::simulator(state.view());
    assert!(ui.find("boom").is_ok());
}

#[test]
fn test_position_round_trip_via_db_and_restore() {
    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "search_3page.pdf");
    let mut state = loaded_state(&vault, doc.clone());
    let handle = state.handle.clone().unwrap();
    let width = target_width(state.zoom);
    for i in 0..state.page_count {
        let page = render_page(&handle, i, width).unwrap();
        let _ = state.update(Message::PageRendered(Ok(page)));
    }

    let _ = state.update(Message::ZoomIn);
    assert!((state.zoom - 1.25).abs() < 1e-5);
    let handle = state.handle.clone().unwrap();
    let width = target_width(state.zoom);
    for i in 0..state.page_count {
        let page = render_page(&handle, i, width).unwrap();
        let _ = state.update(Message::PageRendered(Ok(page)));
    }

    let y2 = state.exact_offset_of(2);
    let _ = state.update(Message::ViewportChanged(y2, 600.0));
    assert_eq!(state.current_page, 2);

    let cached = state.leaving().unwrap();
    assert_eq!(cached.current_page, 2);
    assert!((cached.zoom - 1.25).abs() < 1e-5);

    let fresh_doc = vault
        .list_documents()
        .unwrap()
        .into_iter()
        .find(|d| d.id == doc.id)
        .unwrap();
    assert_eq!(fresh_doc.current_page, 2);
    let pos = fresh_doc.reading_position.as_deref().unwrap();
    assert!(pos.contains("\"page\":2"), "position was: {pos}");

    let (state2, _task) = State::new(fresh_doc, vault.clone(), None);
    assert!((state2.zoom - 1.25).abs() < 1e-5);
    let restore = state2.restore.expect("restore target set");
    assert_eq!(restore.page, 2);
    assert_eq!(restore.offset_within_page, 0.0);
}

#[test]
fn test_toggle_contents_keeps_scroll_position() {
    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "search_3page.pdf");
    let mut state = loaded_state(&vault, doc);
    assert!(state.outline_open); // PDF opens contents by default

    let y1 = state.exact_offset_of(1) + 42.0;
    let _ = state.update(Message::ViewportChanged(y1, 600.0));
    let before = state.last_scroll_y;
    assert!(before > 0.0);

    // Close contents panel — position should not change.
    let _ = state.update(Message::ToggleOutline);
    assert!(!state.outline_open);
    assert!((state.last_scroll_y - before).abs() < 1e-3);

    // Open contents panel again — position should still not change.
    let _ = state.update(Message::ToggleOutline);
    assert!(state.outline_open);
    assert!((state.last_scroll_y - before).abs() < 1e-3);
}

#[test]
fn test_search_clear_resets_viewer_search_state() {
    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "search_3page.pdf");
    let mut state = loaded_state(&vault, doc);
    let _ = state.update(Message::SearchChanged("Alpha".into()));
    let _ = state.update(Message::SearchSubmit);
    // Simulate search results being present.
    state.search_results = vec![0, 1];
    state.search_snippets.insert(0, "Alpha".into());
    state.search_highlights.insert(0, vec![]);
    state.search_results_open = true;
    state.search_status = Some("No matches".into());
    state.search_index = 1;

    let _ = state.update(Message::SearchClear);

    assert!(state.search_query.is_empty());
    assert!(state.search_results.is_empty());
    assert!(state.search_snippets.is_empty());
    assert!(state.search_highlights.is_empty());
    assert!(!state.search_results_open);
    assert!(state.search_status.is_none());
    assert_eq!(state.search_index, 0);
}

#[test]
fn test_cached_reopen_keeps_position() {
    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "search_3page.pdf");
    let mut state = loaded_state(&vault, doc.clone());
    let handle = state.handle.clone().unwrap();
    let width = target_width(state.zoom);
    for i in 0..state.page_count {
        let page = render_page(&handle, i, width).unwrap();
        let _ = state.update(Message::PageRendered(Ok(page)));
    }

    let y2 = state.exact_offset_of(2);
    let _ = state.update(Message::ViewportChanged(y2, 600.0));
    let cached = state.leaving().unwrap();

    let (state2, _task) = State::from_cached(doc, vault, cached);
    assert!(!state2.loading);
    assert!(state2.handle.is_some());
    assert!(state2.error.is_none());
    assert_eq!(state2.page_count, 3);
    assert_eq!(state2.current_page, 2);
    assert_eq!(state2.restore, None);
    assert_eq!(state2.zoom, 1.0);
    assert!(state2.heights.iter().all(|h| h.is_some()));
    assert_eq!(
        state2.pending_jump,
        Some(JumpTarget {
            page: 2,
            offset_within_page: 0.0,
        })
    );
}

#[test]
fn test_iced_runtime_applies_zoom_in_offset() {
    use iced_test::core::renderer::Headless;
    use iced_test::core::widget::operation;
    use iced_test::core::{mouse, renderer, window, Event, Size};
    use iced_test::runtime::user_interface;
    use iced_test::runtime::UserInterface;

    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "search_3page.pdf");
    let mut state = loaded_state(&vault, doc);

    let handle = state.handle.clone().unwrap();
    let width = target_width(state.zoom);
    for i in 0..state.page_count {
        let page = render_page(&handle, i, width).unwrap();
        let _ = state.update(Message::PageRendered(Ok(page)));
    }
    assert!(state.heights.iter().all(|h| h.is_some()));

    let size = Size::new(800.0, 600.0);
    let mut renderer = iced_test::futures::futures::executor::block_on(
        iced_test::renderer::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.0), None),
    )
    .expect("renderer");

    let y2 = state.exact_offset_of(2);
    let _ = state.update(Message::ViewportChanged(y2, 600.0));
    assert_eq!(state.viewport_y, y2);
    assert_eq!(state.viewport_visible, 600.0);

    let center = state.viewport_y + state.viewport_visible / 2.0;
    let anchor = state.page_at_y(center);
    let offset_old = (center - state.exact_offset_of(anchor)).max(0.0);
    assert_eq!(anchor, 2);
    assert!(offset_old > 0.0);

    let ui = UserInterface::build(
        state.view(),
        size,
        user_interface::Cache::default(),
        &mut renderer,
    );
    let cache = ui.into_cache();

    let task = state.update(Message::ZoomIn);
    assert!((state.zoom - 1.25).abs() < 1e-5);
    let ratio = state.zoom / 1.0;
    let target = zoom_center_target(
        state.exact_offset_of(anchor),
        offset_old,
        ratio,
        state.viewport_visible,
    );
    drop(task);

    let content_after = PAD_TOP * state.zoom
        + state.heights.iter().flatten().sum::<f32>()
        + PAGE_GAP * state.zoom * (state.page_count as f32 - 1.0)
        + PAD_BOTTOM * state.zoom;
    let max_scroll_after = content_after - 600.0;
    assert!(
        target <= max_scroll_after,
        "target {target} exceeds max scroll {max_scroll_after}"
    );

    let mut ui2 = UserInterface::build(state.view(), size, cache, &mut renderer);
    let mut op = operation::scrollable::scroll_to::<()>(
        state.scroll_id.clone(),
        scrollable::AbsoluteOffset {
            x: None,
            y: Some(target),
        },
    );
    ui2.operate(&renderer, &mut op);

    let mut messages: Vec<Message> = Vec::new();
    ui2.update(
        &[Event::Window(window::Event::RedrawRequested(
            iced_test::core::time::Instant::now(),
        ))],
        mouse::Cursor::Unavailable,
        &mut renderer,
        &mut iced_test::core::clipboard::Null,
        &mut messages,
    );
    ui2.draw(
        &mut renderer,
        &iced::Theme::Dark,
        &renderer::Style {
            text_color: iced::Color::BLACK,
        },
        mouse::Cursor::Unavailable,
    );

    let applied = messages
        .iter()
        .find_map(|m| match m {
            Message::ViewportChanged(y, _) => Some(*y),
            _ => None,
        })
        .expect("viewport message emitted after zoom scroll_to");
    assert!(
        (applied - target).abs() < 1.0,
        "iced applied scroll offset {applied}, expected {target}; drift {}",
        applied - target
    );
}

#[test]
fn test_iced_runtime_scroll_then_zoom_sequence_keeps_center() {
    use iced_test::core::renderer::Headless;
    use iced_test::core::widget::operation;
    use iced_test::core::{mouse, renderer, window, Event, Size};
    use iced_test::runtime::user_interface;
    use iced_test::runtime::UserInterface;

    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "search_3page.pdf");
    let mut state = loaded_state(&vault, doc);

    let mut renderer = iced_test::futures::futures::executor::block_on(
        iced_test::renderer::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.0), None),
    )
    .expect("renderer");
    let size = Size::new(800.0, 600.0);
    let mut cache = user_interface::Cache::default();

    fn render_all(state: &mut State) {
        let handle = state.handle.clone().unwrap();
        let width = target_width(state.zoom);
        for i in 0..state.page_count {
            let page = render_page(&handle, i, width).unwrap();
            let _ = state.update(Message::PageRendered(Ok(page)));
        }
    }

    fn drive(
        state: &mut State,
        renderer: &mut iced_test::renderer::Renderer,
        size: Size,
        cache: user_interface::Cache,
        target: Option<f32>,
    ) -> (f32, f32, user_interface::Cache) {
        let mut ui = UserInterface::build(state.view(), size, cache, renderer);
        if let Some(y) = target {
            let mut op = operation::scrollable::scroll_to::<()>(
                state.scroll_id.clone(),
                scrollable::AbsoluteOffset {
                    x: None,
                    y: Some(y),
                },
            );
            ui.operate(renderer, &mut op);
        }
        let mut msgs: Vec<Message> = Vec::new();
        ui.update(
            &[Event::Window(window::Event::RedrawRequested(
                iced_test::core::time::Instant::now(),
            ))],
            mouse::Cursor::Unavailable,
            renderer,
            &mut iced_test::core::clipboard::Null,
            &mut msgs,
        );
        ui.draw(
            renderer,
            &iced::Theme::Dark,
            &renderer::Style {
                text_color: iced::Color::BLACK,
            },
            mouse::Cursor::Unavailable,
        );
        let cache = ui.into_cache();
        let (mut applied, mut visible) = (0.0f32, 0.0f32);
        for m in msgs {
            if let Message::ViewportChanged(y, v) = m {
                applied = y;
                visible = v;
            }
        }
        let _ = state.update(Message::ViewportChanged(applied, visible));
        (applied, visible, cache)
    }

    render_all(&mut state);
    let y2 = state.exact_offset_of(2);
    let (_, _, cache_kept) = drive(&mut state, &mut renderer, size, cache, Some(y2));
    cache = cache_kept;
    assert!(
        (state.viewport_y - y2).abs() < 1.0,
        "real scroll must land at page 2: viewport_y {} vs {y2}",
        state.viewport_y
    );

    let seq = [3usize, 4, 5, 2, 0];
    let mut prev_zoom = state.zoom;
    for idx in seq {
        let target_zoom = ZOOM_STEPS[idx];
        let ratio = target_zoom / prev_zoom;
        let center_before = state.viewport_y + state.viewport_visible / 2.0;
        let anchor = state.page_at_y(center_before);
        let offset_old = (center_before - state.exact_offset_of(anchor)).max(0.0);

        let task = state.set_zoom(idx);
        drop(task);
        assert!((state.zoom - target_zoom).abs() < 1e-5);

        let target = zoom_center_target(
            state.exact_offset_of(anchor),
            offset_old,
            ratio,
            state.viewport_visible,
        );
        render_all(&mut state);

        let (applied, visible, cache_kept) =
            drive(&mut state, &mut renderer, size, cache, Some(target));
        cache = cache_kept;
        let expected_center = center_before * ratio;
        let actual_center = applied + visible / 2.0;
        assert!(
            (actual_center - expected_center).abs() < 1.5,
            "zoom {target_zoom}: center drifted by {} (expected {expected_center}, actual {actual_center}, anchor {anchor}, offset_old {offset_old}, applied {applied})",
            actual_center - expected_center
        );
        prev_zoom = target_zoom;
    }
}

#[test]
fn test_scroll_target_clamps_and_guards() {
    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "search_3page.pdf");
    let mut state = loaded_state(&vault, doc);

    assert_eq!(state.scroll_target(100.0), None, "no viewport yet");

    let handle = state.handle.clone().unwrap();
    for i in 0..state.page_count {
        let page = render_page(&handle, i, target_width(state.zoom)).unwrap();
        let _ = state.update(Message::PageRendered(Ok(page)));
    }
    let _ = state.update(Message::ViewportChanged(100.0, 600.0));

    assert_eq!(state.scroll_target(150.0), Some(150.0));
    assert_eq!(state.scroll_target(-1000.0), Some(0.0));
    let max = (state.content_height() - 600.0).max(0.0);
    assert_eq!(state.scroll_target(f32::MAX), Some(max));
    assert_eq!(state.scroll_target(max + 500.0), Some(max));
}

#[test]
fn test_iced_runtime_scroll_keys_scroll_document() {
    use iced_test::core::renderer::Headless;
    use iced_test::core::widget::operation;
    use iced_test::core::{mouse, renderer, window, Event, Size};
    use iced_test::runtime::user_interface;
    use iced_test::runtime::UserInterface;

    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "search_3page.pdf");
    let mut state = loaded_state(&vault, doc);

    let mut renderer = iced_test::futures::futures::executor::block_on(
        iced_test::renderer::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.0), None),
    )
    .expect("renderer");
    let size = Size::new(800.0, 600.0);
    let mut cache = user_interface::Cache::default();

    fn render_all(state: &mut State) {
        let handle = state.handle.clone().unwrap();
        let width = target_width(state.zoom);
        for i in 0..state.page_count {
            let page = render_page(&handle, i, width).unwrap();
            let _ = state.update(Message::PageRendered(Ok(page)));
        }
    }

    fn drive(
        state: &mut State,
        renderer: &mut iced_test::renderer::Renderer,
        size: Size,
        cache: user_interface::Cache,
        target: Option<f32>,
    ) -> (f32, f32, user_interface::Cache) {
        let mut ui = UserInterface::build(state.view(), size, cache, renderer);
        if let Some(y) = target {
            let mut op = operation::scrollable::scroll_to::<()>(
                state.scroll_id.clone(),
                scrollable::AbsoluteOffset {
                    x: None,
                    y: Some(y),
                },
            );
            ui.operate(renderer, &mut op);
        }
        let mut msgs: Vec<Message> = Vec::new();
        ui.update(
            &[Event::Window(window::Event::RedrawRequested(
                iced_test::core::time::Instant::now(),
            ))],
            mouse::Cursor::Unavailable,
            renderer,
            &mut iced_test::core::clipboard::Null,
            &mut msgs,
        );
        ui.draw(
            renderer,
            &iced::Theme::Dark,
            &renderer::Style {
                text_color: iced::Color::BLACK,
            },
            mouse::Cursor::Unavailable,
        );
        let cache = ui.into_cache();
        let (mut applied, mut visible) = (0.0f32, 0.0f32);
        for m in msgs {
            if let Message::ViewportChanged(y, v) = m {
                applied = y;
                visible = v;
            }
        }
        let _ = state.update(Message::ViewportChanged(applied, visible));
        (applied, visible, cache)
    }

    render_all(&mut state);
    let y2 = state.exact_offset_of(2);
    let (_, _, cache_kept) = drive(&mut state, &mut renderer, size, cache, Some(y2));
    cache = cache_kept;
    assert!(state.viewport_visible > 0.0);

    let down = state.scroll_target(state.viewport_y + 50.0).unwrap();
    let _ = state.update(Message::ScrollBy(50.0));
    let (applied, _, cache_kept) = drive(&mut state, &mut renderer, size, cache, Some(down));
    cache = cache_kept;
    assert!(
        (applied - down).abs() < 1.0,
        "arrow down: expected {down}, got {applied}"
    );

    let page_down = state
        .scroll_target(state.viewport_y + state.viewport_visible)
        .unwrap();
    let _ = state.update(Message::ScrollPage(1));
    let (applied, _, cache_kept) = drive(&mut state, &mut renderer, size, cache, Some(page_down));
    cache = cache_kept;
    assert!(
        (applied - page_down).abs() < 1.0,
        "page down: expected {page_down}, got {applied}"
    );
    assert_eq!(state.current_page, state.page_at_y(state.viewport_y));

    let page_up = state
        .scroll_target(state.viewport_y - state.viewport_visible)
        .unwrap();
    let _ = state.update(Message::ScrollPage(-1));
    let (applied, _, _cache_kept) = drive(&mut state, &mut renderer, size, cache, Some(page_up));
    assert!(
        (applied - page_up).abs() < 1.0,
        "page up: expected {page_up}, got {applied}"
    );
}

#[test]
fn diag_height_drift() {
    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "search_3page.pdf");
    let state = loaded_state(&vault, doc);
    let handle = state.handle.clone().unwrap();
    let h100: Vec<f32> = (0..state.page_count)
        .map(|i| render_page(&handle, i, target_width(1.0)).unwrap().height as f32)
        .collect();
    eprintln!("h100 = {h100:?}");
    let scaled: Vec<f32> = h100.iter().map(|h| h * 1.25).collect();
    eprintln!("scaled@1.25 = {scaled:?}");
    let actual: Vec<f32> = (0..state.page_count)
        .map(|i| render_page(&handle, i, target_width(1.25)).unwrap().height as f32)
        .collect();
    eprintln!("actual@1.25 = {actual:?}");
    let deltas: Vec<f32> = actual
        .iter()
        .zip(scaled.iter())
        .map(|(a, s)| a - s)
        .collect();
    eprintln!("delta = {deltas:?}");
    eprintln!("cumulative below page 2 = {}", deltas.iter().sum::<f32>());

    let scaled_out: Vec<f32> = h100.iter().map(|h| h * 0.75).collect();
    let actual_out: Vec<f32> = (0..state.page_count)
        .map(|i| render_page(&handle, i, target_width(0.75)).unwrap().height as f32)
        .collect();
    let deltas_out: Vec<f32> = actual_out
        .iter()
        .zip(scaled_out.iter())
        .map(|(a, s)| a - s)
        .collect();
    eprintln!("delta_out(0.75) = {deltas_out:?}");
}

#[test]
fn test_outline_toggle_and_load() {
    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "search_3page.pdf");
    let mut state = loaded_state(&vault, doc);

    // PDF docs open the outline panel by default.
    assert!(state.outline_open);

    let _ = state.update(Message::OutlineLoaded(Ok(vec![PdfOutlineEntry {
        title: "Chapter 1".into(),
        page: 1,
        depth: 0,
    }])));
    assert_eq!(state.outline.len(), 1);

    let _ = state.update(Message::ToggleOutline);
    assert!(!state.outline_open);
}

#[test]
fn test_outline_open_by_default_for_pdf_and_epub_only() {
    let (vault, _dir) = make_test_vault_with_dir();
    let pdf_doc = import_sample(&vault, "search_3page.pdf");
    let state = loaded_state(&vault, pdf_doc);
    assert!(
        state.outline_open,
        "PDF should open the outline panel by default"
    );

    let epub_doc = import_sample(&vault, "mini.epub");
    let state = loaded_state(&vault, epub_doc);
    assert!(
        state.outline_open,
        "EPUB should open the outline panel by default"
    );

    let fb2_doc = import_sample(&vault, "mini.fb2");
    let state = loaded_state(&vault, fb2_doc);
    assert!(
        !state.outline_open,
        "FB2 should not open the outline panel by default"
    );
}

#[test]
fn test_initial_zoom_applies_before_load_only() {
    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "search_3page.pdf");

    let (mut fresh, _task) = State::new(doc.clone(), vault.clone(), None);
    fresh.set_initial_zoom(1.5);
    assert!((fresh.zoom - 1.5).abs() < f32::EPSILON);

    let mut loaded = loaded_state(&vault, doc);
    let before = loaded.zoom;
    loaded.set_initial_zoom(2.0);
    assert_eq!(loaded.zoom, before);
}

#[test]
fn test_fit_width_and_fit_page_set_zoom() {
    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "search_3page.pdf");
    let mut state = loaded_state(&vault, doc);

    let _ = state.update(Message::ViewportSize(1200.0, 800.0));
    let _ = state.update(Message::FitWidth);
    let expected_width = (1200.0 - 48.0) / 880.0;
    assert!(
        (state.zoom - expected_width).abs() < 0.01,
        "zoom {}",
        state.zoom
    );

    let _ = state.update(Message::FitPage);
    assert!(state.zoom <= expected_width + 0.01);
    assert!(state.zoom > 0.0);
}

#[test]
fn test_thumbnail_batch_renders_and_inserts() {
    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "search_3page.pdf");
    let mut state = loaded_state(&vault, doc);

    let _ = state.update(Message::ToggleThumbnails);
    assert!(state.thumbnails_open);

    let handle = state.handle.clone().unwrap();
    let rendered = render_thumbnail_batch(&handle, 3);
    assert_eq!(rendered.len(), 3);
    assert!(rendered.iter().all(|(_, data)| !data.is_empty()));

    let _ = state.update(Message::ThumbnailsRendered(rendered));
    assert_eq!(state.thumbnail_pages.len(), 3);
    assert!(!state.thumbnails_loading);
}

#[test]
fn test_search_document_collects_snippets_and_highlights() {
    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "search_3page.pdf");
    let state = loaded_state(&vault, doc);
    let handle = state.handle.clone().unwrap();

    let data = search_document(&handle, state.page_count, "content");
    assert!(!data.pages.is_empty());
    let page = data.pages[0];
    assert!(data
        .snippets
        .get(&page)
        .unwrap()
        .to_lowercase()
        .contains("content"));
    let rects = data.highlights.get(&page).unwrap();
    assert!(!rects.is_empty());
    for rect in rects {
        assert!(rect.x0 <= rect.x1 && rect.y0 <= rect.y1);
        assert!((0.0..=1.0).contains(&rect.x0) && (0.0..=1.0).contains(&rect.y1));
    }
}

#[test]
fn test_page_input_and_first_last_navigation() {
    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "search_3page.pdf");
    let mut state = loaded_state(&vault, doc);

    let _ = state.update(Message::PageInputChanged("2".into()));
    assert_eq!(state.page_input, "2");
    let _ = state.update(Message::PageInputSubmit);
    assert!(state.page_input.is_empty());

    let _ = state.update(Message::PageInputChanged("not a page".into()));
    let _ = state.update(Message::PageInputSubmit);
    assert!(state.page_input.is_empty());

    state.render_limit = 1;
    let _ = state.update(Message::JumpToLastPage);
    assert_eq!(state.render_limit, state.page_count);
    let _ = state.update(Message::JumpToFirstPage);
}

#[test]
fn test_persist_now_writes_position_to_db() {
    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "search_3page.pdf");
    let mut state = loaded_state(&vault, doc.clone());

    state.current_page = 2;
    state.last_scroll_y = state.exact_offset_of(2) + 12.0;
    state.persist_now();

    let stored = vault.db.get_document(doc.id.clone()).unwrap().unwrap();
    assert_eq!(stored.current_page, 2);
    let position: serde_json::Value =
        serde_json::from_str(stored.reading_position.as_deref().unwrap()).unwrap();
    assert_eq!(position["page"], 2);
    assert!(position["offsetY"].as_f64().unwrap() >= 0.0);
}

#[test]
fn test_saved_position_is_restored() {
    let (vault, _dir) = make_test_vault_with_dir();
    let mut doc = import_sample(&vault, "search_3page.pdf");
    doc.current_page = 2;
    doc.reading_position = Some(r#"{"page":2,"offsetY":10.0,"zoom":1.25}"#.into());

    let (state, _task) = State::new(doc, vault, None);
    assert!(state.has_saved_position());
    let restore = state.restore.as_ref().unwrap();
    assert_eq!(restore.page, 2);
    assert!((restore.offset_within_page - 10.0).abs() < f32::EPSILON);
}

#[test]
fn test_visible_page_window_limits_rendered_pages() {
    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "search_3page.pdf");
    let mut state = loaded_state(&vault, doc);
    state.page_count = 100;
    state.heights = vec![Some(100.0); 100];
    state.viewport_y = 0.0;
    state.viewport_visible = 250.0;

    let (start, end, top, bottom) = state.visible_page_window();
    assert_eq!(start, 0);
    assert_eq!(end, 6);
    assert_eq!(top, 0.0);
    assert!(bottom > 0.0);

    state.viewport_y = state.exact_offset_of(50);
    let (start, end, top, _bottom) = state.visible_page_window();
    assert_eq!(start, 47);
    assert_eq!(end, 56);
    assert!(top > 0.0);

    state.viewport_y = state.exact_offset_of(99);
    let (_, end, _, _) = state.visible_page_window();
    assert_eq!(end, 100);
}

#[test]
fn test_cached_offsets_match_page_positions() {
    let (vault, _dir) = make_test_vault_with_dir();
    let doc = import_sample(&vault, "search_3page.pdf");
    let mut state = loaded_state(&vault, doc);
    state.page_count = 50;
    state.heights = vec![Some(120.0); 50];

    for page in [0usize, 1, 10, 25, 49] {
        let offset = state.exact_offset_of(page);
        assert_eq!(state.page_at_y(offset), page, "offset {offset}");
        assert_eq!(state.page_at_y(offset + 119.0), page);
    }
    assert!(state.content_height() > state.exact_offset_of(49));

    // Changing a height invalidates the cache.
    state.heights[10] = Some(500.0);
    state.mark_geometry_dirty();
    assert!(state.exact_offset_of(11) > state.exact_offset_of(10) + 500.0);
}
