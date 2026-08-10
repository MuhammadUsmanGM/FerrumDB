use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::RwLock;
use async_trait::async_trait;
use tokio::fs::{self, File, OpenOptions};
use tokio::io::{AsyncReadExt, AsyncWriteExt, AsyncSeekExt, Result as IoResult, Error as IoError, ErrorKind};
use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce
};
use rand::RngCore;

/// Abstraction for filesystem operations to support different backends (Disk, Memory, WASM).
#[async_trait]
pub trait AsyncFileSystem: Send + Sync {
    async fn open_append(&self, path: &Path) -> IoResult<Box<dyn AsyncFile>>;
    async fn open_read(&self, path: &Path) -> IoResult<Box<dyn AsyncFile>>;
    async fn open_write(&self, path: &Path) -> IoResult<Box<dyn AsyncFile>>;
    /// Read exactly `len` bytes starting at byte `offset` from the file at `path`.
    async fn read_at(&self, path: &Path, offset: u64, len: usize) -> IoResult<Vec<u8>>;
    async fn create_dir_all(&self, path: &Path) -> IoResult<()>;
    async fn rename(&self, from: &Path, to: &Path) -> IoResult<()>;
    async fn exists(&self, path: &Path) -> bool;
    async fn remove_file(&self, path: &Path) -> IoResult<()>;
}

/// Abstraction for file-like objects.
#[async_trait]
pub trait AsyncFile: Send + Sync {
    async fn write_all(&mut self, buf: &[u8]) -> IoResult<()>;
    async fn read_to_end(&mut self, buf: &mut Vec<u8>) -> IoResult<()>;
    async fn sync_data(&self) -> IoResult<()>;
    async fn sync_all(&self) -> IoResult<()>;
    async fn metadata_len(&self) -> IoResult<u64>;
}

/// Real disk implementation using tokio::fs.
pub struct DiskFileSystem;

#[async_trait]
impl AsyncFileSystem for DiskFileSystem {
    async fn open_append(&self, path: &Path) -> IoResult<Box<dyn AsyncFile>> {
        let file = OpenOptions::new()
            .read(true)
            .append(true)
            .create(true)
            .open(path)
            .await?;
        Ok(Box::new(DiskFile { file }))
    }

    async fn open_read(&self, path: &Path) -> IoResult<Box<dyn AsyncFile>> {
        let file = File::open(path).await?;
        Ok(Box::new(DiskFile { file }))
    }

    async fn open_write(&self, path: &Path) -> IoResult<Box<dyn AsyncFile>> {
        let file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(path)
            .await?;
        Ok(Box::new(DiskFile { file }))
    }

    async fn read_at(&self, path: &Path, offset: u64, len: usize) -> IoResult<Vec<u8>> {
        let mut file = File::open(path).await?;
        file.seek(std::io::SeekFrom::Start(offset)).await?;
        let mut buf = vec![0u8; len];
        file.read_exact(&mut buf).await?;
        Ok(buf)
    }

    async fn create_dir_all(&self, path: &Path) -> IoResult<()> {
        fs::create_dir_all(path).await
    }

    async fn rename(&self, from: &Path, to: &Path) -> IoResult<()> {
        // POSIX rename(2) is atomic and overwrites the target — use it directly.
        // Windows rename fails if the target exists; only there do we need the
        // unlink-then-rename workaround. Doing this unconditionally on POSIX
        // would create a window where neither the old nor new file exists,
        // breaking compaction's crash-safety guarantee. // MUGM-a3f7
        #[cfg(windows)]
        {
            if to.exists() {
                fs::remove_file(to).await?;
            }
        }
        fs::rename(from, to).await
    }

    async fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    async fn remove_file(&self, path: &Path) -> IoResult<()> {
        fs::remove_file(path).await
    }
}

pub struct DiskFile {
    file: File,
}

#[async_trait]
impl AsyncFile for DiskFile {
    async fn write_all(&mut self, buf: &[u8]) -> IoResult<()> {
        self.file.write_all(buf).await
    }

    async fn read_to_end(&mut self, buf: &mut Vec<u8>) -> IoResult<()> {
        self.file.read_to_end(buf).await?;
        Ok(())
    }

    async fn sync_data(&self) -> IoResult<()> {
        self.file.sync_data().await
    }

    async fn sync_all(&self) -> IoResult<()> {
        self.file.sync_all().await
    }

    async fn metadata_len(&self) -> IoResult<u64> {
        Ok(self.file.metadata().await?.len())
    }
}

/// Cache for decrypted file contents to avoid re-decrypting on every read.
pub(crate) struct DecryptedCache {
    /// The decrypted byte stream.
    data: Vec<u8>,
    /// File size at time of cache population.
    file_size: u64,
}

