use std::collections::HashMap;
use std::path::Path;
use std::process::Stdio;

use anyhow::{bail, Context, Result};
use obnovlyator_common::AppConfig;
use tokio::process::Command;
use tracing::info;

const DEFAULT_RAS_PORT: u16 = 1545;

pub async fn terminate_sessions(config: &AppConfig) -> Result<u32> {
    let rac = config.platform.bin_dir.join("rac.exe");
    if !rac.exists() {
        bail!("не найден rac.exe: {}", rac.display());
    }

    let ras_port = config.database.ras_port.unwrap_or(DEFAULT_RAS_PORT);
    let ras_endpoint = format!("{}:{}", config.database.server, ras_port);

    info!(
        endpoint = %ras_endpoint,
        reference = %config.database.reference,
        "завершение сеансов через rac"
    );

    let cluster_id = resolve_cluster_id(&rac, &ras_endpoint).await?;
    let infobase_id =
        resolve_infobase_id(&rac, &ras_endpoint, &cluster_id, &config.database.reference).await?;
    let session_ids =
        list_session_ids(&rac, &ras_endpoint, &cluster_id, &infobase_id).await?;

    let mut terminated = 0u32;
    for session_id in session_ids {
        terminate_session(&rac, &ras_endpoint, &cluster_id, &session_id).await?;
        terminated += 1;
    }

    info!(terminated, "сеансы завершены");
    Ok(terminated)
}

async fn resolve_cluster_id(rac: &Path, ras_endpoint: &str) -> Result<String> {
    let output = run_rac(rac, ras_endpoint, &["cluster", "list"]).await?;
    let blocks = parse_rac_blocks(&output);

    blocks
        .into_iter()
        .find_map(|block| block.get("cluster").cloned())
        .ok_or_else(|| anyhow::anyhow!("rac не вернул ни одного кластера на {ras_endpoint}"))
}

async fn resolve_infobase_id(
    rac: &Path,
    ras_endpoint: &str,
    cluster_id: &str,
    reference: &str,
) -> Result<String> {
    let output = run_rac(
        rac,
        ras_endpoint,
        &[
            "infobase",
            "summary",
            "list",
            "--cluster",
            cluster_id,
        ],
    )
    .await?;

    let blocks = parse_rac_blocks(&output);
    for block in blocks {
        if block.get("name").map(String::as_str) == Some(reference) {
            if let Some(id) = block.get("infobase") {
                return Ok(id.clone());
            }
        }
    }

    bail!("информационная база '{reference}' не найдена в кластере")
}

async fn list_session_ids(
    rac: &Path,
    ras_endpoint: &str,
    cluster_id: &str,
    infobase_id: &str,
) -> Result<Vec<String>> {
    let output = run_rac(
        rac,
        ras_endpoint,
        &[
            "session",
            "list",
            "--cluster",
            cluster_id,
            "--infobase",
            infobase_id,
        ],
    )
    .await?;

    Ok(parse_rac_blocks(&output)
        .into_iter()
        .filter_map(|block| block.get("session").cloned())
        .collect())
}

async fn terminate_session(
    rac: &Path,
    ras_endpoint: &str,
    cluster_id: &str,
    session_id: &str,
) -> Result<()> {
    run_rac(
        rac,
        ras_endpoint,
        &[
            "session",
            "terminate",
            "--cluster",
            cluster_id,
            "--session",
            session_id,
            "--error-message",
            "Obnovlyator: обновление конфигурации",
        ],
    )
    .await?;
    Ok(())
}

async fn run_rac(rac: &Path, ras_endpoint: &str, args: &[&str]) -> Result<String> {
    let mut command = Command::new(rac);
    command.arg(ras_endpoint).args(args);
    command.stdout(Stdio::piped()).stderr(Stdio::piped());

    let output = command
        .output()
        .await
        .with_context(|| format!("не удалось запустить rac {}", args.join(" ")))?;

    let stdout = decode_output(&output.stdout);
    let stderr = decode_output(&output.stderr);

    if !output.status.success() {
        bail!(
            "rac {} завершился с кодом {}: {stdout} {stderr}",
            args.join(" "),
            output.status
        );
    }

    Ok(stdout)
}

fn decode_output(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim().to_string()
}

fn parse_rac_blocks(output: &str) -> Vec<HashMap<String, String>> {
    let mut blocks = Vec::new();
    let mut current = HashMap::new();

    for line in output.lines() {
        let line = line.trim_end();
        if line.trim().is_empty() {
            if !current.is_empty() {
                blocks.push(current);
                current = HashMap::new();
            }
            continue;
        }

        if let Some((key, value)) = line.split_once(':') {
            current.insert(key.trim().to_string(), value.trim().to_string());
        }
    }

    if !current.is_empty() {
        blocks.push(current);
    }

    blocks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rac_blocks() {
        let sample = "cluster : abc\nhost : srv\n\ninfobase : def\nname : my_base\n";
        let blocks = parse_rac_blocks(sample);
        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks[0].get("cluster").map(String::as_str), Some("abc"));
        assert_eq!(blocks[1].get("name").map(String::as_str), Some("my_base"));
    }
}
