//! Bar settings: screenshot hotkeys, capture config, and rows.

use super::*;

mod names;
pub(super) use names::save_prefix;

pub(super) fn snip_toggle_label(snip: i18n::shortcuts::Shortcut, shot: i18n::shortcuts::Shortcut) -> String {
    match (snip.is_none(), shot.is_none()) {
        (true, true) => t!("Перехватывать снимки экрана", "Intercept screenshots", ar: "اعتراض لقطات الشاشة", ja: "スクリーンショットを横取り", pt: "Interceptar capturas de tela", zh: "接管截图", es: "Interceptar capturas de pantalla", tw: "接管截圖", uk: "Перехоплювати знімки екрана", fr: "Intercepter les captures d’écran", de: "Bildschirmfotos abfangen", tr: "Ekran görüntülerini yakala").into(),
        (true, false) => tf!("Перехватывать {}", "Intercept {}", ar: "اعتراض {}", ja: "{} を横取り", pt: "Interceptar {}", zh: "接管 {}", es: "Interceptar {}", tw: "接管 {}", uk: "Перехоплювати {}", fr: "Intercepter {}", de: "{} abfangen", tr: "{} yakala", shot.format()),
        (false, true) => tf!("Перехватывать {}", "Intercept {}", ar: "اعتراض {}", ja: "{} を横取り", pt: "Interceptar {}", zh: "接管 {}", es: "Interceptar {}", tw: "接管 {}", uk: "Перехоплювати {}", fr: "Intercepter {}", de: "{} abfangen", tr: "{} yakala", snip.format()),
        (false, false) => tf!("Перехватывать {} / {}", "Intercept {} / {}", ar: "اعتراض {} / {}", ja: "{} / {} を横取り", pt: "Interceptar {} / {}", zh: "接管 {} / {}", es: "Interceptar {} / {}", tw: "接管 {} / {}", uk: "Перехоплювати {} / {}", fr: "Intercepter {} / {}", de: "{} / {} abfangen", tr: "{} / {} yakala", snip.format(), shot.format()),
    }
}


/// The settings window while it waits for a new screenshot hotkey (0: it does not).
static RECORD_SLOT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static RECORD: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