/// Encrypted implementation using AES-256-GCM.
pub struct EncryptedFileSystem {
    inner: Box<dyn AsyncFileSystem>,
    key: [u8; 32],
    /// Cache of decrypted file contents, keyed by file path.
    /// Uses RwLock for concurrent read access with exclusive write invalidation.
    cache: Arc<RwLock<std::collections::HashMap<PathBuf, DecryptedCache>>>,
}

impl EncryptedFileSystem {
    pub fn new(inner: Box<dyn AsyncFileSystem>, key: [u8; 32]) -> Self {
        Self {
            inner,
            key,
            cache: Arc::new(RwLock::new(std::collections::HashMap::new())),
        }
    }

    /// Decrypt the entire file and return the plaintext.
    /// This is used for cache population and recovery.
    async fn decrypt_file(&self, path: &Path) -> IoResult<Vec<u8>> {
        let mut reader = self.inner.open_read(path).await?;
        let mut raw_data = Vec::new();
        reader.read_to_end(&mut raw_data).await?;
        
        let cipher = Aes256Gcm::new_from_slice(&self.key)
            .map_err(|e| IoError::new(ErrorKind::Other, e.to_string()))?;

        let mut decrypted = Vec::new();
        let mut cursor = 0;
        while cursor < raw_data.len() {
            // Read nonce (12 bytes)
            if cursor + 12 > raw_data.len() { break; }
            let nonce_bytes: [u8; 12] = raw_data[cursor..cursor+12].try_into()
                .map_err(|_| IoError::new(ErrorKind::InvalidData, "Invalid nonce length"))?;
            let nonce = Nonce::from_slice(&nonce_bytes);
            cursor += 12;

            // Read ciphertext length (8 bytes)
            if cursor + 8 > raw_data.len() { break; }
            let len_bytes: [u8; 8] = raw_data[cursor..cursor+8].try_into()
                .map_err(|_| IoError::new(ErrorKind::InvalidData, "Invalid length prefix"))?;
            let len = u64::from_le_bytes(len_bytes) as usize;
            cursor += 8;

            if cursor + len > raw_data.len() { break; }
            let ciphertext = &raw_data[cursor..cursor+len];
            let plaintext = cipher.decrypt(nonce, ciphertext)
                .map_err(|e| IoError::new(ErrorKind::Other, format!("Decryption failed: {}", e)))?;
            
            decrypted.extend_from_slice(&plaintext);
            cursor += len;
        }

        Ok(decrypted)
    }

    /// Get or populate the decrypted cache for a file.
    async fn get_or_populate_cache(&self, path: &Path) -> IoResult<Vec<u8>> {
        let path_buf = path.to_path_buf();
        let file_size = self.inner.open_read(path).await?.metadata_len().await?;
        
        // Try to read from cache first
        {
            let cache = self.cache.read().await;
            if let Some(entry) = cache.get(&path_buf) {
                if entry.file_size == file_size {
                    return Ok(entry.data.clone());
                }
            }
        }
        
        // Cache miss or stale - decrypt and populate cache
        let decrypted = self.decrypt_file(path).await?;
        {
            let mut cache = self.cache.write().await;
            cache.insert(path_buf, DecryptedCache {
                data: decrypted.clone(),
                file_size,
            });
        }
        
        Ok(decrypted)
    }

    /// Invalidate the cache for a file (called after writes).
    async fn invalidate_cache(&self, path: &Path) {
        let mut cache = self.cache.write().await;
        cache.remove(path);
    }
}

#[async_trait]
impl AsyncFileSystem for EncryptedFileSystem {
    async fn open_append(&self, path: &Path) -> IoResult<Box<dyn AsyncFile>> {
        let file = self.inner.open_append(path).await?;
        Ok(Box::new(EncryptedFile::with_cache(file, self.key, self.cache.clone(), path.to_path_buf())))
    }

    async fn open_read(&self, path: &Path) -> IoResult<Box<dyn AsyncFile>> {
        let file = self.inner.open_read(path).await?;
        Ok(Box::new(EncryptedFile::with_cache(file, self.key, self.cache.clone(), path.to_path_buf())))
    }

    async fn open_write(&self, path: &Path) -> IoResult<Box<dyn AsyncFile>> {
        let file = self.inner.open_write(path).await?;
        Ok(Box::new(EncryptedFile::with_cache(file, self.key, self.cache.clone(), path.to_path_buf())))
    }

    async fn read_at(&self, path: &Path, offset: u64, len: usize) -> IoResult<Vec<u8>> {
        // Use cached decrypted data for O(1) reads after first access.
        let decrypted = self.get_or_populate_cache(path).await?;

        let start = offset as usize;
        let end = start + len;
        if end > decrypted.len() {
            return Err(IoError::new(ErrorKind::UnexpectedEof, "read_at: offset+len exceeds decrypted data"));
        }
        Ok(decrypted[start..end].to_vec())
    }

