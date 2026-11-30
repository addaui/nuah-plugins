// SPDX-License-Identifier: Apache-2.0
//! `@nuah/files-db`: the first provider of `files.store`, pieces kept as the person's own documents in the data Port.
use nuah_kernel::*;
use serde_json::{json, Value};

const PIECES: &str = "files-db.pieces";

pub struct FilesDb;

impl Plugin for FilesDb {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({
            "id": "@nuah/files-db", "version": "0.1.0", "name": "Files in the database", "namespaces": ["files-db"],
            "description": "Keeps the pieces of files in the database. Swap for a disk or bucket provider for big instances.",
            "requires": {"extension_points": ["files.store@^1"]},
            "provides": [{"extension_point": "files.store"}],
            "data": {"schema": {"version": 1, "collections": {
                "files-db.pieces": {"type": "object", "per_subject": true, "required": ["data"], "properties": {"data": {"type": "string"}}}}}}
        }))
        .expect("the files-db manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        b.provide("files.store", |tx, i| {
            let id = i["id"].as_str().unwrap_or("").to_string();
            match i["action"].as_str().unwrap_or("") {
                "put" => {
                    tx.put(PIECES, &id, json!({"data": i["data"]}), Expect::Any)?;
                    Ok(json!({}))
                }
                "get" => {
                    let kept: Value = tx.get(PIECES, &id)?.filter(|d| !d.deleted).map(|d| d.body["data"].clone()).ok_or_else(|| Error::not_found("file"))?;
                    Ok(json!({"data": kept}))
                }
                "delete" => {
                    tx.delete(PIECES, &id)?;
                    Ok(json!({}))
                }
                _ => Err(Error::invalid("action", "is not put, get or delete")),
            }
        });
    }
}
