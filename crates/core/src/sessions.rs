use anyhow::{Context, Result};
use obnovlyator_common::AppConfig;
use tracing::info;

const SESSION_SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
$server = $env:OBN_SERVER
$ref = $env:OBN_REF
$agentEndpoint = $env:OBN_AGENT_ENDPOINT

$connector = New-Object -ComObject 'V83.COMConnector'
$agent = $connector.ConnectAgent($agentEndpoint)
$clusters = @($agent.GetClusters())

if ($clusters.Count -eq 0) {
    Write-Output 'NO_CLUSTERS'
    exit 0
}

$terminated = 0
foreach ($cluster in $clusters) {
    $sessions = @($agent.GetClusterSessions($cluster))
    foreach ($session in $sessions) {
        $sessionRef = [string]$session.InfoBaseName
        if ($sessionRef -ieq $ref) {
            [void]$agent.TerminateSession($cluster, $session)
            $terminated++
        }
    }
}

Write-Output "TERMINATED=$terminated"
exit 0
"#;

pub async fn terminate_sessions(config: &AppConfig) -> Result<u32> {
    let agent_endpoint = format!("tcp://{}:1540", config.database.server);

    info!(
        server = %config.database.server,
        reference = %config.database.reference,
        "завершение сеансов через V83.COMConnector"
    );

    let output = tokio::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            SESSION_SCRIPT,
        ])
        .env("OBN_SERVER", &config.database.server)
        .env("OBN_REF", &config.database.reference)
        .env("OBN_AGENT_ENDPOINT", &agent_endpoint)
        .output()
        .await
        .context("не удалось запустить PowerShell для COMConnector")?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    if !output.status.success() {
        anyhow::bail!(
            "COMConnector завершил сеансы с ошибкой ({}): {stdout} {stderr}",
            output.status
        );
    }

    let terminated = stdout
        .lines()
        .find_map(|line| line.strip_prefix("TERMINATED="))
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);

    info!(terminated, "сеансы завершены");
    Ok(terminated)
}
