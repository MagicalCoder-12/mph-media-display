use mph_core::*;
use std::fs;
use std::path::PathBuf;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mph_core_test_{}_{}", name, uuid::Uuid::new_v4()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn cleanup_keeps_one_website_song_per_complete_lyric() {
    let mut first = Song::new("First", "Same complete lyrics");
    first.source_id = Some("a".into());
    let mut duplicate = Song::new("Duplicate", "Same complete lyrics!");
    duplicate.source_id = Some("b".into());
    let mut missing = Song::new("Missing", "Other lyrics");
    missing.source_id = Some("missing".into());
    let local_only = Song::new("Local", "Local lyrics");
    let mut songs = vec![first, duplicate, missing, local_only];
    let remote = vec![
        ApiSong {
            id: "a".into(),
            ..Default::default()
        },
        ApiSong {
            id: "b".into(),
            ..Default::default()
        },
    ];
    assert_eq!(mph_core::sync::prune_local_songs(&mut songs, &remote), 3);
    assert_eq!(songs[0].title, "First");
    assert_eq!(songs[0].lyrics, "Same complete lyrics");
}

#[test]
fn media_duplicates_are_detected_by_content() {
    let (store, root) = test_store("duplicate_media");
    let first = root.join("first.jpg");
    let second = root.join("renamed.jpg");
    fs::write(&first, b"image bytes").unwrap();
    fs::write(&second, b"image bytes").unwrap();
    store.import_background(&first, "Image").unwrap();
    assert!(store.import_background(&second, "Image").is_err());
    fs::write(&second, b"different image bytes").unwrap();
    assert!(store.import_background(&second, "Image").is_ok());
    fs::remove_dir_all(root).unwrap();
}

fn test_store(name: &str) -> (LocalDataStore, PathBuf) {
    let root = temp_dir(name);
    let paths = StorePaths {
        local_data_dir: root.join("local"),
        app_data_dir: root.join("roaming"),
        assets_base_dir: root.join("app"),
    };
    (LocalDataStore::new(paths), root)
}

// --- Song identity ---

#[test]
fn title_normalization_ignores_case_spacing_punctuation() {
    assert_eq!(normalize_title("  Ye Naamamulo! "), "ye naamamulo");
    assert!(titles_match("Amazing Grace", "amazing   grace?!"));
    assert!(!titles_match("Amazing Grace", "Amazing Grace 2"));
    assert!(!titles_match("", ""));
}

#[test]
fn lyrics_match_only_when_long_enough() {
    let long = "Amazing grace how sweet the sound that saved a wretch like me I once was lost";
    assert!(lyrics_match(long, &format!("  {}  ", long.to_uppercase())));
    assert!(!lyrics_match("short lyric", "short lyric"));
}

#[test]
fn telugu_combining_marks_are_preserved() {
    let a = normalize_title("దేవుడు");
    let b = normalize_title("దేవుడు!");
    assert_eq!(a, b);
    assert_ne!(normalize_title("దేవుడు"), normalize_title("దేవుడి"));
    assert!(!a.is_empty());
}

// --- Bible references ---

#[test]
fn parses_simple_references() {
    let r = parse_reference("John 3:16").unwrap();
    assert_eq!(r.book, "John");
    assert_eq!((r.chapter, r.start, r.end), (3, 16, 16));

    let r = parse_reference("Psalm 23:1-6").unwrap();
    assert_eq!(r.book, "Psalm");
    assert_eq!((r.chapter, r.start, r.end), (23, 1, 6));

    let r = parse_reference("1 John 4 : 7 - 9").unwrap();
    assert_eq!(r.book, "1 John");
    assert_eq!((r.chapter, r.start, r.end), (4, 7, 9));

    let r = parse_reference("Song of Solomon 2:1").unwrap();
    assert_eq!(r.book, "Song of Solomon");

    // Reversed range takes the max, like the C# Math.Max.
    assert_eq!(parse_reference("John 3:16-12").unwrap().end, 16);
}

#[test]
fn rejects_bad_references_without_panicking() {
    for bad in [
        "",
        "Genesis",
        "Genesis ",
        "3:16",
        "John :16",
        "John 3:",
        "John 3:16-",
        "John 3:1-2-3",
        "John three:16",
        "John 3:999999999999999999999",
        "John 999999999999999999999:1",
    ] {
        assert!(parse_reference(bad).is_none(), "should reject {bad:?}");
    }
}

