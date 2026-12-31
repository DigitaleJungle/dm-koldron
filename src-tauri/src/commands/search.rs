//! Global search: one SQLite FTS5 index, in memory, over search documents. Every source of searchable content (the
//! switched-on packs, the active campaigns' characters, and what addons make findable) adds `Doc`s; the index doesn't know
//! where they came from.

use crate::commands::campaigns::{self, active_dir};
use crate::commands::catalog::{actions_text, also, description_text, facts_text, KINDS};
use crate::commands::rules::without_tag_urls;
use crate::commands::addons::{search_entries, SearchEntry};
use crate::commands::characters::{self, class_line};
use crate::commands::packs::{disabled, enabled, loaded};
use crate::packs::Pack;
use crate::storage::{blocking, StorageError};
use rusqlite::{params, Connection};
use serde::Serialize;
use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use tauri::AppHandle;

/// A search result: what it is (`kind`) and where it lives. The frontend turns `kind` into the place it opens.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Hit {
    pub kind: String,
    /// The pack's id; empty for what isn't from a pack (a character).
    pub pack: String,
    /// Where it comes from, to show: the pack's or the campaign's name.
    pub source: String,
    pub index: String,
    pub name: String,
    /// A rule section's chapter, to open it in the Rules tab.
    pub chapter_index: Option<String>,
    pub chapter_name: Option<String>,
    /// The campaign it belongs to; none for what every campaign shares (pack content).
    pub campaign: Option<String>,
    /// Shown under its name: an addon entry's tags.
    pub detail: Option<String>,
    /// An addon entry's place in its Library tab, to open it there.
    pub state: Option<String>,
}

/// One searchable thing: its result, and the text searched besides its name (its tags weigh more than the body).
pub struct Doc {
    pub hit: Hit,
    pub tags: String,
    pub body: String,
    /// Words it's also found by, counting least and never shown: only addon entries have them.
    pub keywords: String,
    /// Pack content only: what an addon's search (`search_any`) finds and shows of it besides.
    pub about: Option<About>,
}

/// More of a pack entry than the app's own search looks at: many monsters have no description to be found by.
pub struct About {
    /// Its type, size, rarity…, then its traits and actions.
    pub text: String,
    /// The start of all its text, so a reader can tell what it is.
    pub excerpt: String,
}

/// An addon's search result (`search.query`).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct QueryHit {
    #[serde(flatten)]
    pub hit: Hit,
    pub excerpt: String,
}

/// The longest excerpt, in characters.
const EXCERPT_CHARS: usize = 400;
/// The most words of one `search_any` that count.
const MAX_ANY_WORDS: usize = 50;

/// The index, with what it was built for: the switched-off packs and the `CHANGES` count. It's rebuilt when those change.
type BuiltFor = (Vec<String>, u64);
static INDEX: Mutex<Option<(BuiltFor, Connection)>> = Mutex::new(None);
/// Counts changes to searchable campaign data (characters, campaign names and folders).
static CHANGES: AtomicU64 = AtomicU64::new(0);

/// Call after a change to searchable campaign data: the next search rebuilds the index.
pub fn changed() {
    CHANGES.fetch_add(1, Ordering::SeqCst);
}

fn sql_error(e: rusqlite::Error) -> StorageError {
    StorageError::Io(format!("Search index: {e}"))
}

/// The packs' Catalog entries and the rule sections a chapter lists (one that none lists can't be opened).
pub fn pack_docs(packs: &[&Pack]) -> Vec<Doc> {
    let kinds = KINDS.iter().copied().chain(["rule-sections"]);
    kinds
        .flat_map(|kind| packs.iter().flat_map(move |p| p.entries.get(kind).into_iter().flatten().map(move |e| (*p, kind, e))))
        .map(|(pack, kind, entry)| {
            let a = also(pack, kind, entry);
            let hit = Hit { kind: a.kind, pack: a.pack, source: a.source, index: a.index, name: a.name, chapter_index: a.chapter_index, chapter_name: a.chapter_name, campaign: None, detail: None, state: None };
            let body = without_tag_urls(&description_text(entry));
            let (facts, actions) = (facts_text(entry), without_tag_urls(&actions_text(entry)));
            let all = format!("{facts}\n{body}\n{actions}");
            let excerpt = all.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(EXCERPT_CHARS).collect();
            Doc { hit, tags: String::new(), body, keywords: String::new(), about: Some(About { text: format!("{facts}\n{actions}"), excerpt }) }
        })
        .filter(|d| d.hit.kind != "rule-sections" || d.hit.chapter_index.is_some())
        .collect()
}

