//! Local content-addressed file store.

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use sqlx::PgPool;
use tokio::fs;
use tokio::io::AsyncWriteExt;
use uuid::Uuid;

use crate::error::KnowledgeError;

/// Stored file row.
#[derive(Debug, Clone)]
pub struct FileRef {
    /// kernel_files.id
    pub id: Uuid,
    /// Hex sha256.
    pub sha256: String,
    /// Bytes.
    pub size_bytes: i64,
    /// MIME.
    pub mime_type: String,
    /// Original name.
    pub original_name: String,
    /// Relative path.
    pub storage_path: String,
}

/// `{root}/{tenant}/{sha[0..2]}/{sha}`.
pub struct LocalFileStore {
    root: PathBuf,
    max_bytes: u64,
}

impl LocalFileStore {
    /// New store.
    pub fn new(root: PathBuf, max_bytes: u64) -> Self {
        Self { root, max_bytes }
    }

    /// Write bytes (already in memory from multipart). Dedupes by tenant+hash.
    pub async fn put(
        &self,
        pool: &PgPool,
        tenant_id: Uuid,
        user_id: Uuid,
        original_name: &str,
        mime: &str,
        bytes: &[u8],
    ) -> Result<FileRef, KnowledgeError> {
        let size = bytes.len() as u64;
        if size > self.max_bytes {
            return Err(KnowledgeError::Internal("file too large".into()));
        }
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        let sha = hex(hasher.finalize().as_slice());
        if let Some(existing) = load_by_hash(pool, tenant_id, &sha).await? {
            return Ok(existing);
        }
        let rel = format!("{}/{}/{}", tenant_id, &sha[..2], sha);
        let abs = self.root.join(&rel);
        if let Some(parent) = abs.parent() {
            fs::create_dir_all(parent)
                .await
                .map_err(|e| KnowledgeError::Internal(e.to_string()))?;
        }
        let tmp = abs.with_extension("tmp");
        {
            let mut f = fs::File::create(&tmp)
                .await
                .map_err(|e| KnowledgeError::Internal(e.to_string()))?;
            f.write_all(bytes)
                .await
                .map_err(|e| KnowledgeError::Internal(e.to_string()))?;
            f.flush()
                .await
                .map_err(|e| KnowledgeError::Internal(e.to_string()))?;
        }
        fs::rename(&tmp, &abs)
            .await
            .map_err(|e| KnowledgeError::Internal(e.to_string()))?;
        let id = orbiteus_core::new_id();
        sqlx::query(
            r#"
            INSERT INTO kernel_files (id, tenant_id, sha256, size_bytes, mime_type, original_name, storage_path, created_by)
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8)
            ON CONFLICT (tenant_id, sha256) DO NOTHING
            "#,
        )
        .bind(id)
        .bind(tenant_id)
        .bind(&sha)
        .bind(size as i64)
        .bind(mime)
        .bind(original_name)
        .bind(&rel)
        .bind(user_id)
        .execute(pool)
        .await
        .map_err(|e| KnowledgeError::Internal(e.to_string()))?;
        load_by_hash(pool, tenant_id, &sha)
            .await?
            .ok_or_else(|| KnowledgeError::Internal("file row missing after insert".into()))
    }

    /// Absolute path for a relative storage_path.
    pub fn abs(&self, storage_path: &str) -> PathBuf {
        self.root.join(storage_path)
    }

    /// Read file bytes.
    pub async fn read(&self, storage_path: &str) -> Result<Vec<u8>, KnowledgeError> {
        fs::read(self.abs(storage_path))
            .await
            .map_err(|e| KnowledgeError::Internal(e.to_string()))
    }
}

/// Root directory exists.
pub fn ensure_root(path: &Path) -> Result<(), KnowledgeError> {
    std::fs::create_dir_all(path).map_err(|e| KnowledgeError::Internal(e.to_string()))
}

async fn load_by_hash(
    pool: &PgPool,
    tenant_id: Uuid,
    sha: &str,
) -> Result<Option<FileRef>, KnowledgeError> {
    let row = sqlx::query_as::<_, (Uuid, String, i64, String, String, String)>(
        r#"
        SELECT id, sha256, size_bytes, mime_type, original_name, storage_path
        FROM kernel_files WHERE tenant_id = $1 AND sha256 = $2
        "#,
    )
    .bind(tenant_id)
    .bind(sha)
    .fetch_optional(pool)
    .await
    .map_err(|e| KnowledgeError::Internal(e.to_string()))?;
    Ok(row.map(|r| FileRef {
        id: r.0,
        sha256: r.1,
        size_bytes: r.2,
        mime_type: r.3,
        original_name: r.4,
        storage_path: r.5,
    }))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
