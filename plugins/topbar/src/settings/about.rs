use super::*;

pub(super) const SECTION: usize = 5;

const CURRENT:&str="1.0.10";
pub(super) const READY:u32=WM_APP+91;
#[derive(Clone,Copy,PartialEq,Debug)]
enum Status { Idle, Checking, Current, New([u32;3]), Failed }
static STATUS:std::sync::Mutex<Status>=std::sync::Mutex::new(Status::Idle);
fn status()->Status { *STATUS.lock().unwrap_or_else(|e|e.into_inner()) }
fn version(s:&str)->Option<[u32;3]> {
    let mut parts=s.trim().strip_prefix('v').unwrap_or(s.trim()).split('.');
    let v=[parts.next()?.parse().ok()?,parts.next()?.parse().ok()?,parts.next()?.parse().ok()?];
    parts.next().is_none().then_some(v)
}
fn compare(tag:&str)->Status{
    match (version(tag),version(CURRENT)){
        (Some(v),Some(local)) if v>local=>Status::New(v),
        (Some(_),Some(_))=>Status::Current,
        _=>Status::Failed
    }
}
// Only the public release metadata, never the installer or local configuration.
fn query()->Option<Status>{
    use std::os::windows::process::CommandExt;
    let curl=std::path::PathBuf::from(std::env::var_os("SystemRoot")?).join(r"System32\curl.exe");
    let out=std::process::Command::new(curl).creation_flags(0x08000000)
        .args(["-q","--silent","--fail","--proto","=https","--max-time","8","--max-filesize","262144",
            "https://api.github.com/repos/colm20060530/WinRust-Dock/releases/latest"])
        .output().ok()?;
    if !out.status.success(){return None;}
    let json:serde_json::Value=serde_json::from_slice(&out.stdout).ok()?;
    if json["draft"]!=false || json["prerelease"]!=false{return None;}
    Some(compare(json["tag_name"].as_str()?))
}
pub(super) fn check(h:HWND){
    let hwnd=h as usize;
    if hwnd==0{return;}
    {
        let mut state=STATUS.lock().unwrap_or_else(|e|e.into_inner());
        if *state==Status::Checking{return;}
        *state=Status::Checking;
    }
    if std::thread::Builder::new().name("dock-version".into()).spawn(move||{
        let result=query().unwrap_or(Status::Failed);
        *STATUS.lock().unwrap_or_else(|e|e.into_inner())=result;
        unsafe {PostMessageW(hwnd as HWND,READY,0,0);}
    }).is_err(){*STATUS.lock().unwrap_or_else(|e|e.into_inner())=Status::Failed;}
}
pub(super) fn rows() -> Vec<Row> {
    let project = "https://github.com/colm20060530/WinRust-Dock";
    let version = String::from(CURRENT);
    let installer=winrust_common::install::self_exe();
    let available=installer.is_file();
    let hint=match status(){
        Status::Checking=>"正在查询正式版…".to_owned(),
        Status::New([a,b,c])=>format!("有新版本  v{a}.{b}.{c}"),
        Status::Current=>"已是最新版本".to_owned(),
        Status::Failed=>"查询失败，点击重试".to_owned(),
        Status::Idle=>"点击查询".to_owned(),
    };
    let copied = t!("Скопировано", "Copied", ar: "نُسخ", ja: "コピーしました", pt: "Copiado", zh: "已复制", es: "Copiado", de: "Kopiert", fr: "Copié", tr: "Kopyalandı", tw: "已複製", ko: "복사됨", uk: "Скопійовано");
    vec![
        head("WinRust"),
        Row::new(t!("Установленная версия", "Installed version", ar: "الإصدار المثبّت", ja: "インストール済みバージョン", pt: "Versão instalada", zh: "已安装版本", es: "Versión instalada", de: "Installierte Version", fr: "Version installée", tr: "Kurulu sürüm", tw: "已安裝版本", ko: "설치된 버전", uk: "Встановлена версія"), Kind::Action, {
            let version = version.clone();
            move |_| if unsafe { super::hist::set_text(WIN.get(), &version) } { COPIED.set(Some(0)) }
        }).hint(if COPIED.get() == Some(0) { copied } else { &version }),
        Row::new("检查新版本",Kind::Action,|_|check(WIN.get())).hint(hint),
        Row::new(if available {"打开安装器"} else {"下载官方安装包"},Kind::Action,move |_|unsafe{
            if available {crate::open(&wide(&installer.to_string_lossy()));}
            else {crate::open(&wide("https://github.com/colm20060530/WinRust-Dock/releases/latest"));}
        }).hint(if available{"手动更新"}else{"WinRust Dock"}),
        Row::new(if available{format!("本机安装器位置  {}",winrust_common::install::self_exe().display())}
            else{"未找到本机安装器，请从项目发布页下载 WinRust.exe。".into()},Kind::Note,|_|{}),
        Row::new("双击原来的 WinRust Dock 安装包，或点击上方「打开安装器」。在主面板点击「检查更新」，按提示完成更新。此页只查询版本，不自动安装。",Kind::Note,|_|{}),
        Row::new(t!("Скопировать лицензии значков", "Copy icon licenses", ar: "نسخ تراخيص الأيقونات", ja: "アイコンのライセンスをコピー", pt: "Copiar licenças dos ícones", zh: "复制图标许可证", es: "Copiar licencias de iconos", de: "Symbollizenzen kopieren", fr: "Copier les licences des icônes", tr: "Simge lisanslarını kopyala", tw: "複製圖示授權", ko: "아이콘 라이선스 복사", uk: "Скопіювати ліцензії значків"), Kind::Action, |_| {
            if unsafe { super::hist::set_text(WIN.get(), include_str!("../status/system-icons-NOTICES.txt")) } { COPIED.set(Some(1)) }
        }).hint(if COPIED.get() == Some(1) { copied } else { "" }),
        Row::new(t!("Проект на GitHub", "The project on GitHub", ar: "المشروع على GitHub", ja: "GitHub のプロジェクト", pt: "O projeto no GitHub", zh: "GitHub 上的项目", es: "El proyecto en GitHub", de: "Das Projekt auf GitHub", fr: "Le projet sur GitHub", tr: "GitHub'daki proje", tw: "GitHub 上的專案", ko: "GitHub 프로젝트", uk: "Проєкт на GitHub"), Kind::Action, move |_| unsafe { crate::open(&wide(project)) }).hint(project.trim_start_matches("https://")),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_versions_are_compared_numerically(){
        assert_eq!(compare("v1.0.10"),Status::New([1,0,10]));
        assert_eq!(compare(CURRENT),Status::Current);
        assert_eq!(compare("v1.0.7"),Status::Current);
        assert_eq!(compare("v2.0.0-beta"),Status::Failed);
    }
    #[test]
    fn the_section_is_the_last_one() {
        assert_eq!(sections().len(), SECTION + 1);
        assert_eq!(rows().iter().filter(|r| r.live()).count(), 5);
    }
}
