//! Library → Catalog: the entries of one category from the switched-on packs, and one entry with its text as HTML.
//! Which columns a category shows is up to the frontend; this only hands out the fields it asks for.

use crate::commands::packs::{disabled_in, enabled, loaded, Loaded};
use crate::commands::rules::render;
use crate::bundles::{groups, norm};
use crate::packs::Pack;
use crate::storage::{blocking, StorageError};
use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, LazyLock, Mutex, Weak};
use tauri::AppHandle;

/// The entry types the Catalog has a tab for.
pub const KINDS: [&str; 9] = ["spells", "monsters", "equipment", "magic-items", "feats", "classes", "species", "backgrounds", "conditions"];

#[derive(Debug, Serialize, PartialEq)]
pub struct CatalogRow {
    /// The entry type (`spells`…), for the All tab.
    pub kind: String,
    pub pack: String,
    /// The pack's name, for the Source column.
    pub source: String,
    pub index: String,
    pub name: String,
    /// Only the requested fields the entry has.
    pub fields: Map<String, Value>,
    /// The same entry in other packs (same name, at least 80% the same text), shown as this one row.
    pub others: Vec<Other>,
}

/// A bundled entry of another pack, with its own requested fields (a book's monster may have another CR or XP).
#[derive(Debug, Serialize, PartialEq)]
pub struct Other {
    #[serde(flatten)]
    pub also: Also,
    pub fields: Map<String, Value>,
}

/// Another place with the same rule: a Catalog entry, or a rule section (then with its chapter, to open it in Rules).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Also {
    pub kind: String,
    pub pack: String,
    pub source: String,
    pub index: String,
    pub name: String,
    pub chapter_index: Option<String>,
    pub chapter_name: Option<String>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct CatalogEntry {
    pub pack: String,
    pub source: String,
    pub entry: Map<String, Value>,
    /// The entry's description (`description` or `desc`), as HTML.
    pub html: String,
    /// Other texts of the entry as HTML: `higher_level`, and `<list>.<n>` for each monster trait or action's `desc`.
    pub parts: BTreeMap<String, String>,
    /// Entries of the same pack the page shows: a class's levels and features, a species' traits.
    pub related: Vec<Related>,
    /// The same rule elsewhere: another Catalog entry or a rule section, in any switched-on pack.
    pub also: Vec<Also>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Related {
    pub kind: String,
    pub entry: Map<String, Value>,
    /// Its description as HTML; empty for levels.
    pub html: String,
    /// The name of the pack it's from.
    pub source: String,
    /// A subclass's features' descriptions as HTML, in its order; empty for the others.
    pub parts: Vec<String>,
}

/// The lists of named texts in a monster entry.
const ACTION_LISTS: [&str; 5] = ["special_abilities", "actions", "bonus_actions", "reactions", "legendary_actions"];

fn check_kind(kind: &str) -> Result<(), StorageError> {
    if KINDS.contains(&kind) { Ok(()) } else { Err(StorageError::Invalid(format!("No Catalog category \"{kind}\"."))) }
}

fn text<'a>(entry: &'a Map<String, Value>, field: &str) -> &'a str {
    entry.get(field).and_then(Value::as_str).unwrap_or("")
}

fn list<'a>(pack: &'a Pack, kind: &str) -> &'a [Map<String, Value>] {
    pack.entries.get(kind).map_or(&[], Vec::as_slice)
}

fn entries_of<'a>(packs: &[&'a Pack], kind: &str) -> Vec<(&'a Pack, &'a Map<String, Value>)> {
    packs.iter().flat_map(|p| list(p, kind).iter().map(move |e| (*p, e))).collect()
}

/// The rows without the cache (`catalog_rows` keeps `keepers`).
#[cfg(test)]
fn rows(packs: &[&Pack], kind: &str, fields: &[String]) -> Result<Vec<CatalogRow>, StorageError> {
    check_kind(kind)?;
    let keeper = keepers(packs, kind);
    rows_with(packs, kind, fields, &keeper)
}