/// The active campaigns' characters, found by name, player or class.
// shortcut: a campaign or characters folder that can't be read is left out of search (its own screens show the error); report it here if that confuses users.
fn character_docs(dirs: &campaigns::Dirs) -> Vec<Doc> {
    let Ok(all) = campaigns::list(dirs) else { return Vec::new() };
    all.campaigns
        .into_iter()
        .filter_map(|campaign| Some((characters::list(&active_dir(dirs, &campaign.id).ok()?).ok()?, campaign)))
        .flat_map(|(list, campaign)| {
            list.characters.into_iter().map(move |c| Doc {
                tags: String::new(),
                body: format!("{} {}", c.player, class_line(&c)),
                keywords: String::new(),
                about: None,
                hit: Hit {
                    kind: "characters".into(),
                    pack: String::new(),
                    source: campaign.name.clone(),
                    index: c.id,
                    name: c.name,
                    chapter_index: None,
                    chapter_name: None,
                    campaign: Some(campaign.id.clone()),
                    detail: None,
                    state: None,
                },
            })
        })
        .collect()
}

/// What addons make findable (`search.setEntries`). Kind `addon:<id>`, source the addon's name. An entry of a
/// campaign is found like that campaign's characters; one of a campaign not in `active` is left out.
pub fn addon_docs(addons: Vec<(String, String, Vec<SearchEntry>)>, active: &HashSet<String>) -> Vec<Doc> {
    addons
        .into_iter()
        .flat_map(|(id, name, entries)| {
            entries.into_iter().filter(|e| e.campaign.as_ref().is_none_or(|c| active.contains(c))).map(move |e| {
                let tags = e.tags.join(" · ");
                Doc {
                    body: format!("{} {}", e.summary, e.text),
                    keywords: e.keywords,
                    about: None,
                    hit: Hit {
                        kind: format!("addon:{id}"),
                        pack: id.clone(),
                        source: name.clone(),
                        index: e.id,
                        name: e.name,
                        chapter_index: None,
                        chapter_name: None,
                        campaign: e.campaign,
                        detail: (!tags.is_empty()).then(|| tags.clone()),
                        state: e.state,
                    },
                    tags,
                }
            })
        })
        .collect()
}

pub fn build(docs: &[Doc]) -> Result<Connection, StorageError> {
    let db = Connection::open_in_memory().map_err(sql_error)?;
    // name, tags, body and keywords first: bm25's weights below are per column, in this order.
    db.execute_batch(
        "CREATE VIRTUAL TABLE docs USING fts5(name, tags, body, keywords, kind UNINDEXED, pack UNINDEXED, source UNINDEXED,
            idx UNINDEXED, chapter_index UNINDEXED, chapter_name UNINDEXED, campaign UNINDEXED, state UNINDEXED,
            tokenize = 'unicode61 remove_diacritics 2');
         -- Apart from docs (same rowid), so it changes nothing in what the app's own search finds or how it ranks.
         CREATE VIRTUAL TABLE about USING fts5(text, excerpt UNINDEXED, tokenize = 'unicode61 remove_diacritics 2');",
    )
    .map_err(sql_error)?;
    let tx = db.unchecked_transaction().map_err(sql_error)?;
    {
        let mut insert = tx.prepare("INSERT INTO docs VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)").map_err(sql_error)?;
        let mut insert_about = tx.prepare("INSERT INTO about (rowid, text, excerpt) VALUES (?1, ?2, ?3)").map_err(sql_error)?;
        for Doc { hit: h, tags, body, keywords, about } in docs {
            insert
                .execute(params![h.name, tags, body, keywords, h.kind, h.pack, h.source, h.index, h.chapter_index, h.chapter_name, h.campaign, h.state])
                .map_err(sql_error)?;
            if let Some(about) = about {
                insert_about.execute(params![tx.last_insert_rowid(), about.text, about.excerpt]).map_err(sql_error)?;
            }
        }
    }
    tx.commit().map_err(sql_error)?;
    Ok(db)
}