thread_local! {
    /// Conflict message from the last rejected screenshot shortcut recording.
    static SHOT_CONFLICT: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Rejects a screenshot shortcut assignment if it collides with another active shortcut.
pub(super) fn check_screenshot_shortcut(action: i18n::shortcuts::Action, s: i18n::shortcuts::Shortcut, table: &i18n::shortcuts::Table, only_installed: bool) -> Result<(), i18n::shortcuts::Action> {
    match i18n::shortcuts::conflict_for(action, s, table, only_installed) {
        Some(other) => Err(other),
        None => Ok(()),
    }
}

/// Formats the localized conflict message shown when a recorded screenshot shortcut is rejected.
pub(super) fn shot_conflict_msg(other: i18n::shortcuts::Action) -> String {
    tf!(
        "Конфликт: уже занято действием «{}» ({})",
        "Conflict: already used by \"{}\" ({})", ar: "تعارض: مستخدم بالفعل بواسطة \"{}\" ({})",
        ja: "競合: 「{}」({}) で使用中",
        pt: "Conflito: já usado por \"{}\" ({})",
        zh: "冲突：已被「{}」({}) 占用", es: "Conflicto: ya en uso por «{}» ({})",
        tw: "衝突：已被「{}」({}) 使用", uk: "Конфлікт: уже зайнято дією «{}» ({})", fr: "Conflit : déjà utilisé par « {} » ({})", de: "Konflikt: bereits von „{}“ verwendet ({})", tr: "Çakışma: \"{}\" tarafından zaten kullanılıyor ({})",
        other.label(),
        other.tool().name()
    )
}

/// The keyboard hook's key press, while the settings wait for a new hotkey: true = taken. Esc keeps the old one.
pub(crate) unsafe fn record_key(vk: u32) -> bool {
    let h = RECORD.load(Relaxed) as HWND;
    // modifiers come with the key that follows them
    if h.is_null() || matches!(vk, 0x10..=0x12 | 0x5B | 0x5C | 0xA0..=0xA5 | 0xE8) {
        return false;
    }
    if GetForegroundWindow() != h {
        RECORD.store(0, Relaxed); // the window was left or closed: every key is the user's again
        return false;
    }
    let held = |k: u16| GetAsyncKeyState(k as i32) < 0;
    let set = [(VK_CONTROL, shotcfg::CTRL), (VK_SHIFT, shotcfg::SHIFT), (VK_MENU, shotcfg::ALT), (VK_LWIN, shotcfg::WIN), (VK_RWIN, shotcfg::WIN)]
        .into_iter().filter(|&(k, _)| held(k)).fold(vk, |s, (_, bit)| s | bit);
    if !matches!(vk as u16, VK_ESCAPE | VK_BACK | VK_DELETE) && !shotcfg::hotkey_allowed(set) { return true; }
    RECORD.store(0, Relaxed);
    PostMessageW(h, WM_APP + 86, set as usize, 0);
    true
}

const SHOT_KEYS: [i18n::shortcuts::Action; 5] = {
    use i18n::shortcuts::Action::*;
    [BarScreenshot, BarSnip, BarPinClipboard, BarPinsVisible, BarPinsPass]
};

pub(super) unsafe fn commit_key(h: HWND, set: u32) {
    use i18n::shortcuts as sc;
    let action = SHOT_KEYS[RECORD_SLOT.load(Relaxed)];
    let key = match (set & 255) as u16 {
        VK_ESCAPE => { InvalidateRect(h, null(), 0); return; }
        VK_DELETE | VK_BACK => sc::NONE,
        _ => shotcfg::to_shortcut(set),
    };
    let result = check_screenshot_shortcut(action, key, &sc::snapshot(), true)
        .map_err(shot_conflict_msg).and_then(|_| sc::set(action, key));
    if result.is_ok() && action == sc::Action::BarScreenshot { crate::set_opt(Opt::ShotKey, 0); }
    SHOT_CONFLICT.with(|c| *c.borrow_mut() = result.err());
    InvalidateRect(h, null(), 0);
}

fn key_row(index: usize) -> Row {
    let action = SHOT_KEYS[index];
    let key = if RECORD_SLOT.load(Relaxed) == index && RECORD.load(Relaxed) != 0 {
        t!("Нажмите клавиши… (Esc: отмена)", "Press the keys… (Esc cancels)", ar: "اضغط المفاتيح… (Esc يلغي)", ja: "キーを押してください… (Esc で中止)", pt: "Pressione as teclas… (Esc cancela)", zh: "请按键…（Esc 取消）", cs: "Stiskněte klávesy… (Esc zruší)", es: "Pulsa las teclas… (Esc para cancelar)", de: "Tasten drücken… (Esc zum Abbrechen)", fr: "Appuyez sur les touches… (Échap pour annuler)", tr: "Tuşlara basın… (Esc ile iptal)", tw: "請按下按鍵…（按 Esc 取消）", ko: "키를 누르세요… (Esc로 취소)", uk: "Натисніть клавіші… (Esc: скасувати)").to_string()
    } else {
        SHOT_CONFLICT.with_borrow(|m| m.clone()).filter(|_| RECORD_SLOT.load(Relaxed) == index)
            .unwrap_or_else(|| i18n::shortcuts::get(action).display())
    };
    Row::new(action.label(), Kind::Action, move |_| {
        SHOT_CONFLICT.with(|c| *c.borrow_mut() = None);
        RECORD_SLOT.store(index, Relaxed);
        RECORD.store(WIN.get() as usize, Relaxed);
    }).hint(key)
}

const SHOT_TEMPLATE: &str = "\
# WinRust screenshots. Save the file and the next screenshot uses it.
# folder = D:\\Screenshots
# name: %Y %m %d %H %M %S, %window (the program in front), %%
name = Screenshot %Y-%m-%d %H-%M-%S
#
# Upload (switched on in Bar settings > Screenshots). Nothing is sent while there is no url.
# method = POST            (GET, POST, PUT, PATCH)
# body = multipart         (multipart, form, json, xml, binary)
# file_field = file        (multipart: the field the picture goes in)
# field.NAME = value       (multipart and form fields; in form, %base64 is the picture)
# header.NAME = value
# template = {\"image\":\"%base64\",\"name\":\"%name\"}     (the json / xml body)
# link = attachments.0.url (where the address is in a JSON answer; empty: the whole answer is the address)
#
# catbox.moe:
# url = https://catbox.moe/user/api.php
# file_field = fileToUpload
# field.reqtype = fileupload
# field.userhash = your hash
#
# Discord webhook (keep ?wait=true, or Discord answers nothing):
# url = https://discord.com/api/webhooks/ID/TOKEN?wait=true
# link = attachments.0.url
";

/// The text to change and write back. None when the file exists but cannot be read exactly: writing would lose the user's settings.
fn shot_text() -> Option<String> {
    match std::fs::read(shot::cfg_file()) {
        Ok(b) => shotcfg::exact(&b),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(SHOT_TEMPLATE.replace('\n', "\r\n")),
        Err(_) => None,
    }
}

/// Opens the tray hide list (one exe name or icon GUID per line) in Notepad, writing a template on first use.
pub(super) unsafe fn edit_hide_file() {
    let file = appdata_file("topbar-hide-tray-icons.txt");
    if !file.is_file() {
        let _ = std::fs::write(&file, "# Tray icons to hide, one per line: an exe name (steam.exe) or a GUID as 32 hex digits.\n# Restart the bar to apply.\n");
    }
    let notepad = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default()).join(r"System32\notepad.exe");
    i18n::launch::executable_args(&notepad, &[&file.to_string_lossy()]);
}