#[test]
fn splits_agenda_titles() {
    assert_eq!(
        parse_agenda_title("Genesis 9:1-10 (Telugu_Bible_BSI)"),
        (
            "Genesis 9:1-10".to_string(),
            Some("Telugu_Bible_BSI".to_string())
        )
    );
    assert_eq!(
        parse_agenda_title("Amazing Grace"),
        ("Amazing Grace".to_string(), None)
    );
    assert_eq!(
        parse_agenda_title("John 3:16 (KJV (old))"),
        ("John 3:16 (KJV (old))".to_string(), None)
    );
}

#[test]
fn resolves_agenda_bible_reference() {
    let kjv = bible_from_verses(
        "KJV",
        &[
            ("Genesis", 9, 1, "And God blessed Noah"),
            ("Genesis", 9, 2, "And the fear of you"),
            ("John", 3, 16, "For God so loved the world"),
        ],
    );
    let bsi = bible_from_verses(
        "Telugu_Bible_BSI",
        &[("Genesis", 9, 1, "మరియు దేవుడు"), ("Genesis", 9, 2, "మీరు")],
    );
    let bibles = vec![kjv, bsi];

    let resolved =
        resolve_agenda_reference(&bibles, "Genesis 9:1-2 (Telugu_Bible_BSI)", None).unwrap();
    assert_eq!(resolved.bible_index, 1);
    assert_eq!(resolved.reference.start, 1);
    assert_eq!(resolved.reference.end, 2);

    // Wrong translation falls back to any translation that has the passage.
    let resolved = resolve_agenda_reference(&bibles, "John 3:16 (Missing)", None).unwrap();
    assert_eq!(resolved.bible_index, 0);

    // The historical crash inputs resolve to None, never a panic.
    assert!(resolve_agenda_reference(&bibles, "Genesis", None).is_none());
    assert!(resolve_agenda_reference(&bibles, "", None).is_none());
    assert!(resolve_agenda_reference(&bibles, "Genesis 9:99", None).is_none());

    let found = verses_in_reference(&bibles[1], &resolved.reference);
    assert!(found.is_empty(), "KJV verse is not in the Telugu bible");
    let verses = verses_in_reference(&bibles[0], &parse_reference("Genesis 9:1-2").unwrap());
    assert_eq!(verses.len(), 2);
    assert_eq!(find_book(&bibles[0], "  genesis "), Some("Genesis"));
}

// --- Slides ---

#[test]
fn builds_slides_from_blank_line_verses() {
    let deck = SlideDeck::from_lyrics(
        "line one\r\nline two\r\n\r\n\r\nverse two line a\nverse two line b\nverse two line c",
        2,
        false,
        None,
    );
    assert_eq!(deck.verse_slide_indexes, vec![0, 1]);
    assert_eq!(deck.slides.len(), 3);
    assert_eq!(deck.slides[0], "line one\r\nline two");
    assert_eq!(deck.slides[1], "verse two line a\r\nverse two line b");
    assert_eq!(deck.slides[2], "verse two line c");
    assert_eq!(deck.slide_label(0), "1   line one\r\nline two");
    assert_eq!(deck.verse_index_of(0), Some(0));
    assert_eq!(deck.verse_index_of(2), Some(1));
    assert_eq!(deck.verse_count(), 2);
    assert_eq!(deck.page_count_of(0), 1);
    assert_eq!(deck.page_count_of(1), 2);
    assert_eq!(deck.slide_for_verse(2), Some(1));
    assert_eq!(deck.slide_for_verse(3), None);
}

#[test]
fn empty_lyrics_get_placeholder() {
    let deck = SlideDeck::from_lyrics("  \n\n  ", 4, false, None);
    assert_eq!(deck.slides, vec![PLACEHOLDER_SLIDE]);
    assert_eq!(deck.verse_slide_indexes, vec![0]);
    assert_eq!(deck.verse_index_of(0), Some(0));
}

