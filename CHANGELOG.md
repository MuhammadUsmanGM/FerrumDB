# Changelog

<!-- Muhammad Usman | MuhammadUsmanGM | MUGM-a3f7-9c2b -->

All notable changes to FerrumDB will be documented in this file.

---

## [0.2.1] — 2026-08-10

### Added
- **Encrypted file caching** — `EncryptedFileSystem::read_at` now caches decrypted file contents. O(1) reads after first access instead of O(n) on every read. Cache is invalidated on writes, renames, and deletes.
- **CRC32 checksums** — Every log record now includes a 4-byte CRC32 checksum for early corruption detection. Format: `[len: u64][crc32: u32][data]`. Clear error messages on mismatch.
- **`exists()` method** — O(1) key existence check without disk read. Respects TTL expiry.
- **`stats()` method** — Returns `DbStats` with key_count, disk_size_bytes, index_memory_estimate, expired_keys.
- **`keys_with_prefix()` method** — Prefix scanning for common patterns like `user:*`, `session:*`.
- **`export_json()` / `import_json()`** — Backup/restore utility for data migration.
- **Auto-compaction threshold** — Configurable in `Config::with_auto_compact()`. Checks every 100 writes using `try_lock()` to avoid contention.
- **Python native dicts** — `get()` now returns Python dicts instead of JSON strings.
- **Python new methods** — `exists()`, `stats()`, `keys_with_prefix()` added to Python bindings.
- **Node.js new methods** — `exists()`, `stats()`, `keysWithPrefix()`, `exportJson()`, `importJson()` added to Node.js bindings.

### Changed
- **DRY FsyncPolicy parsing** — Consolidated into `FsyncPolicy::parse()` method. Removed duplicate code in lib.rs and main.rs.
- **Error handling** — Replaced all `unwrap()` calls in io.rs with proper error handling using `map_err()`.
- **#[must_use] annotations** — Added to `set()`, `set_ex()`, and `delete()` return types.
- **Updated examples** — All examples now demonstrate new v0.2.1 features.

### Fixed
- **EncryptedFileSystem cache invalidation** — Cache is now properly invalidated after writes to prevent stale reads.
- **Double read optimization** — `read_value_at` now reads CRC32 + data in a single I/O operation instead of two.
- **Auto-compaction lock contention** — Uses `try_lock()` instead of blocking on every write.

---

## [0.2.0] — 2026-08-10

### Added
- **CRC32 checksums** — Every log record now includes a 4-byte CRC32 checksum for early corruption detection. Format: `[len: u64][crc32: u32][data]`. Clear error messages on mismatch.
- **Encrypted file caching** — `EncryptedFileSystem::read_at` now caches decrypted file contents. O(1) reads after first access instead of O(n) on every read. Cache is invalidated on writes, renames, and deletes.
- **`exists()` method** — O(1) key existence check without disk read. Respects TTL expiry.
- **`stats()` method** — Returns `DbStats` with key_count, disk_size_bytes, index_memory_estimate, expired_keys.
- **`keys_with_prefix()` method** — Prefix scanning for common patterns like `user:*`, `session:*`.
- **`export_json()` / `import_json()`** — Backup/restore utility for data migration.
- **Auto-compaction threshold** — Configurable in `Config::with_auto_compact()`. Checks every 100 writes using `try_lock()` to avoid contention.
- **Python native dicts** — `get()` now returns Python dicts instead of JSON strings.
- **Python new methods** — `exists()`, `stats()`, `keys_with_prefix()` added to Python bindings.
- **Node.js new methods** — `exists()`, `stats()`, `keysWithPrefix()`, `exportJson()`, `importJson()` added to Node.js bindings.

### Changed
- **DRY FsyncPolicy parsing** — Consolidated into `FsyncPolicy::parse()` method. Removed duplicate code in lib.rs and main.rs.
- **Error handling** — Replaced all `unwrap()` calls in io.rs with proper error handling using `map_err()`.
- **#[must_use] annotations** — Added to `set()`, `set_ex()`, and `delete()` return types.

### Fixed
- **EncryptedFileSystem cache invalidation** — Cache is now properly invalidated after writes to prevent stale reads.
- **Double read optimization** — `read_value_at` now reads CRC32 + data in a single I/O operation instead of two.
- **Auto-compaction lock contention** — Uses `try_lock()` instead of blocking on every write.

---

## [0.1.4] — 2026-05-23

### Added
- **Linux x86_64 distribution** — pre-built artifacts published on every `v*` tag:
  - **Rust CLI**: `ferrumdb-cli-<version>-x86_64-unknown-linux-gnu.tar.gz` attached to GitHub Releases
  - **Python wheel**: `manylinux2014_x86_64` wheels for CPython 3.8 – 3.12 published to PyPI
  - **Node.js prebuild**: `ferrumdb-linux-x64-gnu` platform sub-package published to npm; resolved automatically via `optionalDependencies`