/// For each entry of `kind` in `packs` (in order), the entry whose row it's bundled into (itself when it has its own).
/// The costly part of `rows`: it compares the texts of same-named entries.
fn keepers(packs: &[&Pack], kind: &str) -> Vec<usize> {
    let all = entries_of(packs, kind);
    // Bundled entries become one row: the first (in pack order) keeps the others.
    let mut keeper: Vec<usize> = (0..all.len()).collect();
    let mut by_name: HashMap<String, Vec<usize>> = HashMap::new();
    // A homebrew entry never bundles: it keeps its own row.
    for (i, (_, e)) in all.iter().enumerate().filter(|(_, (p, _))| !p.homebrew) {
        by_name.entry(norm(text(e, "name"))).or_default().push(i);
    }
    for same_name in by_name.values().filter(|ids| ids.len() > 1) {
        let texts: Vec<String> = same_name.iter().map(|&i| bundle_text(all[i].1)).collect();
        let group = groups(&texts.iter().map(|t| (kind, t.as_str())).collect::<Vec<_>>());
        for (k, &i) in same_name.iter().enumerate() {
            keeper[i] = same_name[group[k]];
        }
    }
    keeper
}

fn rows_with(packs: &[&Pack], kind: &str, fields: &[String], keeper: &[usize]) -> Result<Vec<CatalogRow>, StorageError> {
    let all = entries_of(packs, kind);
    if keeper.len() != all.len() {
        return Err(StorageError::Invalid("The bundled entries don't match the packs.".into()));
    }
    let pick = |entry: &Map<String, Value>| fields.iter().filter_map(|f| entry.get(f).map(|v| (f.clone(), v.clone()))).collect();
    let mut others: HashMap<usize, Vec<Other>> = HashMap::new();
    for (i, &k) in keeper.iter().enumerate().filter(|(i, k)| *i != **k) {
        others.entry(k).or_default().push(Other { also: also(all[i].0, kind, all[i].1), fields: pick(all[i].1) });
    }
    Ok(all
        .iter()
        .enumerate()
        .filter(|(i, _)| keeper[*i] == *i)
        .map(|(i, (pack, entry))| CatalogRow {
            kind: kind.into(),
            pack: pack.manifest.id.clone(),
            source: pack.manifest.name.clone(),
            index: text(entry, "index").into(),
            name: text(entry, "name").into(),
            fields: pick(entry),
            others: others.remove(&i).unwrap_or_default(),
        })
        .collect())
}

pub fn also(pack: &Pack, kind: &str, entry: &Map<String, Value>) -> Also {
    let index = text(entry, "index");
    // A rule section opens in the Rules tab, in the chapter that lists it.
    let chapter = if kind == "rule-sections" {
        list(pack, "rules").iter().find(|c| {
            c.get("subsections").and_then(Value::as_array).is_some_and(|refs| refs.iter().any(|r| ref_index(Some(r)) == index))
        })
    } else {
        None
    };
    Also {
        kind: kind.into(),
        pack: pack.manifest.id.clone(),
        source: pack.manifest.name.clone(),
        index: index.into(),
        name: text(entry, "name").into(),
        chapter_index: chapter.map(|c| text(c, "index").into()),
        chapter_name: chapter.map(|c| text(c, "name").into()),
    }
}

/// The other places with the same rule as this entry: same-named Catalog entries and rule sections, any pack.
fn also_for(packs: &[&Pack], kind: &str, pack: &Pack, entry: &Map<String, Value>) -> Vec<Also> {
    let name = norm(text(entry, "name"));
    // A homebrew entry never bundles, either way.
    if pack.homebrew {
        return Vec::new();
    }
    let packs: Vec<&Pack> = packs.iter().copied().filter(|p| !p.homebrew).collect();
    // Every entry's name is compared on each call, so each name's `norm` is worked out once.
    static NORMS: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Default::default);
    let mut norms = NORMS.lock().unwrap_or_else(|p| p.into_inner());
    let candidates: Vec<(&Pack, &str, &Map<String, Value>)> = KINDS
        .iter()
        .copied()
        .chain(["rule-sections"])
        .flat_map(|k| packs.iter().flat_map(move |p| list(p, k).iter().map(move |e| (*p, k, e))))
        .filter(|(_, _, e)| {
            let n = text(e, "name");
            match norms.get(n) {
                Some(normed) => *normed == name,
                None => {
                    let normed = norm(n);
                    let same = normed == name;
                    norms.insert(n.to_string(), normed);
                    same
                }
            }
        })
        .collect();
    drop(norms);
    let is_me = |(p, k, e): &(&Pack, &str, &Map<String, Value>)| {
        p.manifest.id == pack.manifest.id && *k == kind && text(e, "index") == text(entry, "index")
    };
    let Some(me) = candidates.iter().position(is_me) else { return Vec::new() };
    let texts: Vec<String> = candidates.iter().map(|(_, _, e)| bundle_text(e)).collect();
    let group = groups(&candidates.iter().zip(&texts).map(|((_, k, _), t)| (*k, t.as_str())).collect::<Vec<_>>());
    candidates
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != me && group[*i] == group[me])
        .map(|(_, (p, k, e))| also(p, k, e))
        // A rule section no chapter lists can't be opened in the Rules tab, so it isn't offered.
        .filter(|a| a.kind != "rule-sections" || a.chapter_index.is_some())
        .collect()
}

