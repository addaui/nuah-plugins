// SPDX-License-Identifier: Apache-2.0
//! Where foreign code may go: the plugin `@nuah/egress` says it, and `nuah-gate`, in a container of its own, holds the code to it.
mod allow;
mod gate;
mod http;
mod orders;
mod plugin;
mod swap;
pub use allow::public;
pub use gate::{Config, Gate, Internet, Net};
pub use orders::*;
pub use plugin::{lend, Egress, SOCKET};
pub use swap::{is_address, LONGEST, SHORTEST};
