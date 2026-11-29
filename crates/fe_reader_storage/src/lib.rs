//! SQLite (WAL) transaction journal / receipt archive and Ed25519-signed receipt envelopes.
//!
//! Adapter crate: `fe_reader_core` stays free of SQLite and signing dependencies.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use fe_reader_core::{
    DocumentFingerprint, OperationReceipt, TransactionJournalEntry, TransactionJournalSidecar,
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Storage and provenance errors.
#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    /// SQLite failure.
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// JSON (de)serialisation failure.
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    /// Journal invariant failure.
    #[error("journal error: {0}")]
    Journal(String),
    /// Signature, hash or key failure.
    #[error("verification failed: {0}")]
    Verification(String),
}

/// Crash-safe SQLite journal and receipt store (WAL, `synchronous=FULL`).
pub struct SqliteJournalStore {
    conn: Connection,
}

impl SqliteJournalStore {
    /// Opens (or creates) a file-backed store.
    ///
    /// # Errors
    ///
    /// Returns an error if SQLite cannot open or initialise the database.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StorageError> {
        Self::init(Connection::open(path)?)
    }

    /// Opens an in-memory store (journal mode reports `memory`).
    ///
    /// # Errors
    ///
    /// Returns an error if SQLite cannot initialise the database.
    pub fn open_in_memory() -> Result<Self, StorageError> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Self, StorageError> {
        conn.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))?;
        conn.execute_batch(
            "PRAGMA synchronous = FULL;
             PRAGMA foreign_keys = ON;
             CREATE TABLE IF NOT EXISTS journal_entries (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 transaction_id TEXT NOT NULL,
                 sequence INTEGER NOT NULL,
                 requires_recovery INTEGER NOT NULL,
                 entry_json TEXT NOT NULL,
                 UNIQUE (transaction_id, sequence)
             );
             CREATE TABLE IF NOT EXISTS audit_receipts (
                 receipt_id TEXT PRIMARY KEY,
                 document_id TEXT NOT NULL,
                 receipt_json TEXT NOT NULL
             );",
        )?;
        Ok(Self { conn })
    }

    /// Returns the active SQLite journal mode (`wal` for file-backed stores).
    ///
    /// # Errors
    ///
    /// Returns an error if the pragma query fails.
    pub fn journal_mode(&self) -> Result<String, StorageError> {
        Ok(self
            .conn
            .query_row("PRAGMA journal_mode", [], |row| row.get(0))?)
    }

    /// Appends one journal entry; (transaction, sequence) must be unique.
    ///
    /// # Errors
    ///
    /// Returns an error on validation, duplicate sequence or SQLite failure.
    pub fn append_entry(&self, entry: &TransactionJournalEntry) -> Result<(), StorageError> {
        entry
            .validate()
            .map_err(|err| StorageError::Journal(err.to_string()))?;
        self.conn.execute(
            "INSERT INTO journal_entries (transaction_id, sequence, requires_recovery, entry_json)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                entry.transaction_id,
                entry.sequence as i64,
                i64::from(entry.phase.requires_recovery()),
                serde_json::to_string(entry)?
            ],
        )?;
        Ok(())
    }

    /// Returns the ordered entries for a transaction.
    ///
    /// # Errors
    ///
    /// Returns an error on SQLite or JSON failure.
    pub fn entries_for_transaction(
        &self,
        transaction_id: &str,
    ) -> Result<Vec<TransactionJournalEntry>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT entry_json FROM journal_entries WHERE transaction_id = ?1 ORDER BY sequence",
        )?;
        let rows = stmt.query_map([transaction_id], |row| row.get::<_, String>(0))?;
        let mut entries = Vec::new();
        for row in rows {
            entries.push(serde_json::from_str(&row?)?);
        }
        Ok(entries)
    }

    /// Imports every entry of a JSON sidecar.
    ///
    /// # Errors
    ///
    /// Returns an error if the sidecar is invalid or an entry cannot be stored.
    pub fn import_sidecar(&self, sidecar: &TransactionJournalSidecar) -> Result<(), StorageError> {
        sidecar
            .validate()
            .map_err(|err| StorageError::Journal(err.to_string()))?;
        sidecar
            .entries
            .iter()
            .try_for_each(|entry| self.append_entry(entry))
    }

    /// Exports a transaction as a JSON sidecar.
    ///
    /// # Errors
    ///
    /// Returns an error on SQLite/JSON failure or if stored entries are inconsistent.
    pub fn export_sidecar(
        &self,
        transaction_id: &str,
    ) -> Result<TransactionJournalSidecar, StorageError> {
        let sidecar = TransactionJournalSidecar {
            entries: self.entries_for_transaction(transaction_id)?,
        };
        sidecar
            .validate()
            .map_err(|err| StorageError::Journal(err.to_string()))?;
        Ok(sidecar)
    }

    /// Lists transactions whose latest entry requires crash-recovery inspection.
    ///
    /// # Errors
    ///
    /// Returns an error on SQLite failure.
    pub fn list_recovery_required_transactions(&self) -> Result<Vec<String>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT transaction_id FROM journal_entries e
             WHERE sequence = (SELECT MAX(sequence) FROM journal_entries
                               WHERE transaction_id = e.transaction_id)
               AND requires_recovery = 1
             ORDER BY transaction_id",
        )?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// Stores (or replaces) an audit receipt.
    ///
    /// # Errors
    ///
    /// Returns an error on SQLite or JSON failure.
    pub fn store_receipt(&self, receipt: &OperationReceipt) -> Result<(), StorageError> {
        self.conn.execute(
            "INSERT OR REPLACE INTO audit_receipts (receipt_id, document_id, receipt_json)
             VALUES (?1, ?2, ?3)",
            params![
                receipt.receipt_id.0,
                receipt.document_id.0,
                serde_json::to_string(receipt)?
            ],
        )?;
        Ok(())
    }

    /// Loads an audit receipt by id.
    ///
    /// # Errors
    ///
    /// Returns an error on SQLite or JSON failure.
    pub fn get_receipt(&self, receipt_id: &str) -> Result<Option<OperationReceipt>, StorageError> {
        let json: Option<String> = self
            .conn
            .query_row(
                "SELECT receipt_json FROM audit_receipts WHERE receipt_id = ?1",
                [receipt_id],
                |row| row.get(0),
            )
            .optional()?;
        json.map(|text| serde_json::from_str(&text).map_err(StorageError::from))
            .transpose()
    }
}