pub fn entry(packs: &[&Pack], kind: &str, pack: &str, index: &str) -> Result<CatalogEntry, StorageError> {
    check_kind(kind)?;
    let not_found = || StorageError::NotFound(format!("No {kind} entry \"{index}\" in the switched-on packs."));
    let has = |p: &Pack| list(p, kind).iter().any(|e| text(e, "index") == index);
    // A reference may name another pack's entry (a homebrew spell's SRD classes): then the first switched-on pack with it.
    let found_pack = packs.iter().copied().find(|p| p.manifest.id == pack && has(p)).or_else(|| packs.iter().copied().find(|p| has(p)));
    let found_pack = found_pack.ok_or_else(not_found)?;
    let found = list(found_pack, kind).iter().find(|e| text(e, "index") == index).ok_or_else(not_found)?;
    Ok(CatalogEntry {
        pack: found_pack.manifest.id.clone(),
        source: found_pack.manifest.name.clone(),
        html: description_html(found),
        parts: parts(found),
        related: related(found_pack, kind, found).into_iter().chain(subclasses(packs, kind, found)).collect(),
        also: also_for(packs, kind, found_pack, found),
        entry: found.clone(),
    })
}

pub fn description_text(entry: &Map<String, Value>) -> String {
    match entry.get("description").or_else(|| entry.get("desc")) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(parts)) => parts.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    }
}

/// The text compared to spot the same entry twice: the description and, for a monster, its traits and actions (an
/// SRD monster has its whole text there and no description at all).
fn bundle_text(entry: &Map<String, Value>) -> String {
    description_text(entry) + &actions_text(entry)
}

/// A monster's traits and actions, each name and text on its own line; empty for an entry without them.
pub fn actions_text(entry: &Map<String, Value>) -> String {
    let mut text = String::new();
    for item in ACTION_LISTS.iter().filter_map(|l| entry.get(*l)).filter_map(Value::as_array).flatten() {
        for key in ["name", "desc"] {
            if let Some(s) = item.get(key).and_then(Value::as_str) {
                text.push('\n');
                text.push_str(s);
            }
        }
    }
    text
}

/// What an entry is, from its fields rather than its text: "Large monstrosity, unaligned, CR 2, burrow", "Very Rare,
/// Weapons", "Level 1, Enchantment".
pub fn facts_text(entry: &Map<String, Value>) -> String {
    let named = |field: &str| entry.get(field).and_then(|v| v.get("name").unwrap_or(v).as_str()).unwrap_or_default().to_string();
    let number = |label: &str, field: &str| entry.get(field).filter(|v| v.is_number()).map(|v| format!("{label} {v}")).unwrap_or_default();
    let mut facts = vec![
        format!("{} {}", named("size"), named("type")).trim().to_string(),
        named("alignment"),
        number("CR", "challenge_rating"),
        named("rarity"),
        named("equipment_category"),
        number("Level", "level"),
        named("school"),
    ];
    facts.extend(entry.get("speed").and_then(Value::as_object).into_iter().flat_map(|s| s.keys()).filter(|k| *k != "walk").cloned());
    facts.retain(|f| !f.is_empty());
    facts.join(", ")
}

