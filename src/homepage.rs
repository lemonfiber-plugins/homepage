//! Homepage, told what it shows through the two files it reads in its configuration
//! directory: its services, grouped, and the widgets along its page.
//!
//! Each file is written as JSON, which is YAML as Homepage reads it, so serde quotes every
//! value and what is written reads back exactly. Every value is held to its grammar
//! before anything is written. The panel list each write came from is kept beside the
//! files, and a file that is neither the one last written nor the one the plugin ships
//! is someone's own: it is named in the refusal and never written over.
//!
//! Homepage builds its page from those files when it is told to, so it is told once they
//! are written and whenever it started again since.

pub mod building;
pub mod files;

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use lemonfiber_adapter_kit::endpoint::Endpoint;
use lemonfiber_adapter_kit::guarding::own;
use lemonfiber_adapter_kit::shared::{Shared, SharedName, Unshared};
use lemonfiber_ports::http::{Method, Request};
use lemonfiber_ports::service::{Failure, Panels, Showing};
use tokio::sync::Mutex;

use self::building::Built;
use self::files::{Refused, SERVICES, WIDGETS};

/// `$what` said of `$file`, named where it is one of these, as one fixed sentence.
macro_rules! of_file {
    ($file:expr, $what:literal) => {
        match $file {
            "services.yaml" => concat!("services.yaml", $what),
            "widgets.yaml" => concat!("widgets.yaml", $what),
            "lemonfiber-panels.json" => concat!("lemonfiber-panels.json", $what),
            _ => concat!("a file in Homepage's directory", $what),
        }
    };
}

/// What a failure names Homepage as.
pub const SERVICE: &str = "Homepage";

/// Where Homepage says it serves, which its health check asks.
pub const HEALTH: &str = "/";

/// The mode every file is written with: Homepage reads it, and only the adapter writes it.
const MODE: u32 = 0o644;

/// The panel list the files were last written from, beside them.
pub const WRITTEN: &str = "lemonfiber-panels.json";

/// The services file the plugin ships, which lemonfiber writes before Homepage first
/// starts.
const SHIPPED_SERVICES: &str = include_str!("../config/homepage/services.yaml");

/// The widgets file the plugin ships.
const SHIPPED_WIDGETS: &str = include_str!("../config/homepage/widgets.yaml");

/// One Homepage, told what to show through its configuration directory.
pub struct Homepage {
    directory: PathBuf,
    serving: Endpoint,
    built: Mutex<Built>,
}

impl Homepage {
    /// The Homepage whose configuration directory is shared at `directory`, serving HTTP at
    /// `serving`.
    #[must_use]
    pub fn at(directory: &Path, serving: Endpoint) -> Self {
        Self {
            directory: directory.to_path_buf(),
            serving,
            built: Mutex::default(),
        }
    }

    /// Whether Homepage's configuration directory is there to write and Homepage answers its front page
    /// with a success.
    pub async fn answers(&self) -> bool {
        let held = tokio::fs::metadata(&self.directory)
            .await
            .is_ok_and(|held| held.is_dir());
        held && self
            .serving
            .send(&asked(&self.serving))
            .await
            .is_ok_and(|answer| answer.is_success())
    }

    /// What `file` holds, or none where it is not there.
    async fn read(&self, file: &str) -> Result<Option<String>, Failure> {
        Shared::at(&self.directory)
            .read(&SharedName::new(file).map_err(unshared)?)
            .await
            .map_err(unshared)?
            .map(|bytes| {
                String::from_utf8(bytes).map_err(|_| refused(of_file!(file, " is not text")))
            })
            .transpose()
    }

    /// Write `contents` to `file` in Homepage's configuration directory, in one step.
    async fn put(&self, file: &str, contents: String) -> Result<(), Failure> {
        Shared::at(&self.directory)
            .write(
                &SharedName::new(file).map_err(unshared)?,
                contents.into_bytes(),
                MODE,
            )
            .await
            .map_err(unshared)
    }

    /// The panel list last written, or none where nothing was.
    async fn written(&self) -> Result<Option<Panels>, Failure> {
        self.read(WRITTEN)
            .await?
            .map(|text| {
                serde_json::from_str(&text)
                    .map_err(|_| refused("the panel list written could not be read"))
            })
            .transpose()
    }

