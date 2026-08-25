use std::hash::DefaultHasher;
use std::hash::Hash as _;
use std::hash::Hasher as _;

use core_client::AsCoreRequest as _;
use core_client::CoreClient;
use core_client::Headers;

use crate::Cachable;
use crate::Task;

impl<'a> Task for core_client::path_properties::PathPropertiesRequest<'a> {
    type Error = core_client::Error;
    type Context = CoreClient;

    const CACHE_READS_BATCH_SIZE: usize = 100; // adjust if needed

    async fn compute(self, ctx: Self::Context) -> Result<Self::Output, Self::Error> {
        self.fetch(&ctx, Headers::default()).await
    }
}

impl<'a> Cachable for core_client::path_properties::PathPropertiesRequest<'a> {
    type Output = core_client::path_properties::PathPropertiesResponse;
    fn key(&self, app_version: &str) -> String {
        let mut hasher = DefaultHasher::new();
        self.hash(&mut hasher);
        let req_hash = hasher.finish().to_string();
        format!("editoast.{app_version}.path_properties.{req_hash}")
    }
}