/// Tamper-evident, hash-chained, Ed25519-signed audit receipt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedReceiptEnvelope {
    /// The receipt being attested.
    pub receipt: OperationReceipt,
    /// SHA-256 of the canonical receipt JSON.
    pub canonical_sha256_hex: String,
    /// Ed25519 public key (hex).
    pub public_key_hex: String,
    /// Ed25519 signature (hex) over the chain-bound message.
    pub signature_hex: String,
    /// `canonical_sha256_hex` of the previous envelope, if chained.
    pub previous_envelope_sha256: Option<String>,
}

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn from_hex(text: &str) -> Result<Vec<u8>, StorageError> {
    if !text.len().is_multiple_of(2) || !text.is_ascii() {
        return Err(StorageError::Verification("invalid hex".into()));
    }
    (0..text.len())
        .step_by(2)
        .map(|i| {
            u8::from_str_radix(&text[i..i + 2], 16)
                .map_err(|_| StorageError::Verification("invalid hex".into()))
        })
        .collect()
}

fn message(canonical_sha256_hex: &str, previous: Option<&str>) -> Vec<u8> {
    format!(
        "fe-reader-receipt-v1:{canonical_sha256_hex}:{}",
        previous.unwrap_or("genesis")
    )
    .into_bytes()
}

fn canonical_hash(receipt: &OperationReceipt) -> Result<String, StorageError> {
    Ok(DocumentFingerprint::from_bytes(&serde_json::to_vec(receipt)?).sha256_hex)
}

impl SignedReceiptEnvelope {
    /// Signs a receipt, optionally chaining it to a previous envelope hash.
    ///
    /// # Errors
    ///
    /// Returns an error if the receipt cannot be serialised.
    pub fn sign(
        receipt: OperationReceipt,
        secret_key_bytes: &[u8; 32],
        previous_envelope_sha256: Option<String>,
    ) -> Result<Self, StorageError> {
        let canonical_sha256_hex = canonical_hash(&receipt)?;
        let signing_key = SigningKey::from_bytes(secret_key_bytes);
        let signature = signing_key.sign(&message(
            &canonical_sha256_hex,
            previous_envelope_sha256.as_deref(),
        ));
        Ok(Self {
            receipt,
            canonical_sha256_hex,
            public_key_hex: to_hex(signing_key.verifying_key().as_bytes()),
            signature_hex: to_hex(&signature.to_bytes()),
            previous_envelope_sha256,
        })
    }

