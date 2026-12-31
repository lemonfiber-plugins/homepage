//! Homepage's page, built again whenever what it is built from changed.
//!
//! Homepage's image holds a page built with no configuration, and Homepage serves it to a
//! browser it has not met until it is told to build the page again. The hash Homepage
//! answers covers its configuration files and when it started, so one that differs from
//! the hash the page was last built at says the page may be the image's or an older one.

use std::time::Duration;

use lemonfiber_adapter_kit::guarding::Part;
use lemonfiber_ports::http::{Method, Request};
use lemonfiber_ports::service::Failure;
use serde::Deserialize;

use super::{refused_saying, Homepage};
use crate::adapter::ANSWERED_AS;

/// What Homepage answers the hash of its configuration files and its start at.
pub const HASH: &str = "/api/hash";

/// What Homepage builds its page again on.
pub const REBUILD: &str = "/api/revalidate";

/// How often Homepage is asked whether its page is to be built again.
pub const EVERY: Duration = Duration::from_secs(5);

/// How soon Homepage is asked again where it did not answer: one that is away may come
/// back with the page its image holds.
pub const AWAY: Duration = Duration::from_secs(1);

/// How long a call of the core's waits for the page, one being built already included:
/// short of the fifteen seconds the core gives a call, so what was written is answered.
pub const WITHIN: Duration = Duration::from_secs(8);

/// What is said where Homepage refuses to build its page.
const NOT_BUILT: &str =
    "Homepage did not build its page again, so a new browser may be shown another";

/// The page as this adapter last had it built.
#[derive(Debug, Default)]
pub(super) struct Built {
    /// The hash it was built at, or none where this adapter had none built.
    hash: Option<String>,
    /// Whether Homepage refused to build it last.
    refused: bool,
}

/// What Homepage answers at [`HASH`].
#[derive(Deserialize)]
struct Hashed {
    hash: String,
}

impl Homepage {
    /// Have Homepage build its page again, where what it is built from changed since this
    /// adapter last had it built. That it was refused is written to the log once, until one is
    /// built.
    ///
    /// # Errors
    ///
    /// [`Failure::Unavailable`] where Homepage does not answer, and [`Failure::Refused`]
    /// saying what it answered where it does not build the page.
    pub async fn rebuilt(&self) -> Result<(), Failure> {
        let mut built = self.built.lock().await;
        match self.built_at(built.hash.as_deref()).await {
            Ok(hash) => {
                *built = Built {
                    hash: Some(hash),
                    refused: false,
                };
                Ok(())
            }
            Err(why @ Failure::Refused { .. }) => {
                if !built.refused {
                    eprintln!("homepage-adapter: {NOT_BUILT}");
                }
                built.refused = true;
                Err(self.serving.refused_after(NOT_BUILT, &why))
            }
            Err(why) => Err(why),
        }
    }

    /// [`Self::rebuilt`], waited on no longer than [`WITHIN`].
    ///
    /// # Errors
    ///
    /// What [`Self::rebuilt`] answers, and [`Failure::Refused`] where it was not done by
    /// then.
    pub(super) async fn rebuilt_in_time(&self) -> Result<(), Failure> {
        tokio::time::timeout(WITHIN, self.rebuilt())
            .await
            .unwrap_or_else(|_| {
                Err(refused_saying(&[
                    Part::Own("Homepage did not finish building its page again within "),
                    Part::Number(WITHIN.as_secs()),
                    Part::Own(" seconds, so a new browser may be shown another"),
                ]))
            })
    }

    /// Have the page built again now and whenever what it is built from changes, for as
    /// long as this is waited on.
    pub async fn kept_built(&self) {
        loop {
            let next = match self.rebuilt().await {
                Err(Failure::Unavailable { .. }) => AWAY,
                Ok(()) | Err(_) => EVERY,
            };
            tokio::time::sleep(next).await;
        }
    }

    /// The hash the page is built at, having had it built where that is not `last`.
    async fn built_at(&self, last: Option<&str>) -> Result<String, Failure> {
        let answer = self.serving.send(&self.called(HASH)).await?;
        let Hashed { hash } = self
            .serving
            .decode(&answer, "the hash of what the page is built from")?;
        if last != Some(hash.as_str()) {
            let answer = self.serving.send(&self.called(REBUILD)).await?;
            self.serving.expect_success(&answer)?;
        }
        Ok(hash)
    }

    /// A `GET` of `path` in Homepage's API, under a host it answers whatever hosts the
    /// operator allowed.
    fn called(&self, path: &str) -> Request {
        Request {
            method: Method::Get,
            url: self.serving.url(path),
            headers: vec![("host".to_owned(), ANSWERED_AS.to_owned())],
            body: None,
            pinned: None,
            deadline: None,
        }
    }
}

#[cfg(test)]
mod tests;