#[test]
fn telugu_stanzas_remain_five_verses_when_fitting() {
    let lyrics = "అనాది కాలంలోనే నను ఎరిగిన యేసయ్యా\r\nఆత్మీయుడా నా ఆశ్రయుడా\r\n \r\nఅనాది కాలంలోనే నను ఎరిగిన యేసయ్యా\r\nఆత్మీయుడా నా ఆశ్రయుడా\r\nయేసయ్యా యేసయ్యా\r\n\r\nఏ నీడ లేని నాకు నీవే నీడైనావే\r\nఏ తోడు లేని నాకు నీవే తోడైనావే\r\nనీడైనా తోడైనా\r\nనీవేకదా యేసూ\r\n\r\nఏ దిక్కు లేని నాకు నీవే దిక్కయినావే\r\nఏ మ్రొక్కు లేని నాకు నీవే మ్రొక్కైనావే\r\nదిక్కైనా మ్రొక్కైనా\r\nనీవేకదా యేసూ\r\n\r\nనీ చిత్తం నెరవేర్చుటకు నన్ను చేసియున్నావే\r\nనీ నామం ఘనపరచుటకు నన్ను ఎన్నుకున్నావే\r\nస్తుతి ఐనా శృతి ఐనా\r\nనీకే కదా యేసూ";
    let measure = |s: &str| s.chars().count() as f32 * 100.0;
    let deck = SlideDeck::from_lyrics(lyrics, 2, true, Some(&measure));
    assert_eq!(deck.verse_slide_indexes, vec![0, 1, 2, 3, 4]);
    assert_eq!(deck.slides.len(), 5);
    assert_eq!(deck.slides[2].lines().count(), 4);
    assert!(deck.slides[4].ends_with("నీకే కదా యేసూ"));
    assert_eq!(deck.slide_for_verse(5), Some(4));
}

#[test]
fn verse_navigation_walks_pages_and_verses() {
    let deck = SlideDeck {
        slides: vec!["a".into(), "b".into(), "c".into(), "d".into(), "e".into()],
        verse_slide_indexes: vec![0, 2, 4],
    };
    assert_eq!(deck.next_verse_slide(0), 2);
    assert_eq!(deck.next_verse_slide(1), 2);
    assert_eq!(deck.next_verse_slide(2), 4);
    assert_eq!(deck.next_verse_slide(4), 4);
    assert_eq!(deck.previous_verse_slide(3), 2);
    assert_eq!(deck.previous_verse_slide(2), 0);
    assert_eq!(deck.previous_verse_slide(0), 0);
}

#[test]
fn autofit_wraps_long_lines_by_measured_width() {
    // Synthetic font: every character is 10 units wide. 1080 / 10 = 108 chars.
    let measure = |s: &str| s.chars().count() as f32 * 10.0;
    let long = format!("{} end", "x".repeat(120));
    let wrapped = wrap_lines(&[long], AUTO_FIT_MAX_WIDTH, &measure);
    assert!(wrapped.len() >= 2);
    assert!(wrapped
        .iter()
        .all(|l| measure(l) <= AUTO_FIT_MAX_WIDTH || l.chars().count() == 1));
    // A long token with no spaces is split mid-word, so compare without spacing.
    assert_eq!(
        wrapped.join("").replace(' ', ""),
        format!("{}end", "x".repeat(120))
    );

    let words = "alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu";
    let measure2 = |s: &str| s.chars().count() as f32 * 20.0;
    let wrapped = wrap_lines(&[words.to_string()], 200.0, &measure2);
    assert!(wrapped.len() > 1);
    assert_eq!(wrapped.join(" "), words);
}

#[test]
fn bible_deck_has_one_slide_per_verse() {
    let bible = bible_from_verses(
        "KJV",
        &[
            ("John", 3, 16, "For God so loved"),
            ("John", 3, 17, "For God sent"),
        ],
    );
    let refs: Vec<&BibleVerse> = bible.verses.iter().collect();
    let deck = SlideDeck::from_bible_verses(&bible, &refs);
    assert_eq!(deck.slides.len(), 2);
    assert_eq!(deck.slides[0], "For God so loved\r\n\r\nJohn 3:16 (KJV)");
    assert_eq!(deck.verse_slide_indexes, vec![0, 1]);
}

// --- Render math ---

