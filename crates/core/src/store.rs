use std::path::Path;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Serialize, de::DeserializeOwned};

use crate::crypto::{Key, Vault};
use crate::{Error, Meta, Payload, Result};

const CHECK: &str = "check";

pub struct Store {
    db: Connection,
    vault: Vault,
}

fn pack<T: Serialize>(v: &T) -> Vec<u8> {
    rmp_serde::to_vec_named(v).expect("plain data always packs")
}
fn unpack<T: DeserializeOwned>(b: &[u8]) -> Result<T> {
    rmp_serde::from_slice(b).map_err(|_| Error::Damaged)
}

impl Store {
    pub fn open(path: &Path, key: &Key) -> Result<Self> {
        let db = Connection::open(path)?;
        db.pragma_update(None, "journal_mode", "WAL")?;
        db.pragma_update(None, "secure_delete", "ON")?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS clips (id INTEGER PRIMARY KEY, meta BLOB NOT NULL, payload BLOB NOT NULL, thumb BLOB);
             CREATE TABLE IF NOT EXISTS kv (key TEXT PRIMARY KEY, value BLOB NOT NULL);",
        )?;
        let s = Self {
            db,
            vault: Vault::new(key),
        };
        // A known record tells a wrong key apart from a damaged clip
        match s.get::<bool>(CHECK) {
            Ok(Some(_)) => {}
            Ok(None) => s.put(CHECK, &true)?,
            Err(Error::Damaged) => return Err(Error::WrongKey),
            Err(e) => return Err(e),
        }
        Ok(s)
    }

    pub fn get<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        let blob: Option<Vec<u8>> = self
            .db
            .query_row("SELECT value FROM kv WHERE key = ?1", [key], |r| r.get(0))
            .optional()?;
        blob.map(|b| unpack(&self.vault.open(&format!("kv/{key}"), &b)?))
            .transpose()
    }

    pub fn put<T: Serialize>(&self, key: &str, v: &T) -> Result<()> {
        let blob = self.vault.seal(&format!("kv/{key}"), &pack(v));
        self.db.execute(
            "INSERT INTO kv VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = ?2",
            params![key, blob],
        )?;
        Ok(())
    }

    /// All readable clips, plus how many could not be opened.
    pub fn load(&self) -> Result<(Vec<Meta>, usize)> {
        let mut q = self.db.prepare("SELECT id, meta FROM clips")?;
        let rows = q.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Vec<u8>>(1)?)))?;
        let (mut ok, mut bad) = (vec![], 0);
        for row in rows {
            let (id, blob) = row?;
            match self
                .vault
                .open(&format!("meta/{id}"), &blob)
                .and_then(|b| unpack::<Meta>(&b))
            {
                Ok(m) => ok.push(m),
                Err(_) => bad += 1,
            }
        }
        Ok((ok, bad))
    }

    pub fn save(&self, m: &Meta, p: &Payload, thumb: Option<&[u8]>) -> Result<()> {
        let id = m.id;
        let seal = |part: &str, b: &[u8]| self.vault.seal(&format!("{part}/{id}"), b);
        self.db.execute(
            "INSERT OR REPLACE INTO clips VALUES (?1, ?2, ?3, ?4)",
            params![
                id,
                seal("meta", &pack(m)),
                seal("payload", &pack(p)),
                thumb.map(|t| seal("thumb", t))
            ],
        )?;
        Ok(())
    }

    pub fn save_meta(&self, m: &Meta) -> Result<()> {
        self.db.execute(
            "UPDATE clips SET meta = ?2 WHERE id = ?1",
            params![m.id, self.vault.seal(&format!("meta/{}", m.id), &pack(m))],
        )?;
        Ok(())
    }

    pub fn payload(&self, id: i64) -> Result<Payload> {
        let blob: Vec<u8> = self
            .db
            .query_row("SELECT payload FROM clips WHERE id = ?1", [id], |r| r.get(0))
            .optional()?
            .ok_or(Error::Missing)?;
        unpack(&self.vault.open(&format!("payload/{id}"), &blob)?)
    }

    pub fn thumb(&self, id: i64) -> Result<Option<Vec<u8>>> {
        let blob: Option<Vec<u8>> = self
            .db
            .query_row("SELECT thumb FROM clips WHERE id = ?1", [id], |r| r.get(0))
            .optional()?
            .ok_or(Error::Missing)?;
        blob.map(|b| self.vault.open(&format!("thumb/{id}"), &b)).transpose()
    }

    pub fn delete(&mut self, ids: &[i64]) -> Result<()> {
        let tx = self.db.transaction()?;
        for id in ids {
            tx.execute("DELETE FROM clips WHERE id = ?1", [id])?;
        }
        tx.commit()?;
        // The clips are gone either way. The next delete tries again.
        let _ = self.tidy();
        Ok(())
    }

    /// Old versions of records wait in the write-ahead log. This empties it.
    pub fn tidy(&self) -> Result<()> {
        self.db.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")?;
        Ok(())
    }

    /// Rewrites the file, so deleted records are gone from it.
    pub fn compact(&self) -> Result<()> {
        self.db.execute_batch("VACUUM; PRAGMA wal_checkpoint(TRUNCATE);")?;
        Ok(())
    }

    pub fn last_id(&self) -> Result<i64> {
        Ok(self
            .db
            .query_row("SELECT COALESCE(MAX(id), 0) FROM clips", [], |r| r.get(0))?)
    }
}
