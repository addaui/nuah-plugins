// SPDX-License-Identifier: Apache-2.0
//! A voice and an engine that need no network.
use crate::*;
use base64::{engine::general_purpose::STANDARD, Engine};

pub struct SpeakFake;
impl Plugin for SpeakFake {
    fn manifest(&self) -> Manifest {
        manifest(json!({
            "id": "@nuah/speak-fake", "version": "0.1.0", "name": "Voice (pretend)", "namespaces": ["speak-fake"],
            "description": "A voice that needs no network and says nothing, for trying things out and for tests",
            "requires": {"extension_points": ["speak.voice@^1"]},
            "provides": [{"extension_point": "speak.voice", "operations": ["speak-fake.run"], "data": {"id": "silence", "title": {"en": "Silence", "ar": "صمت"}, "op": "speak-fake.run"}}],
            "permissions": {"speak-fake.run": {"description": "Used by @nuah/speak itself", "default": ["plugin:@nuah/speak"]}},
            "operations": {"speak-fake.run": {"kind": "outbound", "permission": "speak-fake.run", "description": "A short silence",
                "input": {"type": "object", "required": ["text"], "additionalProperties": false, "properties": {"text": {"type": "string"}, "voice": {"type": "string"}}},
                "output": {"type": "object", "required": ["mime", "data"], "properties": {"mime": {"type": "string"}, "data": {"type": "string"}}}}}
        }))
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("speak.voice", |_, _| Ok(json!({"ready": true})));
        b.outbound("speak-fake.run", |_, _| Ok(json!({"mime": "audio/wav", "data": STANDARD.encode(silence())})));
    }
}

/// A sound of no length: the 44 bytes a WAV begins with.
fn silence() -> Vec<u8> {
    let mut w = b"RIFF\x24\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0".to_vec();
    w.extend_from_slice(&8000u32.to_le_bytes());
    w.extend_from_slice(&16000u32.to_le_bytes());
    w.extend_from_slice(b"\x02\0\x10\0data\0\0\0\0");
    w
}

pub struct TranscribeFake;
impl Plugin for TranscribeFake {
    fn manifest(&self) -> Manifest {
        manifest(json!({
            "id": "@nuah/transcribe-fake", "version": "0.1.0", "name": "Speech to text (pretend)", "namespaces": ["transcribe-fake"],
            "description": "Hears the same in every sound, without a network, for trying things out and for tests",
            "requires": {"extension_points": ["transcribe.engine@^1"]},
            "provides": [{"extension_point": "transcribe.engine", "operations": ["transcribe-fake.run"], "data": {"id": "pretend", "title": {"en": "Pretend", "ar": "تجريبي"}, "op": "transcribe-fake.run"}}],
            "permissions": {"transcribe-fake.run": {"description": "Used by @nuah/transcribe itself", "default": ["plugin:@nuah/transcribe"]}},
            "operations": {"transcribe-fake.run": {"kind": "outbound", "permission": "transcribe-fake.run", "description": "Says how large the sound is",
                "input": {"type": "object", "required": ["mime", "data", "name"], "additionalProperties": false, "properties": {"mime": {"type": "string"}, "data": {"type": "string"}, "name": {"type": "string"}}},
                "output": {"type": "object", "required": ["text"], "properties": {"text": {"type": "string"}}}}}
        }))
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("transcribe.engine", |_, _| Ok(json!({"ready": true})));
        b.outbound("transcribe-fake.run", |_, i| {
            let size = STANDARD.decode(text(&i, "data")).map_err(|_| Error::invalid("data", "is not base64"))?.len();
            Ok(json!({"text": format!("this is a sound ({size} bytes)")}))
        });
    }
}