fn description_html(entry: &Map<String, Value>) -> String {
    render(&paragraphs(&description_text(entry)), text(entry, "name"))
}

fn parts(entry: &Map<String, Value>) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    if let Some(higher) = entry.get("higher_level").and_then(Value::as_str) {
        out.insert("higher_level".into(), render(&paragraphs(higher), ""));
    }
    for list in ACTION_LISTS {
        for (i, item) in entry.get(list).and_then(Value::as_array).into_iter().flatten().enumerate() {
            if let Some(desc) = item.get("desc").and_then(Value::as_str) {
                out.insert(format!("{list}.{i}"), render(&paragraphs(desc), ""));
            }
        }
    }
    out
}

fn ref_index(value: Option<&Value>) -> &str {
    value.and_then(|r| r.get("index")).and_then(Value::as_str).unwrap_or("")
}

/// A class: its own levels in order (not a subclass's), then the features those levels list, in that order.
/// A species: its traits, in its order.
fn related(pack: &Pack, kind: &str, entry: &Map<String, Value>) -> Vec<Related> {
    let index = text(entry, "index");
    let find = |kind: &str, wanted: &str| list(pack, kind).iter().find(|e| text(e, "index") == wanted);
    let item = |kind: &str, e: &Map<String, Value>, html: String| Related {
        kind: kind.into(),
        entry: e.clone(),
        html,
        source: pack.manifest.name.clone(),
        parts: Vec::new(),
    };
    match kind {
        "classes" => {
            let mut levels: Vec<_> =
                list(pack, "levels").iter().filter(|l| ref_index(l.get("class")) == index && l.get("subclass").is_none()).collect();
            levels.sort_by_key(|l| l.get("level").and_then(Value::as_u64).unwrap_or(0));
            // A feature several levels list (Ability Score Improvement) comes once, at its first level.
            let mut seen = std::collections::HashSet::new();
            let features: Vec<_> = levels
                .iter()
                .flat_map(|l| l.get("features").and_then(Value::as_array).into_iter().flatten())
                .map(|r| ref_index(Some(r)))
                .filter(|index| seen.insert(*index))
                .filter_map(|index| find("features", index))
                .map(|f| item("features", f, description_html(f)))
                .collect();
            levels.into_iter().map(|l| item("levels", l, String::new())).chain(features).collect()
        }
        "species" => entry
            .get("traits")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|r| find("traits", ref_index(Some(r))))
            .map(|t| item("traits", t, description_html(t)))
            .collect(),
        _ => Vec::new(),
    }
}

/// A class's subclasses, from every switched-on pack (a homebrew subclass of an SRD class too), with their features.
fn subclasses(packs: &[&Pack], kind: &str, entry: &Map<String, Value>) -> Vec<Related> {
    if kind != "classes" {
        return Vec::new();
    }
    let index = text(entry, "index");
    packs
        .iter()
        .flat_map(|p| list(p, "subclasses").iter().map(move |s| (*p, s)))
        .filter(|(_, s)| ref_index(s.get("class")) == index)
        .map(|(p, s)| Related {
            kind: "subclasses".into(),
            entry: s.clone(),
            html: description_html(s),
            source: p.manifest.name.clone(),
            parts: s
                .get("features")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|f| render(&paragraphs(f.get("description").and_then(Value::as_str).unwrap_or("")), ""))
                .collect(),
        })
        .collect()
}

/// 5e-database text breaks paragraphs with a single newline; Markdown needs a blank line. Consecutive table rows and
/// list items stay together.
fn paragraphs(text: &str) -> String {
    let kind = |line: &str| match line {
        l if l.starts_with('|') => 1,
        l if l.starts_with("- ") || l.starts_with("* ") => 2,
        _ => 0,
    };
    let mut out = String::new();
    let mut previous = None;
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(previous) = previous {
            out.push_str(if previous != 0 && previous == kind(line) { "\n" } else { "\n\n" });
        }
        out.push_str(line);
        previous = Some(kind(line));
    }
    out
}

