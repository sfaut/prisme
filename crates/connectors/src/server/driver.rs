//! Driver of an engine reached over the network, written once over what
//! each engine gives (`ServerEngine`): the pendant of `files::FilesDriver`
//! for the engines held in files.
//!
//! A probe opens a connection, reads the identity of the server, then
//! closes it. A session opens a connection with the settings of its
//! options, reads the identity, then what the engine prepares for its
//! sessions (`ServerEngine::prepare`); a failure on the way closes the
//! connection before it is told.

use std::future::Future;
use std::marker::PhantomData;
use std::path::Path;

use futures_util::future::BoxFuture;

use super::{ServerTarget, SideLink};
use crate::api::{
    Capabilities, ConnectorError, Driver, Engine, FileFormat, Namespace, OpenOptions,
    ServerSettings, Session, Settings, SourceInfo, Target,
};

/// An engine reached over the network, as its driver sees it.
pub(crate) trait ServerEngine: Send + Sync + 'static {
    /// Connection of the engine, for its sessions and beside them.
    type Link: SideLink;
    /// What a session needs beyond the identity of the server, read once
    /// its connection is open.
    type Prepared: Send;

    /// The engine.
    const ENGINE: Engine;

    /// What the engine can do.
    fn capabilities() -> Capabilities;

    /// Namespace a session on the server of `settings` opens on, `None` if
    /// none.
    fn namespace(settings: &ServerSettings) -> Option<Namespace>;

    /// Opens a connection of a session with the settings of `target` and of
    /// `options`, its initialisation statements run.
    fn connect(
        target: &ServerTarget,
        options: &OpenOptions,
    ) -> impl Future<Output = Result<Self::Link, ConnectorError>> + Send;

    /// Identity of the server, read on an open connection.
    fn identity(
        link: &mut Self::Link,
    ) -> impl Future<Output = Result<SourceInfo, ConnectorError>> + Send;

    /// What a session needs beyond the identity, read on its connection.
    fn prepare(
        link: &mut Self::Link,
    ) -> impl Future<Output = Result<Self::Prepared, ConnectorError>> + Send;

    /// Session over the connection `link` opened with `target`, on the
    /// server of identity `info`.
    fn session(
        link: Self::Link,
        target: ServerTarget,
        info: SourceInfo,
        prepared: Self::Prepared,
    ) -> Box<dyn Session>;
}

/// Driver of the engine `E`, reached over the network.
pub(crate) struct ServerDriver<E> {
    /// The engine, known by its type only.
    engine: PhantomData<fn() -> E>,
}

impl<E> ServerDriver<E> {
    /// Driver of the engine `E`, for the registry (`drivers::of`).
    pub(crate) const fn new() -> Self {
        Self {
            engine: PhantomData,
        }
    }
}

impl<E> Default for ServerDriver<E> {
    fn default() -> Self {
        Self::new()
    }
}

impl<E: ServerEngine> Driver for ServerDriver<E> {
    fn engine(&self) -> Engine {
        E::ENGINE
    }

    fn capabilities(&self) -> Capabilities {
        E::capabilities()
    }

    fn namespace(&self, target: &Target) -> Option<Namespace> {
        match &target.settings {
            Settings::Server(server) => E::namespace(server),
            Settings::Files(_) => None,
        }
    }

    /// A server reads no file.
    fn file_reading(
        &self,
        _path: &Path,
        _format: FileFormat,
    ) -> Result<Vec<String>, ConnectorError> {
        Err(ConnectorError::Unsupported(
            "the reading of a file, on an engine that reads none,",
        ))
    }

    fn probe<'a>(
        &'a self,
        target: &'a Target,
    ) -> BoxFuture<'a, Result<SourceInfo, ConnectorError>> {
        Box::pin(async move {
            let options = OpenOptions::default();
            let target = ServerTarget::of(target, &options)?;
            let mut link = E::connect(&target, &options).await?;
            let info = E::identity(&mut link).await;
            link.close().await;
            info
        })
    }

    fn open<'a>(
        &'a self,
        target: &'a Target,
        options: OpenOptions,
    ) -> BoxFuture<'a, Result<Box<dyn Session>, ConnectorError>> {
        Box::pin(async move {
            let target = ServerTarget::of(target, &options)?;
            let mut link = E::connect(&target, &options).await?;
            let opened = async {
                let info = E::identity(&mut link).await?;
                let prepared = E::prepare(&mut link).await?;
                Ok::<_, ConnectorError>((info, prepared))
            }
            .await;
            match opened {
                Ok((info, prepared)) => Ok(E::session(link, target, info, prepared)),
                Err(error) => {
                    link.close().await;
                    Err(error)
                }
            }
        })
    }
}