/// The words of a search, lowercased; anything that isn't a letter or digit separates words.
fn words(query: &str) -> Vec<String> {
    query.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect()
}

/// Every word as a word prefix; with several words, also all of them run together ("fire ball" → fireball…).
/// Words hold only letters and digits, so quoting them is enough to keep FTS5 syntax out.
fn fts_query(words: &[String]) -> String {
    let all = words.iter().map(|w| format!("\"{w}\"*")).collect::<Vec<_>>().join(" AND ");
    if words.len() > 1 { format!("({all}) OR \"{}\"*", words.concat()) } else { all }
}

/// The best matches first: names that start with the search, then by relevance with the name counting most.
/// With a `campaign`, only that campaign's own content and what every campaign shares. Never from the packs in `off`
/// (an addon's entries have the addon's id as `pack`, so they stay).
pub fn search(db: &Connection, query: &str, limit: Option<u32>, campaign: Option<&str>, off: &[String]) -> Result<Vec<Hit>, StorageError> {
    let words = words(query);
    if words.is_empty() {
        return Ok(Vec::new());
    }
    let mut select = db
        .prepare_cached(
            "SELECT kind, pack, source, idx, name, chapter_index, chapter_name, campaign, tags, state FROM docs
             WHERE docs MATCH ?1 AND (?4 IS NULL OR campaign IS NULL OR campaign = ?4)
               AND (kind LIKE 'addon:%' OR pack NOT IN (SELECT value FROM json_each(?5)))
             ORDER BY lower(name) LIKE ?2 ESCAPE '\\' DESC, bm25(docs, 10.0, 3.0, 1.0, 0.05), name LIMIT ?3",
        )
        .map_err(sql_error)?;
    let starts = escape_like(query.trim().to_lowercase()) + "%";
    let rows = select
        .query_map(params![fts_query(&words), starts, limit.map_or(-1, i64::from), campaign, serde_json::to_string(off).map_err(|e| StorageError::Io(e.to_string()))?], hit_of)
        .map_err(sql_error)?;
    rows.collect::<Result<_, _>>().map_err(sql_error)
}

/// A `Hit` from a row of kind, pack, source, idx, name, chapter_index, chapter_name, campaign, tags, state.
fn hit_of(r: &rusqlite::Row) -> rusqlite::Result<Hit> {
    Ok(Hit {
        kind: r.get(0)?,
        pack: r.get(1)?,
        source: r.get(2)?,
        index: r.get(3)?,
        name: r.get(4)?,
        chapter_index: r.get(5)?,
        chapter_name: r.get(6)?,
        campaign: r.get(7)?,
        detail: Some(r.get::<_, String>(8)?).filter(|t| !t.is_empty()),
        state: r.get(9)?,
    })
}

/// An addon's search (`search.query`): what matches any of the words, as word prefixes, best first. Pack content only
/// (rules, Catalog entries, homebrew): only that has an `about`, so never campaign data or another addon's entries.
/// `kinds`: only these kinds of entry.
pub fn search_any(db: &Connection, query: &str, limit: u32, kinds: Option<&[String]>) -> Result<Vec<QueryHit>, StorageError> {
    let any = words(query).iter().take(MAX_ANY_WORDS).map(|w| format!("\"{w}\"*")).collect::<Vec<_>>().join(" OR ");
    if any.is_empty() {
        return Ok(Vec::new());
    }
    let mut select = db
        .prepare_cached(
            "WITH found(id, score) AS MATERIALIZED (
                 SELECT rowid, bm25(docs, 10.0, 3.0, 1.0, 0.05) FROM docs WHERE docs MATCH ?1
                 UNION ALL SELECT rowid, bm25(about) FROM about WHERE about MATCH ?1)
             SELECT d.kind, d.pack, d.source, d.idx, d.name, d.chapter_index, d.chapter_name, d.campaign, d.tags, d.state, a.excerpt
             FROM (SELECT id, sum(score) AS score FROM found GROUP BY id) f JOIN docs d ON d.rowid = f.id JOIN about a ON a.rowid = f.id
             WHERE ?3 IS NULL OR d.kind IN (SELECT value FROM json_each(?3))
             ORDER BY f.score, d.name LIMIT ?2",
        )
        .map_err(sql_error)?;
    let kinds = kinds.map(serde_json::to_string).transpose().map_err(|e| StorageError::Io(e.to_string()))?;
    let rows = select.query_map(params![any, limit, kinds], |r| Ok(QueryHit { hit: hit_of(r)?, excerpt: r.get(10)? })).map_err(sql_error)?;
    rows.collect::<Result<_, _>>().map_err(sql_error)
}