#[tauri::command]
pub async fn catalog_rows(app: AppHandle, kind: String, fields: Vec<String>, campaign: Option<String>) -> Result<Vec<CatalogRow>, StorageError> {
    blocking(move || {
        check_kind(&kind)?;
        let loaded = loaded(&app)?;
        let packs = enabled(&loaded.0, &disabled_in(&app, campaign.as_deref())?);
        let ids: Vec<String> = packs.iter().map(|p| p.manifest.id.clone()).collect();
        let keeper = cached_keepers(&KEEPERS, &loaded, &kind, ids, || keepers(&packs, &kind));
        rows_with(&packs, &kind, &fields, &keeper)
    })
    .await
}

/// Per kind and set of switched-on packs (the app's, a campaign's): which packs were loaded (a reload makes a new
/// `Loaded`) and their `keepers`. Kept per set, so moving between the Library and a campaign with its own packs
/// doesn't work them out again.
type KeeperCache = Mutex<HashMap<(String, Vec<String>), (Weak<Loaded>, Arc<Vec<usize>>)>>;
static KEEPERS: LazyLock<KeeperCache> = LazyLock::new(Default::default);

/// `keepers` for these packs, worked out again only when the packs were reloaded or other packs are switched on.
fn cached_keepers(cache: &KeeperCache, loaded: &Arc<Loaded>, kind: &str, ids: Vec<String>, compute: impl FnOnce() -> Vec<usize>) -> Arc<Vec<usize>> {
    let mut cache = cache.lock().unwrap_or_else(|p| p.into_inner());
    let key = (kind.to_string(), ids);
    if let Some((was, keeper)) = cache.get(&key)
        && Weak::ptr_eq(was, &Arc::downgrade(loaded))
    {
        return keeper.clone();
    }
    let keeper = Arc::new(compute());
    cache.retain(|_, (was, _)| was.strong_count() > 0); // packs since reloaded: their sets go
    cache.insert(key, (Arc::downgrade(loaded), keeper.clone()));
    keeper
}

