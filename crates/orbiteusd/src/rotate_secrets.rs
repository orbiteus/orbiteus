//! `orbiteusd rotate-secrets`.

use anyhow::Context as _;
use orbiteus_core::Config;

/// Re-encrypt `secret_enc` with the current `ORB_SECRETS_KEY`.
pub async fn run(cfg: &Config) -> anyhow::Result<()> {
    let pool =
        orbiteus_store::connect_sqlx(&cfg.database_url, cfg.database_max_connections).await?;
    let blobs = orbiteus_store::connectors::list_secret_enc(&pool)
        .await
        .context("list secrets")?;
    let mut n = 0usize;
    for (id, blob) in blobs {
        let plain = orbiteus_auth::crypto::decrypt(cfg, &blob).context("decrypt")?;
        let next = orbiteus_auth::crypto::encrypt(cfg, &plain).context("encrypt")?;
        orbiteus_store::connectors::replace_secret_enc(&pool, id, &next)
            .await
            .context("write")?;
        n += 1;
    }
    println!("rotate-secrets: re-encrypted {n} connector secret(s)");
    Ok(())
}