- `.github/workflows/ci.yml` — cross-platform CI (Ubuntu + Windows) running fmt, clippy, tests, and bench compile-check on every push and PR
- `.github/workflows/release-cli.yml`, `release-python.yml`, `release-node.yml` — tag-triggered release pipelines

### Fixed
- **`src/io.rs` rename atomicity** — POSIX `rename(2)` is now used directly on Unix instead of the unconditional unlink-then-rename. The Windows-compat workaround is gated behind `#[cfg(windows)]`. Restores compaction's crash-safety guarantee on Linux/macOS — a crash between unlink and rename previously could have left the DB with no file at all.

### Changed
- **`ferrumdb-node/package.json`** — the main `ferrumdb` package no longer ships a Windows-specific `.node` binary in `files[]`. Platform-specific prebuilds now live in their own npm packages (`ferrumdb-linux-x64-gnu`, `ferrumdb-win32-x64-msvc`) declared as `optionalDependencies`. The existing `index.js` loader already supports this resolution pattern.

### Distribution notes
- Publishing requires `PYPI_API_TOKEN` and `NPM_TOKEN` repository secrets configured under environments `pypi` and `npm` respectively.
- Tag a release: `git tag v0.1.4 && git push --tags` — CI builds and publishes every target.

---

## [0.1.3] — 2026-04-04

### Added
- **TTL support in bindings** — `setEx()` / `set_ex()` for both Node.js and Python (+ transactions)
- **Encryption in bindings** — `FerrumDB.open(path, { encryptionKey })` (Node.js) / `FerrumDB.open(path, encryption_key=)` (Python)
- **`startStudio()` / `start_studio()`** — Launch Ferrum Studio web dashboard directly from Node.js or Python, no Cargo needed
- Updated TypeScript declarations (`index.d.ts`) with all new methods

---

## [0.1.2] — 2026-04-04

### Added
- **`ferrumdb-cli`** — Standalone CLI tool (`cargo install ferrumdb-cli`)
  - `ferrumdb web <path>` — Launch Ferrum Studio dashboard for any `.db` file
  - `ferrumdb info <path>` — Show key count and file size
  - `ferrumdb compact <path>` — Remove deleted/expired entries, reclaim disk space
- Ferrum Studio section added to Python and Node.js READMEs
- Python README created for PyPI

### Changed
- Ferrum Studio dashboard HTML is now public API (`ferrumdb::studio::DASHBOARD_HTML`), enabling reuse by the CLI

---

## [0.1.1] — 2026-04-03

### Added
- **Node.js bindings** via NAPI-RS (`npm install ferrumdb`)
  - Full API: `open`, `get`, `set`, `delete`, `keys`, `count`, `createIndex`, `find`, `commit`
  - `Transaction` class for atomic batch operations
- **Python bindings** via PyO3 (`pip install ferrumdb`)
  - Full API: `open`, `get`, `set`, `delete`, `keys`, `count`, `create_index`, `find`, `commit`
  - `Transaction` class for atomic batch operations
- **Example projects** in `examples/`:
  - `rust-example` — Task Manager (CRUD, indexes, transactions)
  - `python-example` — Contact Book (CRUD, indexes)
  - `node-example` — Note Taker (CRUD, indexes, transactions)
- **Ferrum Studio** — Built-in web dashboard at `localhost:7474` with live metrics

### Changed
- **Bitcask offset index** — Index now stores `(offset, size)` instead of full values in memory, reducing RAM usage significantly
- **Bincode serialization** — On-disk format switched from JSON to bincode for smaller files and faster I/O
- **Lazy expiry** — Expired keys are evicted on read with double-checked locking instead of upfront scans
- **Crash-safe recovery** — Corrupt trailing records are skipped instead of returning hard errors
- **Windows-safe rename** — `compact()` now deletes target file before rename for Windows compatibility
- **Compaction race fix** — Write locks held for entire compaction duration to prevent data loss
- **Single-write atomicity** — Length prefix + data combined into one `write_all` call

---

## [0.1.0] — Initial Release

### Added
- Append-only log (Bitcask-inspired) storage engine
- In-memory `HashMap` index rebuilt on startup
- AES-256-GCM encryption at rest (per-block, random nonce)
- Secondary indexing on top-level JSON fields
- Atomic transactions (all-or-nothing batch writes)
- Configurable fsync policy (`Always` / `Periodic(ms)` / `Never`)
- Log compaction with atomic file swap
- CLI REPL with autocomplete and syntax highlighting
- Lock-free atomic metrics (ops/sec, uptime, GET/SET/DELETE counts)
- Criterion benchmarks
