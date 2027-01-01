#![windows_subsystem = "windows"]

use std::ffi::OsStr;
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x08000000;
const MB_OK: u32 = 0x00000000;
const MB_YESNO: u32 = 0x00000004;
const MB_ICONERROR: u32 = 0x00000010;
const MB_ICONINFORMATION: u32 = 0x00000040;
const IDYES: i32 = 6;

const PAYLOAD_ZIP: &[u8] = include_bytes!("payload.zip");

const VERSION: &str = "1.3.0";
/// Build this installer with `--cfg tempest` to get the Vortex Tempest Edition texts.
/// It installs into its own folder, next to the normal app. Both read the same playlists and
/// settings, which live in `%LOCALAPPDATA%\Vortex` whatever folder the program runs from.
const NAME: &str = if cfg!(tempest) { "Vortex Tempest" } else { "Vortex" };
/// Folder and "Add or remove programs" key.
const ID: &str = if cfg!(tempest) { "VortexTempest" } else { "Vortex" };

#[link(name = "user32")]
extern "system" {
    fn MessageBoxW(hwnd: isize, text: *const u16, caption: *const u16, flags: u32) -> i32;
}

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

fn msg_box(title: &str, text: &str, flags: u32) -> i32 {
    let t = wide(text);
    let c = wide(title);
    unsafe { MessageBoxW(0, t.as_ptr(), c.as_ptr(), flags) }
}

fn install_dir() -> Result<PathBuf, String> {
    let local = std::env::var_os("LOCALAPPDATA")
        .ok_or_else(|| "No se encontró la carpeta LOCALAPPDATA de Windows.".to_string())?;
    Ok(PathBuf::from(local).join(ID))
}

/// Absolute path of a Windows tool, so a same-named file beside our .exe is never run.
fn system32(tool: &str) -> std::path::PathBuf {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    std::path::Path::new(&root).join("System32").join(tool)
}

fn run_hidden(program: &str, args: &[&str]) -> Result<(), String> {
    let path = match program {
        "powershell.exe" => system32("WindowsPowerShell\\v1.0\\powershell.exe"),
        other => system32(other),
    };
    let out = Command::new(path)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Error ejecutando {program}: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr);
        Err(format!("{program} devolvió error: {stderr}"))
    }
}

