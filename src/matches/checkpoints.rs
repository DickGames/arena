//! Each checkpoint is a full snapshot with a cumulative, contiguous input acknowledgement.
//! Keep at most one write in flight and the latest unsaved snapshot for this match.
use super::persistence::MatchWrites;
use anyhow::Result;
use serde_json::Value;
use tokio::task::JoinHandle;

pub(super) struct Snapshot {
    pub tick: i64,
    pub clock: i64,
    pub acknowledged: Vec<i64>,
    pub views: Vec<(usize, Value)>,
}

pub(super) struct Checkpoint {
    pub snapshot: Snapshot,
    pub bytes: Vec<u8>,
}

#[derive(Default)]
pub(super) struct Checkpoints {
    writing: Option<(JoinHandle<Result<()>>, Snapshot)>,
    next: Option<Checkpoint>,
}

impl Checkpoints {
    pub(super) fn pending(&self) -> bool {
        self.writing.is_some()
    }

    pub(super) fn submit(&mut self, writes: &MatchWrites, checkpoint: Checkpoint) {
        if self.pending() {
            // No client has seen this queued snapshot yet. Its replacement includes
            // the entire state and every accepted sequence number up to that point.
            self.next = Some(checkpoint);
            return;
        }
        let snapshot = checkpoint.snapshot;
        let receipt = writes.checkpoint(
            snapshot.tick,
            snapshot.clock,
            snapshot.acknowledged.clone(),
            checkpoint.bytes,
        );
        self.writing = Some((receipt, snapshot));
    }

    // Cancellation-safe in select!: the in-flight handle stays here until it is ready.
    pub(super) async fn committed(&mut self, writes: &MatchWrites) -> Result<Snapshot> {
        let Some((receipt, _)) = self.writing.as_mut() else {
            return std::future::pending().await;
        };
        receipt.await??;
        let (_, saved) = self.writing.take().expect("completed checkpoint");
        if let Some(next) = self.next.take() {
            self.submit(writes, next);
        }
        Ok(saved)
    }

    pub(super) async fn drain(&mut self, writes: &MatchWrites) -> Result<()> {
        while self.pending() {
            self.committed(writes).await?;
        }
        Ok(())
    }
}
