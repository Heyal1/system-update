//! Tauri commands that spawn the underlying update tools and stream their
//! output to the frontend as structured [`TaskEvent`]s over an IPC channel.

use std::process::Stdio;

use tauri::ipc::Channel;
use tokio::io::AsyncReadExt;
use tokio::process::Command;
use tokio::sync::mpsc;

use crate::parser::{LineParser, StoreParser, TaskEvent, WindowsUpdateParser, WingetParser};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn base_command(program: &str) -> Command {
    let cmd = Command::new(program);
    #[cfg(windows)]
    let cmd = {
        let mut cmd = cmd;
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd
    };
    cmd
}

fn powershell(script: &str) -> Command {
    let mut cmd = base_command("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-Command",
        script,
    ]);
    cmd
}

/// Reads a byte stream and emits segments split on `\n`, `\r` and backspace,
/// so console progress redraws (winget rewrites its progress line with `\r`)
/// arrive as individual updates.
async fn read_segments<R>(mut reader: R, tx: mpsc::UnboundedSender<String>)
where
    R: tokio::io::AsyncRead + Unpin,
{
    let mut pending = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        let n = match reader.read(&mut chunk).await {
            Ok(0) | Err(_) => break,
            Ok(n) => n,
        };
        for &byte in &chunk[..n] {
            if matches!(byte, b'\n' | b'\r' | 0x08) {
                if !pending.is_empty() {
                    let _ = tx.send(String::from_utf8_lossy(&pending).into_owned());
                    pending.clear();
                }
            } else {
                pending.push(byte);
            }
        }
    }
    if !pending.is_empty() {
        let _ = tx.send(String::from_utf8_lossy(&pending).into_owned());
    }
}

async fn run_streaming(
    mut cmd: Command,
    parser: &mut dyn LineParser,
    channel: &Channel<TaskEvent>,
    spawn_error_hint: &str,
) -> Result<i32, String> {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd.spawn().map_err(|err| {
        if err.kind() == std::io::ErrorKind::NotFound {
            spawn_error_hint.to_string()
        } else {
            format!("Failed to start process: {err}")
        }
    })?;

    let (tx, mut rx) = mpsc::unbounded_channel::<String>();
    let stdout = child.stdout.take().expect("stdout was piped");
    let stderr = child.stderr.take().expect("stderr was piped");
    let out_task = tauri::async_runtime::spawn(read_segments(stdout, tx.clone()));
    let err_task = tauri::async_runtime::spawn(read_segments(stderr, tx));

    while let Some(segment) = rx.recv().await {
        for event in parser.parse_line(&segment) {
            let _ = channel.send(event);
        }
    }
    let _ = out_task.await;
    let _ = err_task.await;

    let status = child
        .wait()
        .await
        .map_err(|err| format!("Failed to wait for process: {err}"))?;
    Ok(status.code().unwrap_or(-1))
}

async fn run_task(
    cmd: Command,
    mut parser: impl LineParser,
    channel: Channel<TaskEvent>,
    spawn_error_hint: &str,
) -> Result<(), String> {
    let exit_code = run_streaming(cmd, &mut parser, &channel, spawn_error_hint).await?;
    let _ = channel.send(TaskEvent::Done {
        exit_code,
        summary: parser.summary(exit_code),
    });
    Ok(())
}

/// Forces a Microsoft Store update scan for all installed Store apps via
/// the MDM WMI bridge (requires administrator rights).
#[tauri::command]
pub async fn run_store_update(on_event: Channel<TaskEvent>) -> Result<(), String> {
    let script = r#"
$ErrorActionPreference = 'Stop'
Write-Output '#PHASE|Triggering Microsoft Store update scan'
try {
  $result = Get-CimInstance -Namespace 'Root\cimv2\mdm\dmmap' -ClassName 'MDM_EnterpriseModernAppManagement_AppManagement01' | Invoke-CimMethod -MethodName UpdateScanMethod
  Write-Output ('#RETURN|' + $result.ReturnValue)
} catch {
  Write-Output ('#ERROR|' + $_.Exception.Message)
  exit 1
}
"#;
    run_task(
        powershell(script),
        StoreParser::default(),
        on_event,
        "PowerShell was not found on this system.",
    )
    .await
}

/// Upgrades every outdated package via the Windows Package Manager.
#[tauri::command]
pub async fn run_winget_upgrade(on_event: Channel<TaskEvent>) -> Result<(), String> {
    let mut cmd = base_command("winget");
    cmd.args([
        "upgrade",
        "--all",
        "--include-unknown",
        "--accept-package-agreements",
        "--accept-source-agreements",
        "--disable-interactivity",
    ]);
    run_task(
        cmd,
        WingetParser::default(),
        on_event,
        "winget was not found. Install \"App Installer\" from the Microsoft Store and try again.",
    )
    .await
}

/// Lists recommended (not yet installed) updates via the Windows Update
/// COM API, then kicks off an interactive Windows Update scan.
#[tauri::command]
pub async fn run_windows_update_scan(on_event: Channel<TaskEvent>) -> Result<(), String> {
    let script = r#"
$ErrorActionPreference = 'Stop'
Write-Output '#PHASE|Scanning for recommended updates'
try {
  $session = New-Object -ComObject Microsoft.Update.Session
  $searcher = $session.CreateUpdateSearcher()
  $result = $searcher.Search('IsInstalled=0 and IsHidden=0')
  Write-Output ('#COUNT|' + $result.Updates.Count)
  foreach ($update in $result.Updates) {
    $kb = (($update.KBArticleIDs) | ForEach-Object { 'KB' + $_ }) -join ' '
    Write-Output ('#UPDATE|' + ($update.Title -replace '\|', '/') + '|' + $kb)
  }
} catch {
  Write-Output ('#ERROR|' + $_.Exception.Message)
  exit 1
}
try {
  Start-Process -FilePath 'UsoClient.exe' -ArgumentList 'StartInteractiveScan' -WindowStyle Hidden
  Write-Output '#PHASE|Windows Update scan started'
} catch {
  Write-Output '#PHASE|Scan listed (could not launch UsoClient)'
}
"#;
    run_task(
        powershell(script),
        WindowsUpdateParser::default(),
        on_event,
        "PowerShell was not found on this system.",
    )
    .await
}
