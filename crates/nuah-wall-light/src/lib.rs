// SPDX-License-Identifier: Apache-2.0
//! The light wall, in two halves. The plugin `@nuah/wall-light` fills the point `walls.wall`. `nuah-hand`, in a container of its own, starts
//! foreign code in rooms: it knows neither persons nor keys, and has no network of its own. Whoever may speak to its socket decides what
//! runs; what runs decides nothing.

#[cfg(target_os = "linux")]
mod collect;
#[cfg(target_os = "linux")]
mod disk;
#[cfg(target_os = "linux")]
mod hand;
pub mod orders;
mod plugin;
#[cfg(target_os = "linux")]
mod room;
#[cfg(target_os = "linux")]
mod store;

#[cfg(target_os = "linux")]
pub use disk::count_if_asked;
#[cfg(target_os = "linux")]
pub use hand::{Config, Hand};
pub use plugin::WallLight;
