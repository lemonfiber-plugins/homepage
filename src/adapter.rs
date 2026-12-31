//! What this adapter says it is, and the kit that serves its contract.

use std::sync::Arc;

use lemonfiber_adapter_kit::{Kit, Readiness};
use lemonfiber_contract::adapter::{About, Release, Statement};
use lemonfiber_contract::capabilities::dashboard;
use lemonfiber_contract::Spoken;

use crate::homepage::Homepage;

/// Where Homepage's configuration directory is, in the adapter's container, which the
/// adapter shares.
pub const ADDRESS: &str = "/homepage";

/// Where Homepage answers HTTP, by its service id and the port it listens on.
pub const SERVING: &str = "http://homepage:3000";

/// The host Homepage's API is asked under: its own loopback name at the port it listens
/// on, which it answers whatever `HOMEPAGE_ALLOWED_HOSTS` holds, as it does no service id.
pub const ANSWERED_AS: &str = "localhost:3000";

/// The upstream this adapter fronts, as its project names itself.
pub const UPSTREAM: &str = "Homepage";

include!(concat!(env!("OUT_DIR"), "/fronted.rs"));

/// The minor of `dashboard.show` this adapter knows every operation and field up to.
const DASHBOARD_SHOW_MINOR: u32 = 0;

/// Each contract this adapter speaks, offering every operation of it.
const SPEAKS: &[Spoken] = &[dashboard::show::speaking(DASHBOARD_SHOW_MINOR)];

/// What this adapter states of itself: what it speaks and offers, and the release it supports.
fn statement() -> Statement {
    Statement {
        speaks: SPEAKS,
        upstream: UPSTREAM,
        releases: vec![Release {
            version: RELEASE.to_owned(),
            digest: DIGEST.to_owned(),
        }],
    }
}

/// What this adapter says it is.
#[must_use]
pub fn about() -> About {
    statement().about()
}

/// The contract, served from `homepage` under `key`, ready while Homepage's configuration
/// directory is there to write and Homepage answers.
#[must_use]
pub fn kit(key: String, homepage: Arc<Homepage>) -> Kit {
    let asked = Arc::clone(&homepage);
    let ready: Readiness = Arc::new(move || {
        let asked = Arc::clone(&asked);
        Box::pin(async move { asked.answers().await })
    });
    Kit::new(key, statement())
        .ready_when(ready)
        .serving(dashboard::show::served(homepage))
}

#[cfg(test)]
mod tests;