fn stop_existing() {
    let _ = Command::new(system32("taskkill.exe"))
        .args(["/F", "/IM", "vortex.exe"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    std::thread::sleep(std::time::Duration::from_millis(400));
}

fn extract_payload(dest: &Path) -> Result<(), String> {
    fs::create_dir_all(dest).map_err(|e| format!("No se pudo crear {}: {e}", dest.display()))?;
    let tmp_zip = std::env::temp_dir().join("vortex_setup_payload.zip");
    fs::write(&tmp_zip, PAYLOAD_ZIP)
        .map_err(|e| format!("No se pudo escribir el paquete temporal: {e}"))?;

    let zip_str = tmp_zip.to_string_lossy().to_string();
    let dest_str = dest.to_string_lossy().to_string();

    // Try fast native Windows tar.exe first, then fall back to PowerShell Expand-Archive
    let tar_ok = run_hidden("tar.exe", &["-xf", &zip_str, "-C", &dest_str]).is_ok();
    if !tar_ok {
        let ps = format!(
            "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
            zip_str.replace('\'', "''"),
            dest_str.replace('\'', "''")
        );
        run_hidden("powershell.exe", &["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps])?;
    }

    let _ = fs::remove_file(&tmp_zip);
    if !dest.join("vortex.exe").is_file() {
        return Err("La extracción finalizó pero falta vortex.exe en el destino.".into());
    }
    Ok(())
}

fn write_uninstaller(dest: &Path) -> Result<(), String> {
    let ps1 = r#"param([switch]$Silent)
Add-Type -AssemblyName PresentationFramework -ErrorAction SilentlyContinue
if (-not $Silent) {
    $res = [System.Windows.MessageBox]::Show(
        "¿Deseas desinstalar __NAME__ de tu equipo?`n`nTu configuración y playlists se conservan.",
        "Desinstalar __NAME__",
        "YesNo",
        "Question"
    )
    if ($res -ne "Yes") { exit 0 }
}
Stop-Process -Name "vortex" -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 500
$desktop = [Environment]::GetFolderPath("Desktop")
Remove-Item (Join-Path $desktop "__NAME__.lnk") -Force -ErrorAction SilentlyContinue
$startDir = Join-Path ([Environment]::GetFolderPath("Programs")) "__NAME__"
Remove-Item $startDir -Recurse -Force -ErrorAction SilentlyContinue
Remove-Item "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\__ID__" -Recurse -Force -ErrorAction SilentlyContinue
$installDir = Split-Path -Parent $MyInvocation.MyCommand.Path
# Only drop the vortex:// links if they open this copy.
$open = (Get-ItemProperty "HKCU:\Software\Classes\vortex\shell\open\command" -ErrorAction SilentlyContinue).'(default)'
if ($open -and $open.Contains("$installDir\vortex.exe")) {
    Remove-Item "HKCU:\Software\Classes\vortex" -Recurse -Force -ErrorAction SilentlyContinue
}
# Delete only the program: playlists live in this folder too. rmdir without /s keeps it if not empty.
$files = @("vortex.exe", "vortex.ico", "LICENSE", "Uninstall-Vortex.ps1", "Uninstall-Vortex.bat") | ForEach-Object { "`"$installDir\$_`"" }
Start-Process cmd.exe -WindowStyle Hidden -ArgumentList "/c ping 127.0.0.1 -n 2 > nul & del /f /q $($files -join ' ') & rmdir `"$installDir`""
if (-not $Silent) {
    [System.Windows.MessageBox]::Show("__NAME__ se ha desinstalado correctamente.", "Desinstalar __NAME__", "OK", "Information") | Out-Null
}
"#;
    let ps1 = ps1.replace("__NAME__", NAME).replace("__ID__", ID);
    fs::write(dest.join("Uninstall-Vortex.ps1"), ps1)
        .map_err(|e| format!("Error creando desinstalador: {e}"))?;
    let bat = "@echo off\r\npowershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File \"%~dp0Uninstall-Vortex.ps1\"\r\n";
    fs::write(dest.join("Uninstall-Vortex.bat"), bat)
        .map_err(|e| format!("Error creando lanzador de desinstalación: {e}"))?;
    Ok(())
}

fn register_shortcuts_and_registry(dest: &Path) -> Result<(), String> {
    let dest_esc = dest.to_string_lossy().replace('\'', "''");
    let always_links = if cfg!(tempest) { "$false" } else { "$true" };
    let script = format!(
        r#"$ErrorActionPreference = 'Stop'
$dest = '{dest_esc}'
$exe = Join-Path $dest 'vortex.exe'
$ico = Join-Path $dest 'vortex.ico'
$uninst = Join-Path $dest 'Uninstall-Vortex.bat'

$ws = New-Object -ComObject WScript.Shell

# Desktop shortcut
$desktop = [Environment]::GetFolderPath('Desktop')
$sc1 = $ws.CreateShortcut((Join-Path $desktop '{NAME}.lnk'))
$sc1.TargetPath = $exe
$sc1.WorkingDirectory = $dest
$sc1.IconLocation = "$ico,0"
$sc1.Description = 'Vortex — Reproductor de música nativo 100% Rust'
$sc1.Save()

# Start Menu shortcuts
$startDir = Join-Path ([Environment]::GetFolderPath('Programs')) '{NAME}'
New-Item -ItemType Directory -Path $startDir -Force | Out-Null
$sc2 = $ws.CreateShortcut((Join-Path $startDir '{NAME}.lnk'))
$sc2.TargetPath = $exe
$sc2.WorkingDirectory = $dest
$sc2.IconLocation = "$ico,0"
$sc2.Description = 'Vortex — Reproductor de música nativo 100% Rust'
$sc2.Save()

$sc3 = $ws.CreateShortcut((Join-Path $startDir 'Desinstalar {NAME}.lnk'))
$sc3.TargetPath = $uninst
$sc3.WorkingDirectory = $dest
$sc3.IconLocation = "$ico,0"
$sc3.Description = 'Desinstalar {NAME}'
$sc3.Save()

# Add/Remove Programs (HKCU — no Admin required)
$reg = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{ID}'
New-Item -Path $reg -Force | Out-Null
Set-ItemProperty -Path $reg -Name 'DisplayName' -Value '{NAME}'
Set-ItemProperty -Path $reg -Name 'DisplayVersion' -Value '{VERSION}'
Set-ItemProperty -Path $reg -Name 'Publisher' -Value 'sasukelol21'
Set-ItemProperty -Path $reg -Name 'DisplayIcon' -Value $ico
Set-ItemProperty -Path $reg -Name 'InstallLocation' -Value $dest
Set-ItemProperty -Path $reg -Name 'UninstallString' -Value "`"$uninst`""
Set-ItemProperty -Path $reg -Name 'QuietUninstallString' -Value "powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$(Join-Path $dest 'Uninstall-Vortex.ps1')`" -Silent"
Set-ItemProperty -Path $reg -Name 'EstimatedSize' -Type DWord -Value 25000
Set-ItemProperty -Path $reg -Name 'NoModify' -Type DWord -Value 1
Set-ItemProperty -Path $reg -Name 'NoRepair' -Type DWord -Value 1

# Register vortex:// share URL protocol
$proto = 'HKCU:\Software\Classes\vortex'
# Tempest never takes the links away from a normal Vortex that already has them.
if ({always_links} -or -not (Test-Path "$proto\shell\open\command")) {{
New-Item -Path "$proto\DefaultIcon" -Force | Out-Null
New-Item -Path "$proto\shell\open\command" -Force | Out-Null
Set-ItemProperty -Path $proto -Name '(default)' -Value 'URL:Vortex Music Protocol'
Set-ItemProperty -Path $proto -Name 'URL Protocol' -Value ''
Set-ItemProperty -Path "$proto\DefaultIcon" -Name '(default)' -Value "`"$ico`",0"
Set-ItemProperty -Path "$proto\shell\open\command" -Name '(default)' -Value "`"$exe`" `"%1`""
}}
"#
    );
    run_hidden(
        "powershell.exe",
        &["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &script],
    )
}

fn do_install(silent: bool) -> Result<PathBuf, String> {
    let dest = install_dir()?;
    if !silent {
        let prompt = format!(
            "¿Deseas instalar {NAME} {VERSION} en tu equipo?\n\n\
             Carpeta: {}\n\n\
             {}\
             • Reproductor 100 % Rust nativo con núcleo integrado (~65 MB RAM)\n\
             • Crea accesos directos en el Escritorio y Menú Inicio\n\
             • Registra enlaces vortex:// y desinstalador de Windows\n\
             • Actualizador integrado · Creado por sasukelol21",
            dest.display(),
            if cfg!(tempest) {
                "Se instala aparte de Vortex: los dos comparten tus playlists.\n\n"
            } else {
                ""
            }
        );
        if msg_box(
            &format!("Instalador de {NAME} {VERSION}"),
            &prompt,
            MB_YESNO | MB_ICONINFORMATION,
        ) != IDYES
        {
            std::process::exit(0);
        }
    }

    stop_existing();
    extract_payload(&dest)?;
    write_uninstaller(&dest)?;
    register_shortcuts_and_registry(&dest)?;
    Ok(dest)
}

fn main() {
    let silent = std::env::args().any(|a| a.eq_ignore_ascii_case("--silent") || a.eq_ignore_ascii_case("/S"));
    let relaunch = std::env::args().any(|a| a.eq_ignore_ascii_case("--relaunch"));
    match do_install(silent) {
        Ok(dest) => {
            if silent && relaunch {
                let _ = Command::new(dest.join("vortex.exe"))
                    .current_dir(&dest)
                    .spawn();
            } else if !silent {
                let done = format!(
                    "¡{NAME} {VERSION} se ha instalado correctamente en:\n{}\n\n¿Quieres abrirlo ahora mismo?",
                    dest.display()
                );
                if msg_box(
                    &format!("{NAME} {VERSION} instalado"),
                    &done,
                    MB_YESNO | MB_ICONINFORMATION,
                ) == IDYES
                {
                    let _ = Command::new(dest.join("vortex.exe"))
                        .current_dir(&dest)
                        .spawn();
                }
            }
        }
        Err(err) => {
            if !silent {
                msg_box(
                    "Error al instalar Vortex",
                    &format!("No se pudo completar la instalación:\n\n{err}"),
                    MB_OK | MB_ICONERROR,
                );
            }
            std::process::exit(1);
        }
    }
}