    /// Verifies the receipt hash and Ed25519 signature (including chain link).
    ///
    /// # Errors
    ///
    /// Returns an error if the hash, key, or signature does not verify.
    pub fn verify(&self) -> Result<(), StorageError> {
        if canonical_hash(&self.receipt)? != self.canonical_sha256_hex {
            return Err(StorageError::Verification(
                "receipt hash mismatch (tampered)".into(),
            ));
        }
        let pk: [u8; 32] = from_hex(&self.public_key_hex)?
            .try_into()
            .map_err(|_| StorageError::Verification("bad public key length".into()))?;
        let sig: [u8; 64] = from_hex(&self.signature_hex)?
            .try_into()
            .map_err(|_| StorageError::Verification("bad signature length".into()))?;
        VerifyingKey::from_bytes(&pk)
            .map_err(|err| StorageError::Verification(err.to_string()))?
            .verify(
                &message(
                    &self.canonical_sha256_hex,
                    self.previous_envelope_sha256.as_deref(),
                ),
                &Signature::from_bytes(&sig),
            )
            .map_err(|err| StorageError::Verification(err.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fe_reader_core::{
        DocumentId, OperationIntent, OperationKind, OperationSource, PatchOperation, PatchPlan,
        RiskLevel, TransactionId, TransactionPhase,
    };

    fn sample() -> (OperationIntent, PatchPlan) {
        let intent = OperationIntent::new(
            OperationSource::Cli,
            DocumentId("doc".into()),
            OperationKind::PlanMutation,
            "t",
            RiskLevel::DocumentMutation,
        );
        let plan = PatchPlan::draft(&intent, "t", vec![PatchOperation::Noop]);
        (intent, plan)
    }

    #[test]
    fn file_store_uses_wal_and_roundtrips_sidecar() {
        let dir = std::env::temp_dir().join(format!("fe-storage-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = SqliteJournalStore::open(dir.join("j.db")).unwrap();
        assert_eq!(store.journal_mode().unwrap(), "wal");

        let (intent, plan) = sample();
        let tx = TransactionId::new();
        let mut sidecar = TransactionJournalSidecar::new();
        sidecar
            .append(TransactionJournalEntry::intent_received(&tx, &intent, "n"))
            .unwrap();
        sidecar
            .append(TransactionJournalEntry::for_plan(
                &tx,
                &intent,
                &plan,
                TransactionPhase::PlanGenerated,
                1,
                "p",
            ))
            .unwrap();
        sidecar
            .append(TransactionJournalEntry::for_plan(
                &tx,
                &intent,
                &plan,
                TransactionPhase::Applying,
                2,
                "crash",
            ))
            .unwrap();
        store.import_sidecar(&sidecar).unwrap();
        assert_eq!(store.export_sidecar(&tx.0).unwrap(), sidecar);
        assert_eq!(
            store.list_recovery_required_transactions().unwrap(),
            vec![tx.0.clone()]
        );
        drop(store);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn signed_receipts_verify_chain_and_reject_tampering() {
        let (intent, plan) = sample();
        let receipt = OperationReceipt::planned(&intent, &plan, "first");
        let store = SqliteJournalStore::open_in_memory().unwrap();
        store.store_receipt(&receipt).unwrap();
        assert_eq!(
            store.get_receipt(&receipt.receipt_id.0).unwrap().unwrap(),
            receipt
        );

        let key = [7u8; 32];
        let first = SignedReceiptEnvelope::sign(receipt.clone(), &key, None).unwrap();
        first.verify().unwrap();
        let second = SignedReceiptEnvelope::sign(
            OperationReceipt::planned(&intent, &plan, "second"),
            &key,
            Some(first.canonical_sha256_hex.clone()),
        )
        .unwrap();
        second.verify().unwrap();

        let mut tampered = first.clone();
        tampered.receipt.summary = "evil".into();
        assert!(tampered.verify().is_err());
        let mut relinked = second.clone();
        relinked.previous_envelope_sha256 = Some("00".repeat(32));
        assert!(relinked.verify().is_err());
    }
}
