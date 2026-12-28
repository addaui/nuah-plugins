// SPDX-License-Identifier: Apache-2.0
//! `nuah-hand` starts foreign code in rooms behind the light wall. It knows neither persons nor keys, and has no network of its own.
//! Whoever may speak to its socket decides what runs; what runs decides nothing.
#![cfg(target_os = "linux")]

mod collect;
mod disk;
mod hand;
pub mod orders;
mod room;
mod store;

pub use disk::count_if_asked;
pub use hand::{Config, Hand};