#[tauri::command]
pub async fn catalog_entry(app: AppHandle, kind: String, pack: String, index: String, campaign: Option<String>) -> Result<CatalogEntry, StorageError> {
    blocking(move || entry(&enabled(&loaded(&app)?.0, &disabled_in(&app, campaign.as_deref())?), &kind, &pack, &index)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packs::load_dir;
    use std::path::Path;

    fn srd() -> Vec<Pack> {
        load_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../packs")).unwrap().0
    }

    #[test]
    fn rows_carry_only_the_asked_fields() {
        let packs = srd();
        let spells = rows(&packs.iter().collect::<Vec<_>>(), "spells", &["level".into(), "nope".into()]).unwrap();
        assert_eq!(spells.len(), 339);
        assert_eq!(spells[0].source, "SRD 5.2.1");
        assert_eq!(spells[0].fields.keys().collect::<Vec<_>>(), ["level"]);
        assert!(matches!(rows(&[], "rule-sections", &[]), Err(StorageError::Invalid(_))));
        assert!(rows(&[], "spells", &[]).unwrap().is_empty());
    }

    #[test]
    fn an_entry_with_its_text_in_paragraphs() {
        let packs = srd();
        let on: Vec<_> = packs.iter().collect();
        let blinded = entry(&on, "conditions", "srd", "blinded").unwrap();
        assert_eq!(blinded.entry["name"], "Blinded");
        assert!(blinded.html.matches("<p>").count() >= 3, "{}", blinded.html);
        let slaying = entry(&on, "magic-items", "srd", "ammunition-of-slaying").unwrap();
        assert!(slaying.html.contains("<table>"), "{}", slaying.html);
        assert!(matches!(entry(&on, "spells", "srd", "nope"), Err(StorageError::NotFound(_))));
    }

    #[test]
    fn entries_bring_their_texts_and_related_entries() {
        let packs = srd();
        let on: Vec<_> = packs.iter().collect();
        let fireball = entry(&on, "spells", "srd", "fireball").unwrap();
        assert!(fireball.parts["higher_level"].contains("1d6"));
        let dragon = entry(&on, "monsters", "srd", "adult-red-dragon").unwrap();
        assert!(dragon.parts.contains_key("actions.0") && dragon.parts.contains_key("legendary_actions.0"));
        let barbarian = entry(&on, "classes", "srd", "barbarian").unwrap();
        let levels: Vec<_> = barbarian.related.iter().filter(|r| r.kind == "levels").map(|r| r.entry["level"].as_u64().unwrap()).collect();
        assert_eq!(levels, (1..=20).collect::<Vec<_>>());
        let first = barbarian.related.iter().find(|r| r.kind == "features").unwrap();
        assert_eq!((first.entry["name"].as_str().unwrap(), first.html.is_empty()), ("Rage", false));
        let features: Vec<_> = barbarian.related.iter().filter(|r| r.kind == "features").map(|r| r.entry["index"].as_str().unwrap()).collect();
        let unique: std::collections::HashSet<_> = features.iter().collect();
        assert_eq!(unique.len(), features.len(), "Ability Score Improvement is listed at 4, 8, 12 and 16 but shown once");
        let subclass = barbarian.related.iter().find(|r| r.kind == "subclasses").expect("its subclass");
        assert_eq!(subclass.entry["name"], "Path of the Berserker");
        assert_eq!((subclass.source.as_str(), subclass.parts.len()), ("SRD 5.2.1", subclass.entry["features"].as_array().unwrap().len()));
        assert!(!subclass.parts[0].is_empty());
        let dragonborn = entry(&on, "species", "srd", "dragonborn").unwrap();
        assert!(!dragonborn.related.is_empty() && dragonborn.related.iter().all(|r| r.kind == "traits" && !r.html.is_empty()));
        assert!(entry(&on, "feats", "srd", "alert").unwrap().related.is_empty());
    }

    #[test]
    fn a_condition_is_also_its_glossary_term_but_a_name_collision_is_not() {
        let packs = srd();
        let on: Vec<_> = packs.iter().collect();
        let blinded = entry(&on, "conditions", "srd", "blinded").unwrap();
        let term = blinded.also.iter().find(|a| a.kind == "rule-sections").expect("the glossary term");
        assert_eq!((term.index.as_str(), term.chapter_index.as_deref()), ("blinded-condition", Some("rules-glossary")));
        assert!(blinded.also.iter().all(|a| a.kind != "rule-sections" || a.chapter_index.is_some()));
        let darkness = entry(&on, "spells", "srd", "darkness").unwrap();
        assert!(darkness.also.is_empty(), "the Darkness spell isn't the Darkness rule: {:?}", darkness.also);
    }

    #[test]
    fn the_srd_alone_has_no_rows_merged() {
        let packs = srd();
        let on: Vec<_> = packs.iter().collect();
        for kind in KINDS {
            let merged: Vec<_> = rows(&on, kind, &[]).unwrap().into_iter().filter(|r| !r.others.is_empty()).map(|r| r.name).collect();
            assert!(merged.is_empty(), "{kind}: {merged:?}");
        }
    }

    #[test]
    fn the_same_entry_in_two_packs_is_one_row() {
        let dir = std::env::temp_dir().join(format!("koldron-catalog-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (id, desc) in [("a", "You see nothing at all in the dark."), ("b", "You see nothing at all in the dark, really.")] {
            std::fs::create_dir_all(dir.join(id)).unwrap();
            let manifest = serde_json::json!({ "schema": 1, "id": id, "name": id.to_uppercase(), "version": "1", "license": "MIT",
                "attribution": "", "ruleset": "2024", "files": [{ "type": "conditions", "path": "c.json" }] });
            std::fs::write(dir.join(id).join("pack.json"), manifest.to_string()).unwrap();
            let data = serde_json::json!([{ "index": "blinded", "name": "Blinded", "description": desc }, { "index": id, "name": id, "description": "x" }]);
            std::fs::write(dir.join(id).join("c.json"), data.to_string()).unwrap();
        }
        let packs = load_dir(&dir).unwrap().0;
        let list = rows(&packs.iter().collect::<Vec<_>>(), "conditions", &[]).unwrap();
        assert_eq!(list.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["Blinded", "a", "b"]);
        assert_eq!(list[0].others.iter().map(|o| o.also.source.as_str()).collect::<Vec<_>>(), ["B"]);
        // Each bundled entry brings its own fields.
        let with = rows(&packs.iter().collect::<Vec<_>>(), "conditions", &["description".into()]).unwrap();
        assert_eq!(with[0].others[0].fields["description"], "You see nothing at all in the dark, really.");

        // A reference to an entry its pack doesn't have opens it from the pack that does.
        let on: Vec<_> = packs.iter().collect();
        assert_eq!(entry(&on, "conditions", "a", "b").unwrap().pack, "b");
        assert!(entry(&on, "conditions", "a", "nope").is_err());

        // A homebrew book's entry never bundles: its own row, and no Also in either way.
        let mut packs = packs;
        packs[1].homebrew = true;
        let on: Vec<_> = packs.iter().collect();
        let list = rows(&on, "conditions", &[]).unwrap();
        assert_eq!(list.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["Blinded", "a", "Blinded", "b"]); // in pack order
        assert!(list.iter().all(|r| r.others.is_empty()));
    }

    #[test]
    fn the_same_monster_in_two_packs_is_one_row_by_its_stat_block() {
        // The SRD Aboleth has no description; the other pack's copy adds lore. Its traits and actions match.
        let dir = std::env::temp_dir().join(format!("koldron-catalog-monsters-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("mm")).unwrap();
        let mut aboleth = srd().iter().find_map(|p| list(p, "monsters").iter().find(|m| text(m, "index") == "aboleth").cloned()).unwrap();
        aboleth.insert("desc".into(), "Aboleths lurk in the deep places of the world, remembering everything.".into());
        let manifest = serde_json::json!({ "schema": 1, "id": "mm", "name": "MM", "version": "1", "license": "MIT",
            "attribution": "", "ruleset": "2024", "files": [{ "type": "monsters", "path": "m.json" }] });
        std::fs::write(dir.join("mm").join("pack.json"), manifest.to_string()).unwrap();
        std::fs::write(dir.join("mm").join("m.json"), Value::Array(vec![Value::Object(aboleth)]).to_string()).unwrap();
        let mut packs = srd();
        packs.extend(load_dir(&dir).unwrap().0);
        let on: Vec<_> = packs.iter().collect();
        let abo: Vec<_> = rows(&on, "monsters", &[]).unwrap().into_iter().filter(|r| r.name == "Aboleth").collect();
        assert_eq!(abo.len(), 1, "one row");
        assert_eq!(abo[0].others.len(), 1);
    }

    #[test]
    fn bundling_is_worked_out_again_only_after_a_reload_or_other_packs() {
        let cache = KeeperCache::default();
        let calls = std::cell::Cell::new(0);
        let compute = || {
            calls.set(calls.get() + 1);
            vec![0]
        };
        let first: Arc<Loaded> = Arc::new((Vec::new(), Vec::new()));
        cached_keepers(&cache, &first, "monsters", vec!["srd".into()], compute);
        cached_keepers(&cache, &first, "monsters", vec!["srd".into()], compute);
        assert_eq!(calls.get(), 1, "same packs: kept");
        cached_keepers(&cache, &first, "monsters", vec!["srd".into(), "mm".into()], compute);
        assert_eq!(calls.get(), 2, "another pack switched on");
        cached_keepers(&cache, &first, "spells", vec!["srd".into(), "mm".into()], compute);
        assert_eq!(calls.get(), 3, "per kind");
        cached_keepers(&cache, &first, "monsters", vec!["srd".into()], compute);
        assert_eq!(calls.get(), 3, "back to the first packs (a campaign's): still kept");
        let reloaded: Arc<Loaded> = Arc::new((Vec::new(), Vec::new()));
        cached_keepers(&cache, &reloaded, "monsters", vec!["srd".into(), "mm".into()], compute);
        assert_eq!(calls.get(), 4, "a reload");
        drop(first);
        cached_keepers(&cache, &reloaded, "spells", vec!["srd".into()], compute);
        assert_eq!(cache.lock().unwrap().len(), 2, "the first packs' sets go once they're gone");
    }

    #[test]
    fn paragraphs_keep_tables_and_lists_together() {
        assert_eq!(paragraphs("A\n  B\n\n\nC"), "A\n\nB\n\nC");
        assert_eq!(paragraphs("Intro\n| a | b |\n|---|---|\n| 1 | 2 |\nAfter"), "Intro\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nAfter");
        assert_eq!(paragraphs("- x\n- y\nZ"), "- x\n- y\n\nZ");
    }
}
