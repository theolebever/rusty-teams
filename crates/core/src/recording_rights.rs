use chatsvc::RecordingPolicy;

use crate::engine::SyncEngine;
use crate::error::Result;
use crate::remote::Remote;

impl<R: Remote> SyncEngine<R> {
    pub async fn recording_policy(&self) -> Result<RecordingPolicy> {
        self.remote.recording_policy().await
    }

    pub async fn allow_priority_messages(&self) -> Result<bool> {
        self.remote.allow_priority_messages().await
    }

    /// The signed-in user's tenant (Rune's recording rights).
    pub async fn own_tenant_id(&self) -> Result<String> {
        self.my_tenant_id().await
    }
}
