const MAIL_SCRIPT: &str = r#"
param(
    [Parameter(Mandatory = $true)][string]$Subject,
    [Parameter(Mandatory = $true)][string]$Body
)

$ErrorActionPreference = 'Stop'
$outlook = New-Object -ComObject Outlook.Application
$mail = $outlook.CreateItem(0)
$mail.Subject = $Subject
$mail.Body = $Body
$mail.Send()
Write-Output 'SENT'
exit 0
"#;

use anyhow::{Context, Result};
use tracing::warn;

pub async fn send_outlook_mail(subject: &str, body: &str) -> Result<()> {
    let output = tokio::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            MAIL_SCRIPT,
            "-Subject",
            subject,
            "-Body",
            body,
        ])
        .output()
        .await
        .context("не удалось запустить PowerShell для Outlook")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("Outlook COM ошибка: {stderr}");
    }

    Ok(())
}

pub async fn notify_safe(subject: &str, body: &str) {
    if let Err(err) = send_outlook_mail(subject, body).await {
        warn!(error = %err, "не удалось отправить письмо через Outlook");
    }
}