/// Opens topbar-shot.txt in Notepad, in the user's own session (the bar runs elevated).
unsafe fn edit_shot_file() {
    let file = shot::cfg_file();
    if !file.is_file() {
        if let Some(text) = shot_text() { let _ = std::fs::write(&file, text); }
    }
    let notepad = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default()).join(r"System32\notepad.exe");
    i18n::launch::executable_args(&notepad, &[&file.to_string_lossy()]);
}

unsafe fn pick_folder(owner: HWND) -> Option<String> {
    use windows::Win32::{System::Com::*, UI::Shell::*};
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
    d.SetOptions(d.GetOptions().ok()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
    d.Show(Some(windows::Win32::Foundation::HWND(owner as _))).ok()?;
    let path = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
    let out = path.to_string().ok();
    CoTaskMemFree(Some(path.0 as _));
    out
}

/// The "Screenshots" section.
pub(super) unsafe fn shot_rows() -> Vec<Row> {
    let c = shot::cfg();
    let on = |o: Opt| crate::opt(o) == 0;
    let mut v = vec![
        head(t!("Горячая клавиша", "Hotkey", ar: "مفتاح الاختصار", ja: "ホットキー", pt: "Atalho", zh: "快捷键", es: "Atajo", tw: "快速鍵", uk: "Гаряча клавіша", fr: "Raccourci", de: "Tastenkürzel", tr: "Kısayol")),
        toggle(snip_toggle_label(i18n::shortcuts::get(i18n::shortcuts::Action::BarSnip), i18n::shortcuts::get(i18n::shortcuts::Action::BarScreenshot)), on(Opt::NoSnip), || flip(Opt::NoSnip)),
        Row::new(t!("Ctrl для разметки", "Release to capture. Hold Ctrl to annotate.", zh: "松开鼠标自动完成复制和保存。按住 Ctrl 松开可先标注。"), Kind::Note, |_| {}),
        key_row(0), key_row(1), key_row(2), key_row(3), key_row(4),
        toggle(t!("PrtSc и при запущенном Проводнике", "PrtSc under Explorer too", ar: "PrtSc مع Explorer أيضًا", ja: "エクスプローラー起動中も PrtSc", pt: "PrtSc também com o Explorer", zh: "资源管理器运行时也接管 PrtSc", es: "PrtSc también con el Explorador activo", tw: "檔案總管執行時也接管 PrtSc", uk: "PrtSc і коли запущено Провідник", fr: "Impr. écran aussi avec l’Explorateur", de: "Druck-Taste auch unter dem Explorer", tr: "PrtSc Gezgin altında da"), !on(Opt::ShotAlways), || flip(Opt::ShotAlways)),
        toggle(t!("Клавиша снимка выбирает область", "The key captures a region", ar: "المفتاح يلتقط منطقة", ja: "PrtSc で範囲を切り取る", pt: "PrtSc captura uma região", zh: "PrtSc 截取所选区域", es: "ImprPant captura una región", de: "PrtSc erfasst einen Bereich", fr: "PrtSc capture une zone", tr: "PrtSc bir bölgeyi yakalar", tw: "按 PrtSc 擷取選取區域", ko: "PrtSc 키로 선택 영역 캡처", uk: "Клавіша знімка вибирає область"), crate::prtsc_region(), || crate::set_opt(Opt::PrtScRegion, if crate::prtsc_region() { 2 } else { 1 })).hint(t!("Кнопка острова тоже", "Island button too", ar: "زر الجزيرة أيضًا", ja: "アイランドのボタンも", pt: "Botão da ilha também", zh: "岛按钮也适用", es: "También el botón de la isla", de: "Auch die Insel-Schaltfläche", fr: "Aussi le bouton de l’île", tr: "Ada düğmesi de", tw: "島嶼按鈕也適用", ko: "아일랜드 버튼도", uk: "Кнопка острова також")),
        toggle(t!("Клавиша снимка открывает «Ножницы» Windows", "The key opens Windows' Snipping Tool", ar: "المفتاح يفتح أداة القصاصة في Windows", ja: "PrtSc で Windows の Snipping Tool を開く", pt: "PrtSc abre a Ferramenta de Captura do Windows", zh: "PrtSc 打开 Windows 截图工具", es: "ImprPant abre Recortes de Windows", de: "PrtSc öffnet das Snipping Tool von Windows", fr: "PrtSc ouvre l’Outil Capture d’écran de Windows", tr: "PrtSc, Windows Ekran Alıntısı Aracı’nı açar", tw: "按 PrtSc 開啟 Windows 剪取工具", ko: "PrtSc 키로 Windows 캡처 도구 열기", uk: "Клавіша знімка відкриває «Ножиці» Windows"), !on(Opt::PrtScWindows), || flip(Opt::PrtScWindows)).hint(t!("Кнопка острова тоже", "Island button too", ar: "زر الجزيرة أيضًا", ja: "アイランドのボタンも", pt: "Botão da ilha também", zh: "岛按钮也适用", es: "También el botón de la isla", de: "Auch die Insel-Schaltfläche", fr: "Aussi le bouton de l’île", tr: "Ada düğmesi de", tw: "島嶼按鈕也適用", ko: "아일랜드 버튼도", uk: "Кнопка острова також")),
        head(t!("Куда сохранять", "Where it goes", ar: "إلى أين يذهب", ja: "保存先", pt: "Destino", zh: "保存位置", es: "Dónde se guarda", tw: "儲存位置", uk: "Куди зберігати", fr: "Destination", de: "Ziel", tr: "Nereye")),
        toggle(t!("В буфер обмена", "To the clipboard", ar: "إلى الحافظة", ja: "クリップボードへ", pt: "Para a área de transferência", zh: "复制到剪贴板", es: "Al portapapeles", tw: "複製到剪貼簿", uk: "До буфера обміну", fr: "Dans le presse-papiers", de: "In die Zwischenablage", tr: "Panoya"), on(Opt::ShotNoClip), || {
            flip(Opt::ShotNoClip);
            if crate::opt(Opt::ShotNoClip) != 0 {
                crate::set_opt(Opt::ShotNoFile, 0); // a screenshot has to go somewhere
            }
        }),
        toggle(t!("В файл", "To a file", ar: "إلى ملف", ja: "ファイルへ", pt: "Para um arquivo", zh: "保存为文件", es: "A un archivo", tw: "儲存為檔案", uk: "У файл", fr: "Dans un fichier", de: "In eine Datei", tr: "Dosyaya"), on(Opt::ShotNoFile), || {
            flip(Opt::ShotNoFile);
            if crate::opt(Opt::ShotNoFile) != 0 {
                crate::set_opt(Opt::ShotNoClip, 0);
            }
        }),
        Row::new(t!("Папка", "Folder", ar: "المجلد", ja: "フォルダー", pt: "Pasta", zh: "文件夹", es: "Carpeta", tw: "資料夾", uk: "Тека", fr: "Dossier", de: "Ordner", tr: "Klasör"), Kind::Action, |_| {
            if let Some(path) = pick_folder(WIN.get()) {
                if let Some(text) = shot_text() { let _ = std::fs::write(shot::cfg_file(), shotcfg::with_line(&text, "folder", &path)); }
            }
        }).hint(shot::folder(&c).to_string_lossy()),
    ];
    v.extend([
        head(t!("Формат", "Format", ar: "التنسيق", ja: "形式", pt: "Formato", zh: "格式", es: "Formato", tw: "格式", uk: "Формат", fr: "Format", de: "Format", tr: "Biçim")),
        choice(t!("Формат файла", "File format", ar: "تنسيق الملف", ja: "ファイル形式", pt: "Formato do arquivo", zh: "文件格式", es: "Formato de archivo", tw: "檔案格式", uk: "Формат файлу", fr: "Format du fichier", de: "Dateiformat", tr: "Dosya biçimi"), &[(0, "PNG".to_string()), (1, "JPG".to_string()), (2, "WEBP".to_string())], crate::opt(Opt::ShotFormat), |f| crate::set_opt(Opt::ShotFormat, f)),
    ]);
    if crate::opt(Opt::ShotFormat) == 1 {
        let q: Vec<_> = [60u32, 75, 85, 90, 95, 100].into_iter().map(|q| (q, q.to_string())).collect();
        v.push(choice(t!("Качество JPG", "JPG quality", ar: "جودة JPG", ja: "JPG の品質", pt: "Qualidade do JPG", zh: "JPG 质量", es: "Calidad JPG", tw: "JPG 品質", uk: "Якість JPG", fr: "Qualité JPG", de: "JPG-Qualität", tr: "JPG kalitesi"), &q, match crate::opt(Opt::ShotQuality) { 0 => 90, q => q }, |q| crate::set_opt(Opt::ShotQuality, q)));
    }
    v.push(head(t!("Запись экрана", "Screen recording", ar: "تسجيل الشاشة", ja: "画面録画", pt: "Gravação de tela", zh: "屏幕录制", cs: "Nahrávání obrazovky", es: "Grabación de pantalla", de: "Bildschirmaufnahme", fr: "Enregistrement d’écran", tr: "Ekran kaydı", tw: "螢幕錄影", ko: "화면 녹화", uk: "Запис екрана")));
    v.push(toggle(t!("Записывать звук компьютера", "Record the computer's sound", ar: "تسجيل صوت الكمبيوتر", ja: "PC の音声も録音", pt: "Gravar o som do computador", zh: "录制电脑声音", cs: "Nahrávat zvuk počítače", es: "Grabar el sonido del equipo", de: "Ton des Computers aufnehmen", fr: "Enregistrer le son de l’ordinateur", tr: "Bilgisayarın sesini kaydet", tw: "錄製電腦聲音", ko: "컴퓨터 소리 녹음", uk: "Записувати звук комп'ютера"), on(Opt::RecNoSound), || flip(Opt::RecNoSound)).hint(i18n::shortcuts::get(i18n::shortcuts::Action::BarRecord).display()));
    v.push(toggle(t!("Записывать микрофон", "Record the microphone", ar: "تسجيل الميكروفون", ja: "マイクも録音", pt: "Gravar o microfone", zh: "录制麦克风", cs: "Nahrávat mikrofon", es: "Grabar el micrófono", de: "Mikrofon aufnehmen", fr: "Enregistrer le micro", tr: "Mikrofonu kaydet", tw: "錄製麥克風", ko: "마이크 녹음", uk: "Записувати мікрофон"), !on(Opt::RecMic), || flip(Opt::RecMic)));
    v
}
