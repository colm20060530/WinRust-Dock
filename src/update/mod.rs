//! Local installation metadata only. Updates run only from the open installer.
use crate::*;
// Pinned DirectLook runtime. No shell registration, updater or login task.
fn look_files() -> std::io::Result<[(&'static str, Vec<u8>); 2]> {
    use std::io::Read;
    use sha2::{Digest, Sha256};
    let mut bytes = Vec::with_capacity(105690112);
    flate2::read::GzDecoder::new(&include_bytes!("../../payload/directlook.gz")[..])
        .take(105690113).read_to_end(&mut bytes)?;
    if format!("{:x}", Sha256::digest(&bytes)) != "193970bf5452cfc9344e6e644446ac53ffd1c4fb4ba40c2bafd7a46b6cae3c28" {
        return Err(std::io::Error::other("DirectLook checksum mismatch"));
    }
    Ok([("rustyfiles.exe", bytes), ("DirectLook-LICENSE.txt", include_bytes!("../../DirectLook-LICENSE.txt").to_vec())])
}

pub(crate) fn install_look(dir: &std::path::Path) -> Result<(), String> {
    for (name, bytes) in look_files().map_err(|e| e.to_string())? {
        let dst = dir.join(name);
        if fs::read(&dst).is_ok_and(|v| v == bytes) { continue; }
        let tmp = dir.join(format!("{}.{}.new", name, std::process::id()));
        fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
        if let Err(e) = fs::rename(&tmp, &dst) {
            let _ = fs::remove_file(tmp);
            return Err(e.to_string());
        }
    }
    Ok(())
}

const ARP: &str = r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\WinRust";

fn home() -> PathBuf {
    program_files().join("WinRust")
}

fn self_exe() -> PathBuf {
    home().join("WinRust.exe")
}

pub(crate) fn current() -> &'static str { "1.0.6" }
pub(crate) fn updater_sync() {
    if PLUGINS.iter().any(|p| (p.installed)()) {
        soft("WinRust", register_local());
    } else {
        let _ = crate::task::delete("WinRust-update");
        let _ = run("reg", &["delete", ARP, "/f"]);
        let _ = fs::remove_dir_all(home()); // fails harmlessly if this very copy is running
    }
}

fn register_local() -> Result<(), String> {
    let me = env::current_exe().map_err(|e| e.to_string())?;
    fs::create_dir_all(home()).map_err(|e| e.to_string())?;
    let same = me.canonicalize().ok().zip(self_exe().canonicalize().ok()).is_some_and(|(a, b)| a == b);
    if !same {
        put(&me, &self_exe())?;
    }
    let exe = self_exe().display().to_string();
    let uninstall = format!("\"{exe}\" rollback --yes");
    let vals = [("DisplayName", "REG_SZ", "WinRust Dock"), ("DisplayVersion", "REG_SZ", current()), ("Publisher", "REG_SZ", "colm20060530"), ("DisplayIcon", "REG_SZ", &exe), ("UninstallString", "REG_SZ", &uninstall), ("NoModify", "REG_DWORD", "1"), ("NoRepair", "REG_DWORD", "1")];
    for (name, kind, data) in vals {
        soft(t!("нет записи в «Установленных приложениях»", "no entry in Installed apps", ja: "インストール済みアプリに登録されませんでした", pt: "sem entrada em Aplicativos instalados", zh: "未添加到“已安装的应用”", es: "no hay entrada en Aplicaciones instaladas", de: "kein Eintrag unter „Installierte Apps“", fr: "aucune entrée dans les applications installées", tr: "Yüklü uygulamalar listesinde kayıt yok", tw: "「已安裝的應用程式」中沒有項目"), run("reg", &["add", ARP, "/v", name, "/t", kind, "/d", data, "/f"]));
    }
    Ok(())
}

mod manifest;
mod swap;
const RELEASE: &str = "https://github.com/colm20060530/WinRust-Dock/releases/latest/download";
const KEY: &str = include_str!("../../dock-key.pub");

fn targets(name: &str) -> Vec<PathBuf> {
    match name {
        "rs.exe" | "rs-launcher.exe" => vec![prog_dir().join(name)],
        "Task manager.exe" => vec![tm_dir().join("rtaskmgr-win32.exe")],
        "rs-du.exe" => vec![tm_dir().join(name)],
        "topbar.exe" | "reshell.exe" | "oxid-settings.exe" => vec![bar_dir().join(name)],
        "rust-explorer.exe" => vec![rx_dir().join(name), files_dir().join(FILES_EXE)],
        "rs-shell.exe" => vec![rx_dir().join(name)],
        "rs-wallpaper.exe" | "rust-settings.exe" => vec![st_dir().join(name)],
        "wiztree.exe" => vec![wz_dir().join(name)],
        "photoview.exe" => vec![pv_dir().join(name)],
        _ => vec![],
    }
}

fn fetch(dir: &Path, name: &str, max: &str) -> Result<(), String> {
    let status = PathBuf::from(env::var_os("SystemRoot").ok_or("Windows directory")?)
        .join(r"System32\curl.exe");
    let ok = Command::new(status).creation_flags(0x08000000)
        .args(["-q","--fail","--silent","--location","--max-time","120","--max-filesize",max,
               "--proto","=https","--proto-redir","=https","-o"])
        .arg(dir.join(name)).arg(format!("{RELEASE}/{name}")).status().map_err(|e| e.to_string())?;
    if ok.success() { Ok(()) } else { Err(format!("无法获取 {name}，请检查网络或发布状态。")) }
}

// Called only by the copy whose signed release manifest was verified by the installer.
pub(crate) fn apply_embedded() -> Result<(), String> {
    let mut changed: Vec<(PathBuf, PathBuf)> = Vec::new();
    let work = program_files().join(format!("Dock-stage-{}", std::process::id()));
    fs::create_dir(&work).map_err(|e| e.to_string())?;
    let result = (|| -> std::io::Result<()> {
        let folders = [rx_dir().join("rust-explorer.exe"), files_dir().join(FILES_EXE)];
        if folders.iter().any(|p| p.is_file()) {
            for (name, bytes) in look_files()? {
                for exe in folders.iter().filter(|p| p.is_file()) {
                    let dest = exe.with_file_name(name);
                    if fs::read(&dest).is_ok_and(|v| v == bytes) { continue; }
                    let tmp = work.join(format!("new-{}",changed.len()));
                    let old = work.join(format!("old-{}",changed.len()));
                    fs::write(&tmp, &bytes)?;
                    if dest.try_exists()? { fs::rename(&dest, &old)?; }
                    changed.push((dest.clone(),old));
                    fs::rename(tmp,dest)?;
                }
            }
        }
        for (name, bytes) in PAYLOAD {
            for dest in targets(name).into_iter().filter(|p| p.is_file()) {
                if fs::read(&dest)? == bytes { continue; }
                let idx = changed.len();
                let tmp = work.join(format!("new-{idx}"));
                let old = work.join(format!("old-{idx}"));
                fs::write(&tmp, bytes)?;
                fs::rename(&dest, &old)?;
                changed.push((dest.clone(),old));
                fs::rename(tmp,dest)?;
            }
        }
        if self_exe().is_file() {
            let old=work.join("old-launcher");
            fs::rename(self_exe(), &old)?;
            changed.push((self_exe(), old));
            fs::copy(env::current_exe()?,self_exe())?;
            register_local().map_err(std::io::Error::other)?;
        }
        Ok(())
    })();
    if result.is_err() {
        let mut restored = true;
        for (dst, old) in changed.iter().rev() {
            if old.exists() {
                if fs::rename(old, dst).is_err() { restored = false; }
            } else if dst.exists() && fs::remove_file(dst).is_err() { restored = false; }
        }
        if !restored { return Err(format!("请保留恢复目录 {}", work.display())); }
    }
    // Executables still mapped by Windows stay in this protected directory until next login.
    let _ = fs::remove_dir_all(work);
    result.map_err(|e| e.to_string())
}

pub(crate) fn check_and_apply() -> Result<String,String> {
    let dir = program_files().join(format!("Dock-release-{}",std::process::id()));
    fs::create_dir(&dir).map_err(|e|e.to_string())?;
    let result = download_release(&dir);
    let _ = fs::remove_dir_all(dir);
    result
}

fn download_release(dir: &Path) -> Result<String,String> {
    fetch(dir,"manifest.txt","65536")?;
    fetch(dir,"manifest.sig","512")?;
    let text=fs::read(dir.join("manifest.txt")).map_err(|e|e.to_string())?;
    let sig=fs::read_to_string(dir.join("manifest.sig")).map_err(|e|e.to_string())?;
    let m=manifest::verify(&text,sig.trim(),KEY.trim())?;
    let latest=manifest::ver(&m.version).ok_or("版本号无效")?;
    let own=manifest::ver(&format!("v{}",current())).ok_or("本地版本无效")?;
    let installed=reg_str(ARP,"DisplayVersion").and_then(|s|manifest::ver(&format!("v{}",s.trim_start_matches('v')))).unwrap_or_default();
    if latest <= own && (!self_exe().is_file() || installed >= own) {
        return Ok(format!("已是最新版本 {}",current()));
    }
    if latest < own || latest < installed { return Err("已拒绝降级".into()); }
    let hash=m.files.iter().find(|(_,n)|n=="WinRust.exe").ok_or("缺少安装器摘要")?;
    fetch(dir,"WinRust.exe","134217728")?;
    let exe=dir.join("WinRust.exe");
    if manifest::sha256_hex(&fs::read(&exe).map_err(|e|e.to_string())?) != hash.0 { return Err("安装器校验失败".into()); }
    match unsafe { crate::ui::restore_choice(std::ptr::null_mut()) } {
        Some(true) => crate::install::checkpoint()?,
        Some(false) => (),
        None => return Ok("已取消更新".into()),
    }
    let status=Command::new(&exe).arg("--apply-dock-release").creation_flags(0x08000000).status().map_err(|e| e.to_string())?;
    if !status.success() { return Err("更新失败，请检查文件占用及安装日志。".into()); }
    let me=env::current_exe().map_err(|e|e.to_string())?;
    if me != self_exe() && let Err(e)=swap::swap_all(&exe,&[me]) {
        return Err(format!("组件已更新，启动文件未替换：{e}"));
    }
    Ok(format!("已更新至 {}，请重新登录以加载新版组件。",m.version))
}