    /// Write lemonfiber's own services file again where it is held in the form lemonfiber
    /// wrote before Homepage's pictures were the stack's, which has a browser ask another
    /// host for each. Any other file is left as it is.
    ///
    /// # Errors
    ///
    /// [`Failure`] where Homepage's configuration directory cannot be read or written.
    pub async fn brought_over(&self) -> Result<(), Failure> {
        let Some(held) = self.read(SERVICES).await? else {
            return Ok(());
        };
        if held == files::earlier_shipped(SHIPPED_SERVICES) {
            return self.put(SERVICES, SHIPPED_SERVICES.to_owned()).await;
        }
        let Some(written) = self.written().await? else {
            return Ok(());
        };
        let earlier = files::earlier(&written).map_err(uncarried)?;
        if held == earlier {
            let rendered = files::rendered(&written).map_err(uncarried)?;
            return self.put(SERVICES, rendered.services).await;
        }
        Ok(())
    }

    /// The first file that is someone's own: neither the one last written from
    /// `written`, nor the one the plugin ships, nor absent.
    async fn edited(&self, written: Option<&Panels>) -> Result<Option<&'static str>, Failure> {
        let expected = written
            .map(files::rendered)
            .transpose()
            .map_err(uncarried)?;
        for (file, shipped, ours) in [
            (
                SERVICES,
                SHIPPED_SERVICES,
                expected.as_ref().map(|one| one.services.as_str()),
            ),
            (
                WIDGETS,
                SHIPPED_WIDGETS,
                expected.as_ref().map(|one| one.widgets.as_str()),
            ),
        ] {
            let Some(held) = self.read(file).await? else {
                continue;
            };
            if held != shipped && Some(held.as_str()) != ours {
                return Ok(Some(file));
            }
        }
        Ok(None)
    }

    /// The panel list the files hold, or none of lemonfiber's where nothing was written.
    async fn held(&self) -> Result<Panels, Failure> {
        let written = self.written().await?;
        if let Some(file) = self.edited(written.as_ref()).await? {
            return Err(refused(of_file!(
                file,
                " was changed by hand, so what it shows is not lemonfiber's"
            )));
        }
        Ok(written.unwrap_or(Panels {
            groups: Vec::new(),
            widgets: Vec::new(),
            hosts: Vec::new(),
        }))
    }
}

/// A plain `GET` of its front page, which Homepage answers once it serves.
fn asked(serving: &Endpoint) -> Request {
    Request {
        method: Method::Get,
        url: serving.url(HEALTH),
        headers: Vec::new(),
        body: None,
        pinned: None,
        deadline: None,
    }
}

#[async_trait]
impl Showing for Homepage {
    async fn apply(&self, panels: &Panels) -> Result<(), Failure> {
        let rendered = files::rendered(panels).map_err(|why| uncarried(&why))?;
        let written = self.written().await?;
        if let Some(file) = self.edited(written.as_ref()).await? {
            return Err(refused(of_file!(
                file,
                " was changed by hand, so it is left as it is"
            )));
        }
        let record = serde_json::to_string(panels).unwrap_or_default();
        self.put(WRITTEN, record).await?;
        self.put(SERVICES, rendered.services).await?;
        self.put(WIDGETS, rendered.widgets).await?;
        if &self.held().await? != panels {
            return Err(refused("the panel list written reads back as another"));
        }
        self.rebuilt_in_time().await.ok();
        Ok(())
    }

    async fn panels(&self) -> Result<Panels, Failure> {
        let held = self.held().await?;
        match self.rebuilt_in_time().await {
            Ok(()) | Err(Failure::Unavailable { .. }) => Ok(held),
            Err(why) => Err(why),
        }
    }
}

/// A panel list holding what no file could carry, refused saying what it is and not the
/// value.
fn uncarried(why: &Refused) -> Failure {
    refused(match why {
        Refused::Address(_) => {
            "an address in the panel list is not http or https, or carries a part its place does not"
        }
        Refused::Icon(_) => "an icon in the panel list is neither a plain name nor an address",
        Refused::Unreached(_) => {
            "an entry's check is on a host the panel list does not name, and Homepage's server is let reach only the services on the stack's network"
        }
        Refused::Text(_) => {
            "a label in the panel list holds what Homepage would expand or a character no label carries"
        }
    })
}

/// A refusal for `why`, a sentence of the adapter's own.
fn refused(why: &'static str) -> Failure {
    Failure::Refused {
        service: SERVICE.to_owned(),
        detail: own(why),
    }
}

/// A file in Homepage's configuration directory that could not be reached: a link or
/// a file that is not plain is refused by name, and a directory that is not there to
/// read or write leaves Homepage unavailable.
fn unshared(why: Unshared) -> Failure {
    match why {
        Unshared::Failed(..) => Failure::Unavailable {
            service: SERVICE.to_owned(),
        },
        Unshared::Large(file) => {
            refused(of_file!(file.as_str(), " is larger than the adapter reads"))
        }
        Unshared::Linked(file) | Unshared::Named(file) => {
            refused(of_file!(file.as_str(), " is a link or not a plain file"))
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
