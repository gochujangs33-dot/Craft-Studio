//! App registry, install detection, process management and persisted launcher state.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{SystemTime, UNIX_EPOCH};

mod registry;
mod paths;
mod locations;
pub use locations::*;
mod executables;
mod install;
mod control;
mod process;
mod window;
mod state;
mod format;

#[allow(unused_imports)]
pub use registry::*;
#[allow(unused_imports)]
pub use paths::*;
pub use install::*;
#[allow(unused_imports)]
pub use control::{control_token, get_app_control_port, instance_control_port};
pub use process::Runner;
#[allow(unused_imports)]
pub use window::*;
#[allow(unused_imports)]
pub use state::*;
#[allow(unused_imports)]
pub use format::*;

#[cfg(test)]
/// Manual benchmark: `cargo test --release time_scan -- --ignored --nocapture`.
mod perf_probe {
    #[test]
    #[ignore]
    fn time_scan() {
        let reg = super::load_registry(std::path::Path::new(".."));
        let dist = std::path::Path::new("../dist");
        for _ in 0..3 {
            let t = std::time::Instant::now();
            let e = super::scan(&reg, &dist.join("apps"), dist, &dist.join("SavedFiles"), &Default::default());
            let mid = t.elapsed();
            let t2 = std::time::Instant::now();
            for x in &e { let _ = super::get_app_window_info(&[], &x.meta.name()); }
            println!("scan {} apps: {:?}; window lookup x{}: {:?}", e.len(), mid, e.len(), t2.elapsed());
        }
    }
}