#[test]
fn aspect_fit_and_cover() {
    let fitted = fit_aspect(IRect::new(0, 0, 1920, 1000), "16:9");
    assert_eq!(fitted, IRect::new(71, 0, 1778, 1000));
    assert_eq!(
        fit_aspect(IRect::new(5, 6, 800, 600), "Current"),
        IRect::new(5, 6, 800, 600)
    );
    assert_eq!(fit_aspect(IRect::new(0, 0, 1280, 720), "bad").height, 720);

    let covered = cover(IRect::new(0, 0, 100, 100), 200, 100);
    assert_eq!(covered, IRect::new(-50, 0, 200, 100));
}

#[test]
fn text_area_and_base_font() {
    let area = text_area(IRect::new(0, 0, 1280, 720));
    assert!((area.rect.x - 102.4).abs() < 0.01);
    assert!((area.rect.y - 86.4).abs() < 0.01);
    assert_eq!(area.rect.width, 1076.0); // 1280 - 1280*16/100 (integer division)
    assert!((area.rect.height - 547.2).abs() < 0.01);
    assert_eq!(base_font_size(1280, 56.0), 56.0);
    assert_eq!(base_font_size(640, 56.0), 28.0);
    assert_eq!(base_font_size(100, 12.0), 1.0);
}

#[test]
fn fit_font_size_binary_search_never_exceeds_start() {
    // Fits when size <= 40.
    assert_eq!(fit_font_size(56.0, |size| size <= 40), 40);
    assert_eq!(fit_font_size(30.0, |size| size <= 40), 30);
    assert_eq!(fit_font_size(56.0, |_| false), 1);
    assert_eq!(fit_font_size(56.0, |size| size <= 7), 7);
    assert_eq!(fit_font_size(12.5, |_| true), 12);
    assert_eq!(fit_font_size(56.0, |_| true), 56);
}

#[test]
fn brightness_overlay_scale() {
    assert_eq!(brightness_overlay(50), None);
    assert_eq!(brightness_overlay(0), Some((255, OverlayColor::Black)));
    assert_eq!(brightness_overlay(100), Some((255, OverlayColor::White)));
    assert_eq!(brightness_overlay(25), Some((128, OverlayColor::Black)));
    assert_eq!(brightness_overlay(75), Some((128, OverlayColor::White)));
    assert_eq!(brightness_overlay(-10), Some((255, OverlayColor::Black)));
    assert_eq!(brightness_overlay(200), Some((255, OverlayColor::White)));
}

#[test]
fn transitions_parse_and_geometry() {
    assert_eq!(parse_transition("None").kind, SlideTransitionKind::None);
    assert_eq!(parse_transition("").kind, SlideTransitionKind::None);
    assert_eq!(
        parse_transition("No animation").kind,
        SlideTransitionKind::None
    );
    let scan = parse_transition("Scan up-left");
    assert_eq!(scan.kind, SlideTransitionKind::Scan);
    assert_eq!(scan.direction, "up-left");
    let discover = parse_transition("Discover down-right");
    assert_eq!(discover.kind, SlideTransitionKind::Discover);
    assert_eq!(discover.direction, "down-right");
    assert_eq!(
        parse_transition("Diamond").kind,
        SlideTransitionKind::Diamond
    );
    assert_eq!(
        parse_transition("Zoom in").kind,
        SlideTransitionKind::ZoomIn
    );
    assert_eq!(
        parse_transition("Zoom out").kind,
        SlideTransitionKind::ZoomOut
    );
    assert_eq!(
        parse_transition("Cross fade").kind,
        SlideTransitionKind::CrossFade
    );
    assert_eq!(parse_transition("Fade").kind, SlideTransitionKind::Fade);

    let area = FRect::new(0.0, 0.0, 100.0, 50.0);
    assert_eq!(
        reveal_rectangle(area, 0.5, "right"),
        FRect::new(0.0, 0.0, 50.0, 25.0)
    );
    assert_eq!(
        reveal_rectangle(area, 0.5, "left"),
        FRect::new(50.0, 0.0, 50.0, 25.0)
    );
    assert_eq!(
        reveal_rectangle(area, 0.5, "up"),
        FRect::new(0.0, 25.0, 50.0, 25.0)
    );
    let diamond = diamond_path(area, 1.0);
    assert_eq!(diamond[0], (50.0, -50.0)); // centre y 25 - radius 75
    assert_eq!(diamond[1], (50.0 + 75.0, 25.0));
}

