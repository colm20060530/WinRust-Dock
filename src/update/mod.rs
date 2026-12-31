//! Local installation metadata only. Updates run only from the open installer.
use crate::*;
// Only retire the two exact files shipped with Dock 1.0.6, never an independent install.
pub(crate) fn retire_106_preview(dir: &std::path::Path) {
    use sha2::{Digest, Sha256};
    for (name, len, digest) in [
        ("rustyfiles.exe",105690112u64,"193970bf5452cfc9344e6e644446ac53ffd1c4fb4ba40c2bafd7a46b6cae3c28"),
        ("DirectLook-LICENSE.txt",1082,"38d886dd688e01bb99f248997323abeac0643f801de267d841d019d1b9741179"),
    ] {
        let path = dir.join(name);
        if !path.symlink_metadata().is_ok_and(|m| m.is_file() && m.len()==len) {continue}
        let Ok(mut file) = fs::File::open(&path) else {continue};
        let mut hash = Sha256::new();
        if std::io::copy(&mut file,&mut hash).is_ok() && format!("{:x}",hash.finalize())==digest {
            drop(file);
            let _ = fs::remove_file(path);
        }
    }
}

const ARP: &str = r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\WinRust";

fn home() -> PathBuf {
    program_files().join("WinRust")
}

fn self_exe() -> PathBuf {
    home().join("WinRust.exe")
}

pub(crate) fn current() -> &'static str { "1.0.12" }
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

fn fetch(name: &str, max: usize, dest: Option<&Path>) -> Result<Vec<u8>, String> {
    let curl = PathBuf::from(env::var_os("SystemRoot").ok_or("Windows directory")?)
        .join(r"System32\curl.exe");
    let mut cmd = Command::new(&curl);
    cmd.creation_flags(0x08000000).args(["-q","--fail","--silent","--location","--max-time","120",
        "--max-filesize",&max.to_string(),"--proto","=https","--proto-redir","=https"]);
    if let Some(path) = dest { cmd.arg("-o").arg(path); }
    let out = cmd.arg(format!("{RELEASE}/{name}")).output()
        .map_err(|e| format!("无法启动 {} 获取 {name}：{e}",curl.display()))?;
    if !out.status.success() || out.stdout.len()>max {
        return Err(format!("无法获取 {name}（curl {}），请检查网络或发布状态。",out.status));
    }
    Ok(out.stdout)
}

// Called only by the copy whose signed release manifest was verified by the installer.
pub(crate) fn apply_embedded() -> Result<(), String> {
    crate::install::init()?;
    let mut changed: Vec<(PathBuf, PathBuf)> = Vec::new();
    let work = program_files().join(format!("Dock-stage-{}", std::process::id()));
    fs::create_dir(&work).map_err(|e| e.to_string())?;
    let result = (|| -> std::io::Result<()> {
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
        // Reuse the existing startup entries on upgrades, including installations made in limited mode.
        for (task, path, args) in [
            ("rs-overlay",rx_dir().join("rs-shell.exe"),"--overlay"),
            ("rs-launcher",prog_dir().join("rs-launcher.exe"),""),
            ("reshell",bar_dir().join("reshell.exe"),""),
        ] {
            if path.is_file() && let Some(enabled) = crate::task::enabled(task).map_err(std::io::Error::other)? {
                crate::install::user_task(task,&path,args,true,crate::task::When::Logon)
                    .map_err(std::io::Error::other)?;
                if !enabled { crate::task::set_enabled(task,false).map_err(std::io::Error::other)?; }
            }
        }
        if !winrust_common::reg::set_dword(ARP,"DockAdmin",1) {
            return Err(std::io::Error::other("无法更新 WinRust 组件的管理员权限设置"));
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
    if result.is_ok() { for dir in [rx_dir(),files_dir()] { retire_106_preview(&dir); } }
    // Executables still mapped by Windows stay in this protected directory until next login.
    let _ = fs::remove_dir_all(work);
    result.map_err(|e| e.to_string())
}

pub(crate) fn check_and_apply() -> Result<String,String> {
    // Do not write to Program Files to answer a read-only version check.
    let result = check_release();
    if let Err(e) = &result { log(&format!("Dock update: {e}")); }
    result
}

fn check_release() -> Result<String,String> {
    let text=fetch("manifest.txt",65536,None)?;
    let signature=fetch("manifest.sig",512,None)?;
    let sig=std::str::from_utf8(&signature).map_err(|_|"签名格式无效")?;
    let m=manifest::verify(&text,sig.trim(),KEY.trim())?;
    let latest=manifest::ver(&m.version).ok_or("版本号无效")?;
    let own=manifest::ver(&format!("v{}",current())).ok_or("本地版本无效")?;
    let installed=reg_str(ARP,"DisplayVersion").and_then(|s|manifest::ver(&format!("v{}",s.trim_start_matches('v')))).unwrap_or_default();
    if latest < own && installed < own {
        return Ok(format!("当前安装器 {} 高于线上正式版 {}，未更改已安装组件。",current(),m.version));
    }
    if latest <= own && (!self_exe().is_file() || installed >= own) {
        return Ok(format!("已是最新版本 {}",current()));
    }
    if latest < own || latest < installed { return Err("已拒绝降级".into()); }
    let hash=m.files.iter().find(|(_,n)|n=="WinRust.exe").ok_or("缺少安装器摘要")?;
    if !winrust_common::proc::elevated() {
        return Err("发现新版本，请右键安装包，选择「以管理员身份运行」后更新。".into());
    }
    let dir = program_files().join(format!("Dock-release-{}-{}",std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos()));
    fs::create_dir(&dir).map_err(|e|format!("无法创建更新目录 {}：{e}",dir.display()))?;
    let result=download_release(&dir,&hash.0,&m.version);
    let _=fs::remove_dir_all(dir);
    result
}

fn download_release(dir:&Path,expected:&str,version:&str)->Result<String,String> {
    let exe=dir.join("WinRust.exe");
    fetch("WinRust.exe",134217728,Some(&exe))?;
    if manifest::sha256_hex(&fs::read(&exe).map_err(|e|format!("读取 {} 失败：{e}",exe.display()))?) != expected { return Err("安装器校验失败".into()); }
    match unsafe { crate::ui::restore_choice(std::ptr::null_mut()) } {
        Some(true) => crate::install::checkpoint()?,
        Some(false) => (),
        None => return Ok("已取消更新".into()),
    }
    let status=Command::new(&exe).arg("--apply-dock-release").creation_flags(0x08000000).status().map_err(|e|format!("启动 {} 失败：{e}",exe.display()))?;
    if !status.success() { return Err("更新失败，请检查文件占用及安装日志。".into()); }
    let me=env::current_exe().map_err(|e|e.to_string())?;
    if me != self_exe() && let Err(e)=swap::swap_all(&exe,&[me]) {
        return Err(format!("组件已更新，启动文件未替换：{e}"));
    }
    Ok(format!("已更新至 {}，请重新登录以加载新版组件。",version))
}
