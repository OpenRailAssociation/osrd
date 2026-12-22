use std::sync::Arc;
use std::time::Duration;

use deadpool_redis::Pool;
use deadpool_redis::PoolError;
use deadpool_redis::Runtime;
use tracing::Instrument as _;
use tracing::debug_span;
use url::Url;

use crate::connection::Connection;
use crate::connection::ConnectionInner;

pub struct Client {
    inner: ClientInner,
    app_version: Arc<str>,
}

pub enum ClientInner {
    Tokio(Pool, Duration),
    /// This doesn't cache anything. It has no backend.
    NoCache,
    #[cfg(feature = "mock")]
    Mock(redis_test::MockRedisConnection),
}

#[derive(Clone)]
pub enum Config {
    /// Disables caching. This should not be used in production.
    NoCache,
    Valkey {
        url: Url,
        response_timeout: Duration,
        pool_size: usize,
    },
}

impl Client {
    pub fn app_version(&self) -> &str {
        &self.app_version
    }

    pub fn new(config: Config, app_version: &str) -> Self {
        Self {
            app_version: Arc::from(app_version),
            inner: match config {
                Config::NoCache => ClientInner::NoCache,
                Config::Valkey {
                    url,
                    response_timeout,
                    pool_size,
                } => ClientInner::Tokio(
                    deadpool_redis::Config::from_url(url)
                        .builder()
                        .unwrap()
                        .runtime(Runtime::Tokio1)
                        .max_size(pool_size)
                        .wait_timeout(Some(std::time::Duration::from_millis(100)))
                        .build()
                        .unwrap(),
                    response_timeout,
                ),
            },
        }
    }

    #[cfg(feature = "mock")]
    pub fn new_mock(commands: Vec<crate::MockCmd>, app_version: &str) -> Self {
        Self {
            app_version: Arc::from(app_version),
            inner: ClientInner::Mock(redis_test::MockRedisConnection::new(commands)),
        }
    }

    #[tracing::instrument(skip_all)]
    pub async fn get_connection(&self) -> Result<Connection, PoolError> {
        match &self.inner {
            ClientInner::Tokio(pool, response_timeout) => Ok({
                let pool_status = pool.status();
                let pool_status_span = debug_span!(
                    "valkey.pool.get",
                    pool.size = pool_status.size,
                    pool.available = pool_status.available,
                    pool.waiting = pool_status.waiting
                );
                let mut connection = pool.get().instrument(pool_status_span).await?;
                connection.set_response_timeout(*response_timeout);
                Connection::new(ConnectionInner::Tokio(connection), self.app_version.clone())
            }),
            ClientInner::NoCache => Ok(Connection::new(
                ConnectionInner::NoCache,
                self.app_version.clone(),
            )),
            #[cfg(feature = "mock")]
            ClientInner::Mock(mock_conn) => Ok(Connection::new(
                ConnectionInner::Mock(mock_conn.clone()),
                self.app_version.clone(),
            )),
        }
    }

    /// Fetch data from the valkey cache for a vector of inputs
    ///
    /// Cache misses are returned as None
    pub async fn fetch_by_keys<Output>(&self, cache_keys: &[String]) -> Vec<Option<Output>>
    where
        Output: serde::de::DeserializeOwned + Send + Clone + 'static,
    {
        let mut vkconn = self.get_connection().await.unwrap();
        match vkconn.json_get_bulk::<_, Output>(cache_keys).await {
            Ok(cached_values) => cached_values,
            Err(e) => {
                tracing::error!(?e, "task stream: cache read error — computing task output");
                vec![None; cache_keys.len()]
            }
        }
    }
}
