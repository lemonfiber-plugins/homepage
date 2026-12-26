use std::sync::{Arc, Mutex};

use lemonfiber_adapter_kit::endpoint::Endpoint;
use lemonfiber_ports::http::{Http, Request, Response, Unreachable};
use lemonfiber_ports::service::{Failure, Showing};

use super::super::tests::{panels, Directory};
use super::super::{Homepage, SERVICE};
use super::{AWAY, EVERY, HASH, REBUILD, WITHIN};
use crate::adapter::{ANSWERED_AS, SERVING};

/// How Homepage takes what it is asked.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Taking {
    /// It answers.
    #[default]
    Answers,
    /// Nothing is there to answer.
    Away,
    /// It takes a rebuild and never answers it.
    Hangs,
}

/// Homepage answering its hash and what it answers a rebuild with, as `taking` says it
/// takes them, and every path it was asked.
struct Building {
    taking: Mutex<Taking>,
    hash: Mutex<String>,
    rebuild: Mutex<(u16, String)>,
    asked: Mutex<Vec<String>>,
}

impl Building {
    fn answering(status: u16, body: &str) -> Arc<Self> {
        Arc::new(Self {
            taking: Mutex::default(),
            hash: Mutex::new("first".to_owned()),
            rebuild: Mutex::new((status, body.to_owned())),
            asked: Mutex::new(Vec::new()),
        })
    }

    fn takes(&self, taking: Taking) {
        if let Ok(mut held) = self.taking.lock() {
            *held = taking;
        }
    }

    fn started_again(&self) {
        if let Ok(mut hash) = self.hash.lock() {
            hash.push_str(", again");
        }
    }

    fn builds(&self) {
        if let Ok(mut rebuild) = self.rebuild.lock() {
            *rebuild = (200, r#"{"revalidated":true}"#.to_owned());
        }
    }

    fn rebuilds(&self) -> usize {
        self.asked
            .lock()
            .map(|asked| asked.iter().filter(|path| *path == REBUILD).count())
            .unwrap_or_default()
    }
}

#[async_trait::async_trait]
impl Http for Building {
    async fn send(&self, request: &Request) -> Result<Response, Unreachable> {
        let path = request.url.strip_prefix(SERVING).unwrap_or_default();
        let hosted = request
            .headers
            .iter()
            .any(|(name, value)| name == "host" && value == ANSWERED_AS);
        if let Ok(mut asked) = self.asked.lock() {
            asked.push(path.to_owned());
        }
        let taking = self.taking.lock().map(|held| *held).unwrap_or_default();
        if taking == Taking::Away {
            return Err(Unreachable::once(&request.url, "connection refused"));
        }
        if taking == Taking::Hangs && path == REBUILD {
            std::future::pending::<()>().await;
        }
        let (status, body) = match path {
            _ if !hosted => (400, r#"{"error":"Host validation failed."}"#.to_owned()),
            HASH => (
                200,
                serde_json::json!({ "hash": self.hash.lock().map(|hash| hash.clone()).unwrap_or_default() })
                    .to_string(),
            ),
            _ => self
                .rebuild
                .lock()
                .map(|rebuild| rebuild.clone())
                .unwrap_or_default(),
        };
        Ok(Response {
            status,
            headers: Vec::new(),
            body,
        })
    }
}

fn homepage(directory: &Directory, building: &Arc<Building>) -> Homepage {
    let http: Arc<dyn Http> = Arc::<Building>::clone(building);
    Homepage::at(&directory.0, Endpoint::new(http, SERVING, SERVICE))
}

#[tokio::test]
async fn the_page_is_built_once_until_what_it_is_built_from_changes() {
    let directory = Directory::shipped("built-once");
    let building = Building::answering(200, "{}");
    let homepage = homepage(&directory, &building);

    assert!(homepage.rebuilt().await.is_ok());
    assert!(homepage.rebuilt().await.is_ok());
    assert_eq!(building.rebuilds(), 1);

    building.started_again();
    assert!(homepage.rebuilt().await.is_ok());
    assert_eq!(building.rebuilds(), 2);
}

#[tokio::test(start_paused = true)]
async fn a_homepage_started_again_has_its_page_built_with_nobody_asking() {
    let directory = Directory::shipped("kept-built");
    let building = Building::answering(200, "{}");
    let homepage = homepage(&directory, &building);

    let _ = tokio::time::timeout(EVERY / 2, homepage.kept_built()).await;
    assert_eq!(building.rebuilds(), 1);

    building.started_again();
    let _ = tokio::time::timeout(EVERY * 2, homepage.kept_built()).await;
    assert_eq!(building.rebuilds(), 2);
}

#[tokio::test(start_paused = true)]
async fn a_homepage_that_is_away_is_asked_sooner_and_built_once_it_is_back() {
    let directory = Directory::shipped("away");
    let building = Building::answering(200, "{}");
    let homepage = homepage(&directory, &building);
    building.takes(Taking::Away);

    let back = async {
        tokio::time::sleep(AWAY / 2).await;
        building.takes(Taking::Answers);
        tokio::time::sleep(AWAY).await;
    };
    tokio::select! {
        () = homepage.kept_built() => {}
        () = back => {}
    }

    assert_eq!(building.rebuilds(), 1);
}

#[tokio::test]
async fn panels_applied_are_built_into_the_page() {
    let directory = Directory::shipped("applied-built");
    let building = Building::answering(200, "{}");

    assert!(homepage(&directory, &building)
        .apply(&panels())
        .await
        .is_ok());

    assert_eq!(building.rebuilds(), 1);
}

#[tokio::test]
async fn a_refused_rebuild_leaves_what_was_written_and_is_said_when_the_panels_are_read() {
    let directory = Directory::shipped("unbuilt");
    let building = Building::answering(500, "Error revalidating");
    let homepage = homepage(&directory, &building);

    assert!(homepage.apply(&panels()).await.is_ok());
    let read = homepage.panels().await;
    assert!(
        matches!(&read, Err(Failure::Refused { detail, .. }) if detail.contains("HTTP 500: Error revalidating")),
        "{read:?}"
    );

    building.builds();
    assert_eq!(homepage.panels().await.ok(), Some(panels()));
}

#[tokio::test(start_paused = true)]
async fn a_rebuild_that_never_ends_holds_up_neither_a_write_nor_a_read_past_its_bound() {
    let directory = Directory::shipped("hung");
    let building = Building::answering(200, "{}");
    let homepage = homepage(&directory, &building);
    building.takes(Taking::Hangs);
    let asked = tokio::time::Instant::now();

    assert!(homepage.apply(&panels()).await.is_ok());
    assert!(asked.elapsed() < WITHIN * 2, "{:?}", asked.elapsed());

    let asked = tokio::time::Instant::now();
    let read = homepage.panels().await;
    assert!(asked.elapsed() < WITHIN * 2, "{:?}", asked.elapsed());
    assert!(
        matches!(&read, Err(Failure::Refused { detail, .. }) if detail.contains("did not finish")),
        "{read:?}"
    );
}
