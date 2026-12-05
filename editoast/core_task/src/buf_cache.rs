use std::sync::Arc;
use tokio_stream::wrappers::UnboundedReceiverStream;
use tracing::Instrument as _;

/// Writes into the cache in batches
pub struct BufCacheWriter {
    pub cache_write_tx: Arc<tokio::sync::mpsc::UnboundedSender<(String, serde_json::Value)>>,
}

impl BufCacheWriter {
    pub fn new(vk_client: Arc<cache::Client>, cache_write_cache_size: usize) -> Self {
        // It opens a channel that will be dropped when the BufCacheWriter will be dropped
        // This will close the UnboundedReceiverStream in a separate tokio task and finish the work
        use futures::StreamExt as _;
        let (cache_write_tx, cache_write_rx) = tokio::sync::mpsc::unbounded_channel();
        // 'write_cache' task, writes input key-value pairs to cache, logging errors
        tokio::spawn(
            UnboundedReceiverStream::new(cache_write_rx)
                .chunks(cache_write_cache_size)
                .for_each_concurrent(None, move |buffer| {
                    let vk_client = vk_client.clone();
                    async move {
                        let mut vkconn = vk_client.get_connection().await.unwrap();
                        if let Err(e) = vkconn.json_set_bulk(buffer).await {
                            tracing::error!(?e, "task stream: cache write failure")
                        }
                    }
                })
                .in_current_span(),
        );

        Self {
            cache_write_tx: Arc::new(cache_write_tx),
        }
    }

    pub fn write(&self, cache_key: String, serialized: serde_json::Value) {
        let _ = self.cache_write_tx.send((cache_key, serialized));
    }
}