    async fn create_dir_all(&self, path: &Path) -> IoResult<()> {
        self.inner.create_dir_all(path).await
    }

    async fn rename(&self, from: &Path, to: &Path) -> IoResult<()> {
        // Invalidate caches for both source and destination
        self.invalidate_cache(from).await;
        self.invalidate_cache(to).await;
        self.inner.rename(from, to).await
    }

    async fn exists(&self, path: &Path) -> bool {
        self.inner.exists(path).await
    }

    async fn remove_file(&self, path: &Path) -> IoResult<()> {
        self.invalidate_cache(path).await;
        self.inner.remove_file(path).await
    }
}

pub struct EncryptedFile {
    inner: Box<dyn AsyncFile>,
    key: [u8; 32],
    /// Optional cache reference for invalidation on writes.
    cache: Option<Arc<RwLock<std::collections::HashMap<PathBuf, DecryptedCache>>>>,
    path: Option<PathBuf>,
}

impl EncryptedFile {
    pub fn new(inner: Box<dyn AsyncFile>, key: [u8; 32]) -> Self {
        Self { inner, key, cache: None, path: None }
    }

    pub(crate) fn with_cache(
        inner: Box<dyn AsyncFile>,
        key: [u8; 32],
        cache: Arc<RwLock<std::collections::HashMap<PathBuf, DecryptedCache>>>,
        path: PathBuf,
    ) -> Self {
        Self { inner, key, cache: Some(cache), path: Some(path) }
    }
}

#[async_trait]
impl AsyncFile for EncryptedFile {
    async fn write_all(&mut self, buf: &[u8]) -> IoResult<()> {
        let cipher = Aes256Gcm::new_from_slice(&self.key).map_err(|e| IoError::new(ErrorKind::Other, e.to_string()))?;
        
        // Generate a cryptographically random nonce per write.
        // Reusing a nonce with the same key breaks AES-GCM security entirely.
        let mut nonce_bytes = [0u8; 12];
        rand::thread_rng().fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);
        
        let ciphertext = cipher.encrypt(nonce, buf)
            .map_err(|e| IoError::new(ErrorKind::Other, e.to_string()))?;
        
        // Format: [nonce (12 bytes)] [ciphertext_len (8 bytes)] [ciphertext]
        let len = ciphertext.len() as u64;
        self.inner.write_all(&nonce_bytes).await?;
        self.inner.write_all(&len.to_le_bytes()).await?;
        self.inner.write_all(&ciphertext).await?;
        
        // Invalidate cache after write to prevent stale reads
        if let (Some(cache), Some(path)) = (&self.cache, &self.path) {
            let mut cache = cache.write().await;
            cache.remove(path);
        }
        
        Ok(())
    }

    async fn read_to_end(&mut self, buf: &mut Vec<u8>) -> IoResult<()> {
        let mut raw_data = Vec::new();
        self.inner.read_to_end(&mut raw_data).await?;
        
        let cipher = Aes256Gcm::new_from_slice(&self.key).map_err(|e| IoError::new(ErrorKind::Other, e.to_string()))?;

        // Format: [nonce (12 bytes)] [ciphertext_len (8 bytes)] [ciphertext]
        let mut cursor = 0;
        while cursor < raw_data.len() {
            // Read nonce (12 bytes)
            if cursor + 12 > raw_data.len() { break; }
            let nonce_bytes: [u8; 12] = raw_data[cursor..cursor+12].try_into()
                .map_err(|_| IoError::new(ErrorKind::InvalidData, "Invalid nonce length"))?;
            let nonce = Nonce::from_slice(&nonce_bytes);
            cursor += 12;

            // Read ciphertext length (8 bytes)
            if cursor + 8 > raw_data.len() { break; }
            let len_bytes: [u8; 8] = raw_data[cursor..cursor+8].try_into()
                .map_err(|_| IoError::new(ErrorKind::InvalidData, "Invalid length prefix"))?;
            let len = u64::from_le_bytes(len_bytes) as usize;
            cursor += 8;

            if cursor + len > raw_data.len() { break; }
            let ciphertext = &raw_data[cursor..cursor+len];
            let plaintext = cipher.decrypt(nonce, ciphertext)
                .map_err(|e| IoError::new(ErrorKind::Other, format!("Decryption failed: {}", e)))?;
            
            buf.extend_from_slice(&plaintext);
            cursor += len;
        }

        Ok(())
    }

    async fn sync_data(&self) -> IoResult<()> {
        self.inner.sync_data().await
    }

    async fn sync_all(&self) -> IoResult<()> {
        self.inner.sync_all().await
    }

    async fn metadata_len(&self) -> IoResult<u64> {
        self.inner.metadata_len().await
    }
}
