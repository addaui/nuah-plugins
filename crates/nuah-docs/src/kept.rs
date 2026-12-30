// SPDX-License-Identifier: Apache-2.0
//! What can be brought back: the points of a draft, and the versions a document that does not bind makes by itself. A state is kept just
//! before something else takes its place, so nothing here needs a clock that runs.
use crate::*;

pub const POINTS: &str = "docs.points";
/// The most points a document has, and the most versions made by themselves.
const MOST_POINTS: usize = 20;
const MOST_AUTO: usize = 50;
/// So long nobody wrote, and what was there before is kept.
const PAUSE_MS: i64 = 10 * 60 * 1000;

fn no_point() -> Error {
    Error::reason(Category::NotFound, "docs.no_point", "there is no such point")
}

/// Keeps what is written now, when it may be wanted again: `why` says so, or somebody else writes, or it stood for a while.
pub fn before(tx: &mut Tx, d: &mut Doc, binding: bool, next: &Value, why: Option<&str>) -> Result<()> {
    let Some(was) = tx.get(DRAFTS, &d.id)?.map(|r| r.body) else { return Ok(()) };
    let other = was["by_agent"] != next["by_agent"] || was["by"] != next["by"];
    let pause = tx.now() - was["at"].as_i64().unwrap_or(0) > PAUSE_MS;
    let writer = other.then_some("writer");
    let why = if why == Some("replaced") { writer.or(why) } else { why.or(writer).or(pause.then_some("pause")) };
    let Some(why) = why else { return Ok(()) };
    if binding { point(tx, d, was, why) } else { settle(tx, d, &was) }
}

/// Keeps `was`, the draft as it stands, as a point.
pub fn point(tx: &mut Tx, d: &Doc, mut was: Value, why: &str) -> Result<()> {
    was["reason"] = json!(why);
    was["rev"] = d.body["rev"].clone();
    for k in ["structure", "head", "touched"] {
        was.as_object_mut().and_then(|o| o.remove(k));
    }
    tx.put(POINTS, &format!("{}.{}", d.id, d.body["rev"]), was, Expect::Any).map_err(no_picture)?;
    let old = tx.query(POINTS, &Query::new().eq("doc", d.id.as_str()).desc("rev").limit(200))?.items;
    fade(tx, POINTS, old, MOST_POINTS)
}

/// Makes `now`, what a document that does not bind says, a version, unless the last one says the same.
pub fn settle(tx: &mut Tx, d: &mut Doc, now: &Value) -> Result<()> {
    if !newer(tx, d, now)? {
        return Ok(());
    }
    count(tx, d, now, d.body["rev"].as_i64().unwrap_or(0), None)?;
    let old = tx.query(VERSIONS, &Query::new().eq("doc", d.id.as_str()).eq("auto", true).desc("version").limit(200))?.items;
    fade(tx, VERSIONS, old, MOST_AUTO)
}

/// Whether what is written says something else than the last version.
pub fn newer(tx: &Tx, d: &Doc, now: &Value) -> Result<bool> {
    let Some(n) = d.body["current"].as_i64() else { return Ok(true) };
    let last = version(tx, d, n)?;
    Ok(match last["digest"].as_str() {
        Some(x) => x != body::digest(s(&d.body, "kind"), now),
        None => ["title", "why", "text"].iter().any(|k| last[*k] != now[*k]),
    })
}

/// Of `all`, the newest first, the oldest go until `most` are left; the newest one a person wrote stays, however much an agent wrote since.
fn fade(tx: &mut Tx, coll: &str, all: Vec<Doc>, most: usize) -> Result<()> {
    let hers = all.iter().position(|p| p.body["by_agent"] != true);
    let room = if hers.is_some_and(|n| n >= most) { most - 1 } else { most };
    for (n, p) in all.iter().enumerate() {
        if n >= room && Some(n) != hers {
            tx.delete(coll, &p.id)?;
        }
    }
    Ok(())
}

pub fn list(tx: &Tx, d: &Doc) -> Result<Value> {
    let all = tx.query(POINTS, &Query::new().eq("doc", d.id.as_str()).desc("rev").limit(200))?.items;
    let row = |p: &Doc| {
        let mut out = json!({"id": p.id});
        for k in ["at", "by", "by_agent", "reason", "title"] {
            out[k] = p.body[k].clone();
        }
        out
    };
    Ok(json!({"points": all.iter().map(row).collect::<Vec<_>>()}))
}

/// What a point of this document says.
pub fn get(tx: &Tx, d: &Doc, id: &str) -> Result<Value> {
    tx.get(POINTS, id)?.filter(|p| s(&p.body, "doc") == d.id).map(|p| p.body).ok_or_else(no_point)
}
