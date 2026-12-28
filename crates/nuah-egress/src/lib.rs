// SPDX-License-Identifier: Apache-2.0
//! Where foreign code may go: the plugin `@nuah/egress` says it, and `nuah-gate`, in a container of its own, holds the code to it.
mod allow;
mod gate;
mod orders;
mod plugin;
pub use allow::public;
pub use gate::{Config, Gate, Internet, Net};
pub use orders::*;
pub use plugin::Egress;
