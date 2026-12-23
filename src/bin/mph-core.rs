//! Small validation CLI. `mph-core inspect [local_data_dir]` reads the existing
//! library read-only and prints a summary.

use std::path::PathBuf;

use mph_core::{LocalDataStore, StorePaths};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("inspect") => inspect(args.get(2)),
        Some("check-updates") => match mph_core::update::check() {
            Ok(Some(update)) => println!("Update available: {}", update.version),
            Ok(None) => println!("No newer stable release."),
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(1);
            }
        },
        _ => {
            eprintln!("Usage: mph-core inspect [local_data_dir] | check-updates");
            std::process::exit(2);
        }
    }
}

fn inspect(local_dir: Option<&String>) {
    let paths = if let Some(dir) = local_dir {
        let mut paths = StorePaths::from_env();
        paths.local_data_dir = PathBuf::from(dir);
        paths
    } else {
        StorePaths::from_env()
    };
    let store = LocalDataStore::new(paths.clone());
    let data = store.load();
    let with_source = data.songs.iter().filter(|s| s.source_id.is_some()).count();
    let empty_titles = data
        .songs
        .iter()
        .filter(|s| s.title.trim().is_empty())
        .count();
    println!("library: {}", paths.library_file().display());
    println!("songs: {}", data.songs.len());
    println!("songs with SourceId: {with_source}");
    println!("songs with empty title: {empty_titles}");
    println!("agenda items: {}", data.agenda.len());
    println!("bibles: {}", data.bibles.len());
    for bible in &data.bibles {
        println!("  bible: {} ({} verses)", bible.name, bible.verses.len());
    }
    println!("backgrounds: {}", data.backgrounds.len());
    println!(
        "preferences: aspect={} transition={} brightness={}",
        data.background_preferences.aspect_ratio,
        data.background_preferences.slide_transition,
        data.background_preferences.brightness
    );
    let bible_items = data
        .agenda
        .iter()
        .filter(|item| mph_core::parse_agenda_title(&item.title).1.is_some())
        .count();
    println!("agenda items with translation suffix: {bible_items}");
    let mut resolved = 0;
    let mut unresolved = 0;
    for item in &data.agenda {
        if mph_core::parse_agenda_title(&item.title).1.is_none() {
            continue;
        }
        match mph_core::resolve_agenda_reference(&data.bibles, &item.title, None) {
            Some(_) => resolved += 1,
            None => {
                unresolved += 1;
                println!("  unresolved Bible agenda item: {}", item.title);
            }
        }
    }
    println!("Bible agenda resolved: {resolved}, unresolved: {unresolved}");
}
