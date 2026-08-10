/**
 * Note Taker — A small FerrumDB example in Node.js.
 *
 * Demonstrates: CRUD, secondary indexes, transactions, and new v0.2.0 features:
 * exists, stats, prefix scanning, backup/restore.
 *
 * Setup: cd ../../ferrumdb-node && npm install && npm run build
 * Run:   node main.mjs
 */

import { createRequire } from "module";
import fs from "fs";
const require = createRequire(import.meta.url);
const { FerrumDb: FerrumDB, Transaction } = require("../../ferrumdb-node/index.js");

const db = FerrumDB.open("notes.db");

console.log("=== FerrumDB Note Taker ===\n");

// ── Add notes ──────────────────────────────────────────────────
db.set("note:1", { title: "Meeting notes", content: "Discussed Q3 roadmap", tag: "work" });
db.set("note:2", { title: "Grocery list", content: "Milk, eggs, bread", tag: "personal" });
db.set("note:3", { title: "Bug report", content: "Login fails on Safari", tag: "work" });
db.set("note:4", { title: "Book recommendation", content: "Read Designing Data-Intensive Applications", tag: "personal" });

console.log(`Added ${db.count()} notes\n`);

// ── Check if key exists (O(1), no disk read) ────────────────
console.log(`note:1 exists: ${db.exists("note:1")}`);
console.log(`note:99 exists: ${db.exists("note:99")}\n`);

// ── Read a note ────────────────────────────────────────────────
const note = db.get("note:1");
console.log("Note 1:", note, "\n");

// ── Secondary indexes: query by tag ────────────────────────────
db.createIndex("tag");

const workNotes = db.find("tag", '"work"');
console.log("Work notes:", workNotes);

const personalNotes = db.find("tag", '"personal"');
console.log("Personal notes:", personalNotes, "\n");

// ── Transactions: bulk-add notes atomically ────────────────────
const tx = new Transaction();
tx.set("note:5", { title: "Sprint retro", content: "What went well, what to improve", tag: "work" });
tx.set("note:6", { title: "Recipe", content: "Pasta carbonara", tag: "personal" });
db.commit(tx);

console.log(`After transaction: ${db.count()} notes`);
const workAfter = db.find("tag", '"work"');
console.log("Work notes now:", workAfter, "\n");

// ── Delete a note ──────────────────────────────────────────────
const deleted = db.delete("note:2");
console.log(`Deleted grocery list: ${deleted}`);
console.log("Note 2 after delete:", db.get("note:2"));
console.log(`Final count: ${db.count()}\n`);

// ── Prefix scanning ─────────────────────────────────────────────
const noteKeys = db.keysWithPrefix("note:");
console.log("Note keys:", noteKeys);

// ── Database statistics ─────────────────────────────────────────
const stats = db.stats();
console.log("\nDatabase stats:");
console.log(`  Key count: ${stats.key_count}`);
console.log(`  Disk size: ${stats.disk_size_bytes} bytes`);
console.log(`  Index memory: ~${stats.index_memory_estimate} bytes`);
console.log(`  Expired keys: ${stats.expired_keys}`);

// ── Backup/Restore ──────────────────────────────────────────────
const backup = db.exportJson();
console.log(`\nExported ${backup.length} entries for backup`);

// List all keys
const keys = db.keys().sort();
console.log("All keys:", keys);

// Cleanup
fs.unlinkSync("notes.db");