fn escape_like(text: String) -> String {
    text.chars().fold(String::new(), |mut out, c| {
        if matches!(c, '\\' | '%' | '_') {
            out.push('\\');
        }
        out.push(c);
        out
    })
}

/// Runs `work` on the index for the switched-on packs, building it first when it's missing or they changed.
/// Blocking: call it inside `blocking`.
pub fn with_index<T>(app: &AppHandle, work: impl FnOnce(&Connection) -> Result<T, StorageError>) -> Result<T, StorageError> {
    let wanted = (disabled(app)?, CHANGES.load(Ordering::SeqCst));
    let mut index = INDEX.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if index.as_ref().is_none_or(|(built_for, _)| *built_for != wanted) {
        let mut docs = pack_docs(&enabled(&loaded(app)?.0, &wanted.0));
        let dirs = campaigns::dirs(app)?;
        docs.extend(character_docs(&dirs));
        let active = campaigns::list(&dirs).map(|l| l.campaigns.into_iter().map(|c| c.id).collect()).unwrap_or_default();
        docs.extend(addon_docs(search_entries(app)?, &active));
        *index = Some((wanted, build(&docs)?));
    }
    work(&index.as_ref().expect("built above").1)
}

/// Builds the index ahead of the first search, so typing doesn't wait for it.
pub fn warm(app: AppHandle) {
    tauri::async_runtime::spawn_blocking(move || {
        let _ = with_index(&app, |_| Ok(())); // a failure shows on the first search instead
    });
}

