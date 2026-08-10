//! # FerrumDB
//! 
//! A premium, high-performance embedded key-value database for Rust applications.
//! 
//! FerrumDB focuses on being **zero-setup**, **performant**, and **developer-friendly**.
//! It uses an append-only log (AOF) for $O(1)$ writes and maintains an in-memory 
//! index for $O(1)$ reads.
//! 
//! ## Quick Start
//! ```rust
//! use ferrumdb::FerrumDB;
//! use serde_json::json;
//! 
//! # #[tokio::main]
//! # async fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let db = FerrumDB::open_default().await?;
//! db.set("key".into(), json!({"value": 42})).await?;
//! # Ok(())
//! # }
//! ```

pub mod storage;
pub mod error;
pub mod metrics;
pub mod cli;
pub mod io;
pub mod studio;

pub use storage::{StorageEngine, Transaction, FsyncPolicy, DbStats};
pub use error::FerrumError;
pub use metrics::Metrics;
pub use io::{AsyncFileSystem, DiskFileSystem, EncryptedFileSystem};

use std::path::PathBuf;
use std::time::Duration;

/// High-level configuration for FerrumDB.
pub struct Config {
    pub path: PathBuf,
    pub encryption_key: Option<[u8; 32]>,
    pub fsync_policy: FsyncPolicy,
    /// Auto-compaction threshold. When the ratio of expired/deleted keys
    /// exceeds this value, compaction will be triggered automatically.
    /// Set to None to disable auto-compaction.
    /// Example: Some(0.3) means compact when 30% of keys are dead.
    pub auto_compact_threshold: Option<f64>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            path: PathBuf::from("ferrum.db"),
            encryption_key: None,
            fsync_policy: FsyncPolicy::Periodic(Duration::from_millis(100)),
            auto_compact_threshold: None,
        }
    }
}

impl Config {
    /// Create a new config for the default path.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set an encryption key (AES-256 requires 32 bytes).
    pub fn with_encryption(mut self, key: [u8; 32]) -> Self {
        self.encryption_key = Some(key);
        self
    }

    /// Set fsync policy for durability/performance tradeoff.
    pub fn with_fsync_policy(mut self, policy: FsyncPolicy) -> Self {
        self.fsync_policy = policy;
        self
    }

    /// Set auto-compaction threshold.
    /// When the ratio of expired/deleted keys exceeds this value,
    /// compaction will be triggered automatically.
    pub fn with_auto_compact(mut self, threshold: f64) -> Self {
        self.auto_compact_threshold = Some(threshold);
        self
    }

    /// Build config from environment variables.
    /// 
    /// Supported:
    /// - FERRUMDB_FSYNC=always|never|periodic[:ms]
    pub fn from_env() -> Result<Self, FerrumError> {
        let mut cfg = Self::default();
        if let Ok(val) = std::env::var("FERRUMDB_FSYNC") {
            let policy = FsyncPolicy::parse(&val)?;
            cfg.fsync_policy = policy;
        }
        Ok(cfg)
    }
}

/// The premium FerrumDB instance.
pub struct FerrumDB {
    engine: std::sync::Arc<StorageEngine>,
}

impl FerrumDB {
    /// Open the database with default configuration (zero-setup).
    /// Defaults to `./ferrum.db`.
    pub async fn open_default() -> Result<Self, FerrumError> {
        let config = Config::default();
        Self::open(config).await
    }

    /// Open the database using Config built from environment variables.
    pub async fn open_from_env() -> Result<Self, FerrumError> {
        let config = Config::from_env()?;
        Self::open(config).await
    }

    /// Open the database with a specific configuration.
    pub async fn open(config: Config) -> Result<Self, FerrumError> {
        use crate::io::{AsyncFileSystem, DiskFileSystem, EncryptedFileSystem};
        
        let mut fs: Box<dyn AsyncFileSystem> = Box::new(DiskFileSystem);
        if let Some(key) = config.encryption_key {
            fs = Box::new(EncryptedFileSystem::new(fs, key));
        }

        let engine = StorageEngine::with_fs_and_policy(config.path, fs, config.fsync_policy).await?;
        Ok(Self { 
            engine: std::sync::Arc::new(engine) 
        })
    }

    /// Get the underlying storage engine.
    pub fn engine(&self) -> std::sync::Arc<StorageEngine> {
        self.engine.clone()
    }

    /// High-level access to SET a JSON value.
    #[must_use = "previous value was ignored"]
    pub async fn set(&self, key: String, value: serde_json::Value) -> Result<Option<serde_json::Value>, FerrumError> {
        self.engine.set(key, value).await
    }

    /// High-level access to GET a JSON value.
    pub async fn get(&self, key: &str) -> Option<serde_json::Value> {
        self.engine.get(key).await
    }

    /// Check if a key exists without reading its value.
    pub async fn exists(&self, key: &str) -> bool {
        self.engine.exists(key).await
    }

    /// Get database statistics.
    pub async fn stats(&self) -> DbStats {
        self.engine.stats().await
    }

    /// Get all keys that start with a prefix.
    pub async fn keys_with_prefix(&self, prefix: &str) -> Vec<String> {
        self.engine.keys_with_prefix(prefix).await
    }

    /// Create a secondary index on a specific JSON field.
    pub async fn create_index(&self, field: &str) -> Result<(), FerrumError> {
        self.engine.create_index(field).await
    }

    /// Search the database using a secondary index.
    pub async fn find(&self, field: &str, value: &serde_json::Value) -> Vec<String> {
        self.engine.get_by_index(field, value).await
    }

    /// Commit a batch of operations atomically using a Transaction.
    pub async fn commit(&self, tx: Transaction) -> Result<(), FerrumError> {
        self.engine.commit_transaction(tx.build()).await
    }

    /// Export all key-value pairs as a JSON-serializable vector.
    pub async fn export_json(&self) -> Result<Vec<(String, serde_json::Value)>, FerrumError> {
        self.engine.export_json().await
    }

    /// Import key-value pairs from a JSON-serializable vector.
    pub async fn import_json(&self, entries: Vec<(String, serde_json::Value)>) -> Result<usize, FerrumError> {
        self.engine.import_json(entries).await
    }
}


