//! Saved conversations: one JSON file each in `<profile>/Assistant/`.
use super::{Reply, ToolCall, ToolResult, Turn};
use serde_json::{Value, json};
use std::{io, path::Path, time::SystemTime};

/// Newest conversations kept; older files are removed when one is saved.
pub const KEPT: usize = 50;
const MAX_FILE: u64 = 32 << 20;

#[derive(Clone, Debug, PartialEq)]
pub struct Thread {
    /// Milliseconds since 1970 when it began; also its file name.
    pub id: u64,
    pub title: String,
    pub turns: Vec<Turn>,
}

impl Thread {
    /// `text` is the operator's first message.
    pub fn new(text: &str) -> Self {
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
        let line = text.trim().lines().next().unwrap_or("");
        let mut title: String = line.chars().take(60).collect();
        if title.len() < line.len() {
            title.push('…');
        }
        Self {
            id: now.map_or(0, |t| t.as_millis() as u64),
            title,
            turns: Vec::new(),
        }
    }
}

fn encode(turn: &Turn) -> Value {
    match turn {
        Turn::User(text) => json!({ "user": text }),
        Turn::Assistant(reply) => json!({
            "assistant": reply.text, "raw": reply.raw, "origin": reply.origin,
            "calls": reply.calls.iter().map(|call| {
                let (input, problem) = match &call.input {
                    Ok(input) => (input.clone(), Value::Null),
                    Err(problem) => (Value::Null, problem.as_str().into()),
                };
                json!({ "id": call.id, "name": call.name, "input": input, "problem": problem })
            }).collect::<Vec<_>>(),
        }),
        Turn::Results(results) => json!({
            "results": results.iter().map(|r| {
                json!({ "id": r.id, "output": r.output, "failed": r.failed })
            }).collect::<Vec<_>>(),
        }),
    }
}

fn decode(value: &Value) -> Option<Turn> {
    let text = |value: &Value| value.as_str().map(str::to_owned);
    if let Some(user) = value.get("user") {
        return text(user).map(Turn::User);
    }
    if let Some(results) = value.get("results") {
        let results = results.as_array()?.iter().map(|r| {
            Some(ToolResult {
                id: text(&r["id"])?,
                output: text(&r["output"])?,
                failed: r["failed"].as_bool()?,
            })
        });
        return results.collect::<Option<_>>().map(Turn::Results);
    }
    let calls = value["calls"].as_array()?.iter().map(|call| {
        Some(ToolCall {
            id: text(&call["id"])?,
            name: text(&call["name"])?,
            input: match text(&call["problem"]) {
                Some(problem) => Err(problem),
                None => Ok(call["input"].clone()),
            },
        })
    });
    Some(Turn::Assistant(Reply {
        text: text(&value["assistant"])?,
        calls: calls.collect::<Option<_>>()?,
        raw: value["raw"].clone(),
        origin: text(&value["origin"])?,
    }))
}

pub fn save(profile: &Path, thread: &Thread) -> io::Result<()> {
    let folder = profile.join("Assistant");
    std::fs::create_dir_all(&folder)?;
    let value = json!({
        "title": thread.title,
        "turns": thread.turns.iter().map(encode).collect::<Vec<_>>(),
    });
    let temporary = folder.join(format!("{}.tmp", thread.id));
    std::fs::write(&temporary, serde_json::to_vec(&value)?)?;
    std::fs::rename(temporary, folder.join(format!("{}.json", thread.id)))?;
    for old in ids(profile).into_iter().skip(KEPT) {
        delete(profile, old)?;
    }
    Ok(())
}

/// Newest first.
fn ids(profile: &Path) -> Vec<u64> {
    let mut ids: Vec<u64> = std::fs::read_dir(profile.join("Assistant"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name();
            name.to_str()?.strip_suffix(".json")?.parse().ok()
        })
        .collect();
    ids.sort_unstable_by(|a, b| b.cmp(a));
    ids
}

pub fn load(profile: &Path, id: u64) -> Option<Thread> {
    let path = profile.join("Assistant").join(format!("{id}.json"));
    if std::fs::metadata(&path).ok()?.len() > MAX_FILE {
        return None;
    }
    let value: Value = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    let turns = value["turns"].as_array()?.iter().map(decode);
    Some(Thread {
        id,
        title: value["title"].as_str()?.to_owned(),
        turns: turns.collect::<Option<_>>()?,
    })
}

/// Ids and titles, newest first; unreadable files are left out.
pub fn list(profile: &Path) -> Vec<(u64, String)> {
    ids(profile)
        .into_iter()
        .filter_map(|id| load(profile, id).map(|thread| (id, thread.title)))
        .collect()
}

pub fn delete(profile: &Path, id: u64) -> io::Result<()> {
    std::fs::remove_file(profile.join("Assistant").join(format!("{id}.json")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversations_round_trip_are_listed_and_pruned() {
        let dir = tempfile::tempdir().unwrap();
        let mut thread = Thread::new("Add a song\nplease");
        assert_eq!(thread.title, "Add a song");
        thread.turns = vec![
            Turn::User("Add a song".into()),
            Turn::Assistant(Reply {
                text: "ok".into(),
                calls: vec![
                    ToolCall {
                        id: "1".into(),
                        name: "a".into(),
                        input: Ok(json!({ "x": 1 })),
                    },
                    ToolCall {
                        id: "2".into(),
                        name: "b".into(),
                        input: Err("bad".into()),
                    },
                ],
                raw: json!([{ "type": "text" }]),
                origin: "o".into(),
            }),
            Turn::Results(vec![ToolResult {
                id: "1".into(),
                output: "done".into(),
                failed: false,
            }]),
        ];
        save(dir.path(), &thread).unwrap();
        assert_eq!(load(dir.path(), thread.id), Some(thread.clone()));
        std::fs::write(dir.path().join("Assistant/5.json"), "{").unwrap();
        assert_eq!(list(dir.path()), [(thread.id, "Add a song".to_owned())]);
        for id in 0..KEPT as u64 + 3 {
            let old = Thread {
                id: id + 100,
                ..thread.clone()
            };
            save(dir.path(), &old).unwrap();
        }
        assert_eq!(list(dir.path()).len(), KEPT);
        delete(dir.path(), thread.id).unwrap();
        assert_eq!(load(dir.path(), thread.id), None);
    }
}