// --- Ribbon layout ---

#[test]
fn ribbon_groups_fit_one_row_and_wrap_when_narrow() {
    let one_row = layout_ribbon_groups(TEXT_GROUP_WIDTHS, 1280.0 - 24.0, GROUP_HEIGHT);
    assert_eq!(one_row.rows, 1);
    assert_eq!(one_row.height, GROUP_HEIGHT);
    assert_eq!(one_row.placements.len(), TEXT_GROUP_WIDTHS.len());
    assert!(has_separator(&one_row, &one_row.placements[0]));
    assert!(!has_separator(
        &one_row,
        &one_row.placements[TEXT_GROUP_WIDTHS.len() - 1]
    ));

    let narrow = layout_ribbon_groups(TEXT_GROUP_WIDTHS, 760.0, GROUP_HEIGHT);
    assert!(narrow.rows >= 2);
    assert!(narrow.height > GROUP_HEIGHT);
    let first_row_last = narrow
        .placements
        .iter()
        .rfind(|placement| placement.row == 0)
        .unwrap();
    assert!(!has_separator(&narrow, first_row_last));

    // A zero width during a resize must not stack every group.
    let zero = layout_ribbon_groups(TEXT_GROUP_WIDTHS, 0.0, GROUP_HEIGHT);
    assert_eq!(zero.rows, 1);
}

#[test]
fn book_lookup_handles_grouped_and_repeated_books() {
    let bible = bible_from_verses(
        "KJV",
        &[
            ("Genesis", 1, 1, "a"),
            ("Genesis", 1, 2, "b"),
            ("John", 3, 16, "c"),
            ("Genesis", 2, 1, "d"),
        ],
    );
    assert_eq!(find_book(&bible, " genesis "), Some("Genesis"));
    assert_eq!(find_book(&bible, "1 John"), None);
    assert_eq!(find_book(&bible, "John"), Some("John"));
}

// --- Persistence ---

#[test]
fn store_round_trip_and_agenda_sidecar() {
    let (store, root) = test_store("roundtrip");
    let mut data = AppData::default();
    data.songs
        .push(Song::new("Amazing Grace", "Verse one\n\nVerse two"));
    data.songs[0].source_id = Some("mongo-id-1".into());
    data.agenda.push(AgendaItem {
        title: "Genesis 9:1-10 (Telugu_Bible_BSI)".into(),
        ..AgendaItem::default()
    });
    data.bibles.push(bible_from_verses(
        "KJV",
        &[("John", 3, 16, "For God so loved")],
    ));

    store.save(&data).unwrap();
    assert!(store.paths.library_file().exists());
    assert!(!store.paths.local_data_dir.join("app.json").exists());

    let loaded = store.load();
    assert_eq!(loaded.songs.len(), 1);
    assert_eq!(loaded.songs[0].source_id.as_deref(), Some("mongo-id-1"));
    assert_eq!(loaded.agenda.len(), 1);
    assert_eq!(loaded.bibles[0].verses[0].reference(), "John 3:16");

    // Sidecar overrides the agenda embedded in library.json.
    store
        .save_agenda(&[AgendaItem {
            title: "John 3:16".into(),
            ..AgendaItem::default()
        }])
        .unwrap();
    let loaded = store.load();
    assert_eq!(loaded.agenda[0].title, "John 3:16");

    // The JSON written uses the same PascalCase keys as the C# app.
    let text = fs::read_to_string(store.paths.library_file()).unwrap();
    assert!(text.contains("\"Songs\""));
    assert!(text.contains("\"SongLanguage\""));
    assert!(text.contains("\"BackgroundPreferences\""));
    assert!(text.contains("\"UseCloudSync\""));

    fs::remove_dir_all(root).ok();
}

#[test]
fn corrupt_library_loads_as_empty() {
    let (store, root) = test_store("corrupt");
    fs::create_dir_all(&store.paths.local_data_dir).unwrap();
    fs::write(store.paths.library_file(), "{ not json").unwrap();
    let loaded = store.load();
    assert!(loaded.songs.is_empty());
    assert!(loaded.bibles.is_empty());
    fs::remove_dir_all(root).ok();
}