/// `limit`: at most that many results (the dropdown); none for all of them (the search screen).
/// `campaign`: search only that campaign's content and its packs.
#[tauri::command]
pub async fn search_all(app: AppHandle, query: String, limit: Option<u32>, campaign: Option<String>) -> Result<Vec<Hit>, StorageError> {
    blocking(move || {
        let off = match &campaign {
            Some(id) => campaigns::packs_off(&campaigns::dirs(&app)?, id)?,
            None => Vec::new(),
        };
        with_index(&app, |db| search(db, &query, limit, campaign.as_deref(), &off))
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packs::load_dir;
    use std::path::Path;

    fn srd_index() -> Connection {
        let (packs, _) = load_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../packs")).unwrap();
        build(&pack_docs(&packs.iter().collect::<Vec<_>>())).unwrap()
    }

    #[test]
    fn addon_entries_are_found_by_name_tags_and_text_everywhere() {
        let entry = |id: &str, name: &str, tags: &[&str], summary: &str| SearchEntry {
            id: id.into(),
            name: name.into(),
            tags: tags.iter().map(|t| t.to_string()).collect(),
            summary: summary.into(),
            text: String::new(),
            keywords: String::new(),
            state: Some(format!("state-{id}")),
            campaign: None,
        };
        let entries = vec![entry("1", "Tomb of Doom", &["swamp", "undead"], "A crypt."), entry("2", "Coastal Maps", &[], "Swamp encounters.")];
        let db = build(&addon_docs(vec![("shelf".into(), "Shelf".into(), entries)], &HashSet::new())).unwrap();
        let hit = search(&db, "tomb", None, Some("any-campaign"), &[]).unwrap().remove(0);
        assert_eq!((hit.kind.as_str(), hit.pack.as_str(), hit.source.as_str(), hit.index.as_str()), ("addon:shelf", "shelf", "Shelf", "1"));
        assert!(!search(&db, &hit.name, None, None, &["shelf".into()]).unwrap().is_empty(), "a pack with the addon's id left out");
        assert_eq!((hit.detail.as_deref(), hit.state.as_deref()), (Some("swamp · undead"), Some("state-1")));
        // A tag counts more than a summary.
        let swamp: Vec<_> = search(&db, "swamp", None, None, &[]).unwrap().into_iter().map(|h| h.index).collect();
        assert_eq!(swamp, ["1", "2"]);
    }

    #[test]
    fn keywords_find_an_addon_s_entry_after_those_with_the_word_itself_and_are_not_shown() {
        let entry = |id: &str, name: &str, summary: &str, keywords: &str| SearchEntry {
            id: id.into(),
            name: name.into(),
            tags: vec![],
            summary: summary.into(),
            text: String::new(),
            keywords: keywords.into(),
            state: None,
            campaign: None,
        };
        // The first in the list and by name has the word most often, but only in its keywords.
        let entries = vec![entry("1", "Ada", "A miller.", "eerie eerie eerie"), entry("2", "Mill", "An eerie place where a wheel turns with nobody near it.", ""), entry("3", "Zed the Eerie", "", "")];
        let db = build(&addon_docs(vec![("shelf".into(), "Shelf".into(), entries)], &HashSet::new())).unwrap();
        let hits = search(&db, "eerie", None, None, &[]).unwrap();
        assert_eq!(hits.iter().map(|h| h.index.as_str()).collect::<Vec<_>>(), ["3", "2", "1"]);
        assert_eq!(hits[2].detail, None);
        assert_eq!(names(&db, "eerie miller", None), ["Ada"], "words from its keywords and its text together");
    }

    #[test]
    fn a_campaign_s_addon_entries_are_found_in_that_campaign_only_and_not_once_it_is_gone() {
        let entry = |id: &str, campaign: &str| SearchEntry {
            id: id.into(),
            name: format!("Harbour {id}"),
            tags: vec![],
            summary: String::new(),
            text: String::new(),
            keywords: String::new(),
            state: None,
            campaign: Some(campaign.into()),
        };
        let active = HashSet::from(["a".to_string(), "b".to_string()]);
        let db = build(&addon_docs(vec![("lore".into(), "Lore".into(), vec![entry("1", "a"), entry("2", "b"), entry("3", "deleted")])], &active)).unwrap();
        let ids = |campaign| search(&db, "harbour", None, campaign, &[]).unwrap().into_iter().map(|h| (h.index, h.campaign.unwrap_or_default())).collect::<Vec<_>>();
        assert_eq!(ids(Some("a")), [("1".to_string(), "a".to_string())]);
        assert_eq!(ids(None).len(), 2, "everything: both active campaigns, not the deleted one");
    }

    #[test]
    fn an_addon_s_search_finds_any_word_in_pack_content_only_and_says_what_a_monster_is() {
        let (packs, _) = load_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../packs")).unwrap();
        let mut docs = pack_docs(&packs.iter().collect::<Vec<_>>());
        let entry = SearchEntry { id: "1".into(), name: "Ankheg notes".into(), tags: vec![], summary: String::new(), text: String::new(), keywords: String::new(), state: None, campaign: None };
        docs.extend(addon_docs(vec![("shelf".into(), "Shelf".into(), vec![entry])], &HashSet::new()));
        let db = build(&docs).unwrap();
        let hits = search_any(&db, "zzzqx tunneler ankheg", 300, None).unwrap();
        assert_eq!((hits[0].hit.name.as_str(), hits[0].hit.kind.as_str()), ("Ankheg", "monsters"));
        assert!(hits[0].excerpt.starts_with("Large monstrosity, unaligned, CR 2, burrow Tunneler"), "{}", hits[0].excerpt);
        assert!(hits.iter().all(|h| h.hit.kind != "addon:shelf" && h.excerpt.chars().count() <= EXCERPT_CHARS));
        // By its type, which the app's own search doesn't look at.
        assert!(search_any(&db, "monstrosity", 300, None).unwrap().iter().any(|h| h.hit.name == "Ankheg"));
        assert!(!names(&db, "monstrosity", None).contains(&"Ankheg".to_string()));
        assert_eq!(search_any(&db, "fire", 3, None).unwrap().len(), 3);
        let spells = search_any(&db, "fire", 300, Some(&["spells".into()])).unwrap();
        assert!(!spells.is_empty() && spells.iter().all(|h| h.hit.kind == "spells"));
        for query in ["", "\"", "* OR", "NEAR("] {
            assert!(search_any(&db, query, 3, None).is_ok(), "{query:?}");
        }
    }

    fn names(db: &Connection, query: &str, limit: Option<u32>) -> Vec<String> {
        search(db, query, limit, None, &[]).unwrap().into_iter().map(|h| h.name).collect()
    }

    #[test]
    fn every_word_matches_as_a_prefix_and_names_starting_with_the_search_come_first() {
        let db = srd_index();
        assert_eq!(names(&db, "fireb", Some(1)), ["Fireball"]);
        assert!(names(&db, "fire ball", None).contains(&"Fireball".to_string()));
        let fire = names(&db, "fire", Some(8));
        assert_eq!(fire.len(), 8);
        // Names starting with "fire" first (six in the SRD), then other names with the word.
        assert!(fire[..6].iter().all(|n| n.starts_with("Fire")), "{fire:?}");
        assert!(fire.iter().all(|n| n.to_lowercase().contains("fire")), "{fire:?}");
        let hits = names(&db, "magic missile", None);
        assert_eq!(hits[0], "Magic Missile");
        assert!(names(&db, "magic zzzqx", None).is_empty());
    }

    #[test]
    fn rule_sections_carry_their_chapter_and_odd_input_is_harmless() {
        let db = srd_index();
        let hit = search(&db, "blinded", None, None, &[]).unwrap().into_iter().find(|h| h.kind == "rule-sections").unwrap();
        assert!(hit.chapter_index.is_some());
        for query in ["", "  ", "\"", "*", "a AND", "NEAR(", "50%_\\", "-"] {
            assert!(search(&db, query, Some(8), None, &[]).is_ok(), "{query:?}");
        }
        assert!(search(&db, "", None, None, &[]).unwrap().is_empty());
    }

    #[test]
    fn a_pack_the_campaign_leaves_out_is_not_found() {
        let db = srd_index();
        assert!(!search(&db, "fireball", None, Some("c"), &[]).unwrap().is_empty());
        assert!(search(&db, "fireball", None, Some("c"), &["srd".into()]).unwrap().is_empty());
        assert!(!search(&db, "fireball", None, Some("c"), &["other".into()]).unwrap().is_empty());
    }

    #[test]
    fn characters_are_found_by_name_player_or_class_and_only_in_their_own_campaign() {
        let root = std::env::temp_dir().join(format!("koldron-search-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dirs = campaigns::Dirs { active: root.join("campaigns"), archived: root.join("archived") };
        let a = campaigns::create(&dirs, "Strahd", 1).unwrap();
        let b = campaigns::create(&dirs, "Tomb", 2).unwrap();
        let mira = characters::Character {
            id: String::new(), name: "Mira".into(), player: "Lotte".into(),
            classes: vec![characters::ClassLevel { name: "Rogue".into(), level: 3 }],
            max_hp: None, current_hp: None, temp_hp: None, ac: None, passive_perception: None,
            passive_insight: None, passive_investigation: None, initiative: None, death_saves: None, linked: None, on_home: false, created_at: 0, updated_at: 0, picture: None,
        };
        characters::save(&active_dir(&dirs, &a.id).unwrap(), mira, 5, characters::Editor::Window(&[])).unwrap();
        let (packs, _) = crate::packs::load_dir(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../packs")).unwrap();
        let mut docs = pack_docs(&packs.iter().collect::<Vec<_>>());
        docs.extend(character_docs(&dirs));
        let db = build(&docs).unwrap();
        for query in ["mir", "lotte", "rogue"] {
            let hit = search(&db, query, None, Some(&a.id), &[]).unwrap().into_iter().find(|h| h.kind == "characters");
            let hit = hit.unwrap_or_else(|| panic!("{query}"));
            assert_eq!((hit.name.as_str(), hit.source.as_str(), hit.campaign.as_deref()), ("Mira", "Strahd", Some(a.id.as_str())));
        }
        let in_b = search(&db, "rogue", None, Some(&b.id), &[]).unwrap();
        assert!(!in_b.is_empty() && in_b.iter().all(|h| h.kind != "characters"), "packs stay, the other campaign's characters don't");
        assert!(search(&db, "mira", None, None, &[]).unwrap().iter().any(|h| h.kind == "characters"));
    }
}
