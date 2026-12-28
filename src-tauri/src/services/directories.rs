//! Carpetas con caché: lo guardado se enseña ya y se refresca por detrás.
//!
//! - Dos peticiones de la misma carpeta comparten una sola ejecución del addon.
//! - Si nadie espera ya el resultado, se para el addon.
//! - Lo que sale de preguntar algo al usuario (una búsqueda) se recuerda solo
//!   mientras VELA está abierto y no se refresca nunca por su cuenta.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::sync::{Semaphore, broadcast, watch};
use tokio_util::sync::CancellationToken;

use super::core::UiEvent;
use crate::database::{Database, now_millis};
use crate::errors::{Result, VelaError};
use crate::models::DirectoryPage;
use crate::providers::MediaProvider;

/// Addons en marcha a la vez porque el usuario los espera.
const MAX_INTERACTIVE: usize = 4;
const MAX_ANSWERED: usize = 60;

type Outcome = Option<Result<DirectoryPage>>;

#[derive(Clone)]
struct Flight {
    outcome: watch::Receiver<Outcome>,
    waiters: watch::Sender<usize>,
}

struct Waiter(watch::Sender<usize>);

impl Drop for Waiter {
    fn drop(&mut self) {
        self.0.send_modify(|count| *count -= 1);
    }
}

#[derive(Clone)]
pub struct Directories {
    database: Database,
    events: broadcast::Sender<UiEvent>,
    flights: Arc<Mutex<HashMap<String, Flight>>>,
    /// Respuestas a preguntas, de la más antigua a la más reciente.
    answered: Arc<Mutex<VecDeque<(String, DirectoryPage)>>>,
    interactive: Arc<Semaphore>,
    background: Arc<Semaphore>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Directories {
    pub fn new(database: Database, events: broadcast::Sender<UiEvent>) -> Self {
        Self {
            database,
            events,
            flights: Arc::default(),
            answered: Arc::default(),
            interactive: Arc::new(Semaphore::new(MAX_INTERACTIVE)),
            background: Arc::new(Semaphore::new(1)),
        }
    }

    /// Olvida lo recordado en memoria.
    pub fn clear(&self) {
        lock(&self.answered).clear();
    }

    pub async fn cached(&self, path: &str) -> Result<Option<DirectoryPage>> {
        let answered = lock(&self.answered)
            .iter()
            .find(|(known, _)| known == path)
            .map(|(_, page)| page.clone());
        if answered.is_some() {
            return Ok(answered);
        }
        Ok(self
            .database
            .cached_directory(path)
            .await?
            .map(|cached| DirectoryPage {
                items: cached.items,
                fetched_at: cached.fetched_at,
                stale: false,
                interactive: false,
            }))
    }

    pub async fn browse(
        &self,
        provider: Arc<dyn MediaProvider>,
        path: &str,
        refresh: bool,
        ttl: Duration,
        cancel: CancellationToken,
    ) -> Result<DirectoryPage> {
        if !refresh && let Some(mut page) = self.cached(path).await? {
            let age = now_millis().saturating_sub(page.fetched_at);
            page.stale =
                !page.interactive && u128::try_from(age).unwrap_or_default() > ttl.as_millis();
            if page.stale {
                self.join(provider, path, false);
            }
            return Ok(page);
        }
        let (mut outcome, _waiter) = self.join(provider, path, true);
        tokio::select! {
            () = cancel.cancelled() => Err(VelaError::Cancelled),
            ready = outcome.wait_for(Option::is_some) => match ready {
                Ok(ready) => ready.clone().unwrap_or(Err(VelaError::Cancelled)),
                Err(_) => Err(VelaError::Cancelled),
            },
        }
    }

    /// Se suma a la petición en curso de esa carpeta o empieza una.
    fn join(
        &self,
        provider: Arc<dyn MediaProvider>,
        path: &str,
        awaited: bool,
    ) -> (watch::Receiver<Outcome>, Option<Waiter>) {
        let mut flights = lock(&self.flights);
        let (flight, sender) = match flights.get(path).cloned() {
            Some(flight) => (flight, None),
            None => {
                let (sender, outcome) = watch::channel(None);
                let flight = Flight {
                    outcome,
                    waiters: watch::Sender::new(0),
                };
                flights.insert(path.to_owned(), flight.clone());
                (flight, Some(sender))
            }
        };
        let waiter = awaited.then(|| {
            flight.waiters.send_modify(|count| *count += 1);
            Waiter(flight.waiters.clone())
        });
        drop(flights);
        if let Some(sender) = sender {
            let (service, path) = (self.clone(), path.to_owned());
            let waiters = flight.waiters.clone();
            tokio::spawn(async move {
                let outcome = service.fetch(provider, &path, !awaited, &waiters).await;
                let mut flights = lock(&service.flights);
                // Si se abandonó, puede haber ya otra petición en su lugar.
                if flights
                    .get(&path)
                    .is_some_and(|flight| flight.waiters.same_channel(&waiters))
                {
                    flights.remove(&path);
                }
                drop(flights);
                sender.send_replace(Some(outcome));
            });
        }
        (flight.outcome, waiter)
    }

    /// Termina cuando ya no espera nadie. Se decide con el mapa bloqueado para
    /// que nadie pueda sumarse justo en medio.
    async fn abandoned(&self, path: &str, waiters: &watch::Sender<usize>) {
        let mut count = waiters.subscribe();
        loop {
            if count.wait_for(|count| *count == 0).await.is_err() {
                return;
            }
            let mut flights = lock(&self.flights);
            if *waiters.borrow() == 0 {
                flights.remove(path);
                return;
            }
        }
    }

    async fn fetch(
        &self,
        provider: Arc<dyn MediaProvider>,
        path: &str,
        quiet: bool,
        waiters: &watch::Sender<usize>,
    ) -> Result<DirectoryPage> {
        let queue = if quiet {
            &self.background
        } else {
            &self.interactive
        };
        let request = async {
            let _permit = queue.acquire().await.map_err(|_| VelaError::Cancelled)?;
            provider.browse(path, quiet).await
        };
        let listing = if quiet {
            request.await?
        } else {
            // Al soltar `request` se para el addon.
            tokio::select! {
                listing = request => listing?,
                () = self.abandoned(path, waiters) => return Err(VelaError::Cancelled),
            }
        };
        if listing.interactive {
            // Lo que había que preguntar en silencio no vale como contenido.
            if quiet {
                return Err(VelaError::Cancelled);
            }
            let page = DirectoryPage {
                items: listing.items,
                fetched_at: now_millis(),
                stale: false,
                interactive: true,
            };
            let mut answered = lock(&self.answered);
            answered.retain(|(known, _)| known != path);
            answered.push_back((path.to_owned(), page.clone()));
            if answered.len() > MAX_ANSWERED {
                answered.pop_front();
            }
            return Ok(page);
        }
        let fetched_at = self.database.store_directory(path, &listing.items).await?;
        if quiet {
            self.events
                .send(UiEvent::DirectoryUpdated {
                    path: path.to_owned(),
                })
                .ok();
        }
        Ok(DirectoryPage {
            items: listing.items,
            fetched_at,
            stale: false,
            interactive: false,
        })
    }
}