#[test]
fn reads_csharp_style_utf16_escaped_json() {
    let json = r#"{
      "Songs": [{
        "Id": "04f9729b-87c9-4a81-a597-74b5f9dba873",
        "Title": "Song",
        "Subtitle": null,
        "SongLanguage": "Telugu",
        "Lyrics": "line",
        "IsChoirPractice": false,
        "IsChristmasSong": false,
        "SourceId": null,
        "Owner": "app",
        "Tags": ["Church"],
        "CreatedAt": "2026-11-03T20:16:00",
        "UpdatedAt": "2026-11-03T20:16:00"
      }],
      "Agenda": [],
      "Bibles": [],
      "Backgrounds": [],
      "BackgroundPreferences": { "Brightness": 50 },
      "Sync": { "UseCloudSync": true }
    }"#;
    let data: AppData = serde_json::from_str(json).unwrap();
    assert_eq!(data.songs[0].title, "Song");
    assert_eq!(data.background_preferences.aspect_ratio, "16:9");
    assert_eq!(data.background_preferences.transition_duration_ms, 400);
    assert!(data.sync.use_cloud_sync);
}

#[test]
fn sync_config_uses_pascal_case_and_trims() {
    let (store, root) = test_store("syncconfig");
    let json = r#"{ "BaseUrl": "https://example.org/", "DesktopSecret": "  secret  " }"#;
    fs::create_dir_all(&store.paths.local_data_dir).unwrap();
    fs::write(store.paths.sync_config_file(), json).unwrap();
    let config = store.load_sync_config();
    assert_eq!(config.base_url, "https://example.org");
    assert_eq!(config.desktop_secret, "secret");
    fs::remove_dir_all(root).ok();
}

#[test]
fn bible_import_rejects_vpc_and_reads_lowercase_json() {
    let (store, root) = test_store("bible");
    let dir = root.join("in");
    fs::create_dir_all(&dir).unwrap();
    let vpc = dir.join("bible.vpc");
    fs::write(&vpc, "encrypted").unwrap();
    assert!(matches!(
        store.import_bible(&vpc),
        Err(StoreError::InvalidData(_))
    ));

    let json = dir.join("mybible.json");
    fs::write(
        &json,
        r#"{ "name": "  ", "verses": [{ "book": "John", "chapter": 3, "verse": 16, "text": "For God so loved" }] }"#,
    )
    .unwrap();
    let bible = store.import_bible(&json).unwrap();
    assert_eq!(bible.name, "mybible");
    assert_eq!(bible.verses.len(), 1);
    assert_eq!(bible.verses[0].book, "John");
    fs::remove_dir_all(root).ok();
}

#[test]
fn background_import_copies_into_library_folder() {
    let (store, root) = test_store("background");
    let src = root.join("sunset.png");
    fs::write(&src, b"fake png").unwrap();
    let asset = store.import_background(&src, "Image").unwrap();
    assert_eq!(asset.kind, "Image");
    assert_eq!(asset.name, "sunset");
    let dest = PathBuf::from(&asset.file_path);
    assert!(dest.exists());
    assert!(dest.starts_with(store.paths.images_dir()));
    let discovered = store.discover_background_assets();
    assert_eq!(discovered.len(), 1);

    let bad = root.join("song.mp3");
    fs::write(&bad, b"x").unwrap();
    assert!(matches!(
        store.import_background(&bad, "Image"),
        Err(StoreError::InvalidData(_))
    ));
    fs::remove_dir_all(root).ok();
}
#[test]
fn checked_load_and_save_preserve_corrupt_library() {
    use mph_core::{AppData, LocalDataStore, StorePaths};
    let root = std::env::temp_dir().join(format!("mph_corrupt_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&root).unwrap();
    let store = LocalDataStore::new(StorePaths {
        local_data_dir: root.clone(),
        app_data_dir: root.clone(),
        assets_base_dir: root.clone(),
    });
    std::fs::write(store.paths.library_file(), "{broken").unwrap();
    assert!(store.load_checked().is_err());
    assert!(store.save(&AppData::default()).is_err());
    assert_eq!(
        std::fs::read_to_string(store.paths.library_file()).unwrap(),
        "{broken"
    );
    std::fs::remove_dir_all(root).unwrap();
}
