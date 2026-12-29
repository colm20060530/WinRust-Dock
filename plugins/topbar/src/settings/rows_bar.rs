use super::*;

pub(super) unsafe fn position_rows() -> Vec<Row> {
    use i18n::style as st;
    let mut app_icons = vec![(0u32, t!("Авто", "Auto", ar: "تلقائي", ja: "自動", pt: "Auto", zh: "自动", es: "Automático", tw: "自動", uk: "Авто", fr: "Auto", de: "Auto", tr: "Otomatik").to_string())];
    app_icons.extend(crate::APP_ICON_SIZES.iter().map(|&v| (v, format!("{v} px"))));
    let texts: Vec<_> = [85u32, 100, 110, 125].into_iter().map(|v| (v, pct(v))).collect();
    let px = crate::options::spacing_air() as u32;
    let spacing = Row::new(t!("Интервал с каждой стороны", "Padding per side", zh: "图标左右留白"), Kind::Choice(vec!["−".into(), format!("{px} px"), "+".into()], Some(1)), move |button| {
        let next = match button { 0 => px.saturating_sub(1), 2 => (px + 1).min(30), _ => return };
        crate::set_opt(Opt::Spacing, 100 + next);
        second::invalidate();
        relook(true);
    });
    vec![
        choice(t!("Прятать панель, пока она не нужна", "Hide the bar until needed", ar: "إخفاء الشريط حتى الحاجة إليه", ja: "必要なときだけバーを表示", pt: "Esconder a barra até ser necessária", zh: "不用时隐藏任务栏", es: "Ocultar la barra hasta que haga falta", de: "Leiste ausblenden, bis sie gebraucht wird", fr: "Masquer la barre jusqu’à ce qu’elle soit nécessaire", tr: "Gerekene kadar çubuğu gizle", tw: "不使用時自動隱藏工作列", ko: "필요할 때까지 작업 표시줄 숨기기", uk: "Ховати панель, доки вона не потрібна"), &[
            (st::AutoHide::Off, t!("Нет", "Off", ar: "إيقاف", ja: "オフ", pt: "Não", zh: "关闭", es: "No", de: "Aus", fr: "Non", tr: "Kapalı", tw: "關閉", ko: "끔", uk: "Вимк.").to_string()),
            (st::AutoHide::Smart, t!("Под окном", "Under windows", ar: "أسفل النوافذ", ja: "重なる時", pt: "Sob janelas", zh: "被遮挡时", es: "Bajo ventanas", de: "Bei Fenstern", fr: "Sous fenêtre", tr: "Pencerede", tw: "被遮擋時", ko: "창에 가릴 때", uk: "Під вікном").to_string()),
            (st::AutoHide::Always, t!("Всегда", "Always", ar: "دائمًا", ja: "常に", pt: "Sempre", zh: "始终", es: "Siempre", de: "Immer", fr: "Toujours", tr: "Her zaman", tw: "一律", ko: "항상", uk: "Завжди").to_string()),
        ], st::autohide_mode(), |m| {
            st::set_autohide_mode(m); // the reserved strip comes or goes with it
            relook(true);
        }),
        choice(t!("Значки программ", "App icons", ar: "أيقونات التطبيقات", ja: "アプリのアイコン", pt: "Ícones dos aplicativos", zh: "应用图标", es: "Iconos de las apps", tw: "應用程式圖示", uk: "Значки програм", fr: "Icônes des applications", de: "App-Symbole", tr: "Uygulama simgeleri"), &app_icons, crate::opt(Opt::AppIconPx), |v| {
            crate::set_opt(Opt::AppIconPx, v);
            reload_icons();
            refresh_buttons();
            second::invalidate();
            relook(true);
        }),
        spacing,
        choice(t!("Размер текста панели", "Bar text size", ar: "حجم نص الشريط", ja: "バーの文字サイズ", pt: "Tamanho do texto da barra", zh: "任务栏文字大小", es: "Tamaño del texto de la barra", tw: "工作列文字大小", uk: "Розмір тексту панелі", fr: "Taille du texte de la barre", de: "Textgröße der Leiste", tr: "Çubuk metin boyutu"), &texts, match crate::opt(Opt::FontPct) { 0 => 100, p => p }, |v| { crate::set_opt(Opt::FontPct, if v == 100 { 0 } else { v }); relook(false); }),
    ]
}

pub(super) unsafe fn buttons_rows() -> Vec<Row> {
    use i18n::style as st;
    let tb = |f: fn()| move || {
        f();
        relook(true);
    };
    vec![
        choice(t!("Значки трея", "Tray icons", ar: "أيقونات منطقة الإعلام", ja: "トレイ アイコン", pt: "Ícones da bandeja", zh: "托盘图标", es: "Iconos de la bandeja", de: "Infobereichsymbole", fr: "Icônes de notification", tr: "Sistem tepsisi simgeleri", tw: "系統匣圖示", ko: "트레이 아이콘", uk: "Значки трея"), &[(0u32, "16 px".to_string()), (18, "18 px".to_string()), (20, "20 px".to_string()), (22, "22 px".to_string())], crate::opt(Opt::TrayIconPx), |v| {
            crate::set_opt(Opt::TrayIconPx, v);
            second::invalidate();
            let popup = TRAYFLY.get();
            if !popup.is_null() { InvalidateRect(popup, null(), 0); }
            relook(false);
        }),
        toggle(t!("Раскладка клавиатуры (РУС, ENG…)", "Keyboard layout label (ENG, DEU…)", ar: "تسمية تخطيط لوحة المفاتيح (ENG، DEU…)", ja: "キーボード レイアウトの表示 (ENG、DEU…)", pt: "Indicador do layout do teclado (POR, ENG…)", zh: "键盘布局标识（中、ENG…）", es: "Indicador de distribución del teclado (ESP, ENG…)", de: "Tastaturlayout-Anzeige (DEU, ENG…)", fr: "Indicateur de disposition du clavier (FRA, ENG…)", tr: "Klavye düzeni göstergesi (TUR, ENG…)", tw: "鍵盤配置標示 (中、ENG…)", ko: "키보드 레이아웃 표시 (한, ENG…)", uk: "Розкладка клавіатури (УКР, ENG…)"), crate::opt(Opt::NoLang) == 0, tb(|| flip(Opt::NoLang))),
        toggle(t!("Значок сети", "Network icon", ar: "أيقونة الشبكة", ja: "ネットワーク アイコン", pt: "Ícone de rede", zh: "网络图标", es: "Icono de red", de: "Netzwerksymbol", fr: "Icône réseau", tr: "Ağ simgesi", tw: "網路圖示", ko: "네트워크 아이콘", uk: "Значок мережі"), crate::opt(Opt::NoNet) == 0, tb(|| flip(Opt::NoNet))),
        toggle(t!("Значок звука", "Sound icon", ar: "أيقونة الصوت", ja: "音量アイコン", pt: "Ícone de som", zh: "声音图标", es: "Icono de sonido", tw: "音效圖示", uk: "Значок звуку", fr: "Icône du son", de: "Lautsprechersymbol", tr: "Ses simgesi"), crate::opt(Opt::NoSound) == 0, tb(|| flip(Opt::NoSound))),
        toggle(t!("Все значки трея на панели", "Every tray icon on the bar", ar: "كل أيقونات منطقة الإعلام على الشريط", ja: "すべてのトレイ アイコンをバーに表示", pt: "Todos os ícones da bandeja na barra", zh: "所有托盘图标都显示在任务栏上", es: "Todos los iconos de la bandeja en la barra", tw: "在工作列上顯示所有系統匣圖示", uk: "Усі значки трею на панелі", fr: "Toutes les icônes de notification sur la barre", de: "Alle Infobereichsymbole in der Leiste", tr: "Tüm sistem tepsisi simgeleri çubukta"), st::tray_all(), tb(|| st::set_tray_all(!st::tray_all()))),
    ]
}

pub(super) fn hide_slide_row() -> Row {
    use crate::anim::SlideSpeed;
    choice(t!("Анимация выдвижения", "Slide animation", ja: "スライドアニメーション", pt: "Animação de deslize", zh: "滑动动画", cs: "Animace vysunutí", es: "Animación de deslizamiento", de: "Gleit-Animation", fr: "Animation de glissement", tr: "Kayma animasyonu", tw: "滑動動畫", ko: "슬라이드 애니메이션", uk: "Анімація висунення"), &[
        (SlideSpeed::Normal, t!("Обычная", "Normal", ja: "標準", pt: "Normal", zh: "正常", cs: "Normální", es: "Normal", de: "Normal", fr: "Normale", tr: "Normal", tw: "正常", ko: "보통", uk: "Звичайна").to_string()),
        (SlideSpeed::Fast, t!("Быстрая", "Fast", ja: "速い", pt: "Rápida", zh: "快", cs: "Rychlá", es: "Rápida", de: "Schnell", fr: "Rapide", tr: "Hızlı", tw: "快", ko: "빠르게", uk: "Швидка").to_string()),
        (SlideSpeed::Off, t!("Выкл.", "Off", ja: "オフ", pt: "Desativada", zh: "关闭", cs: "Vypnuto", es: "Desactivada", de: "Aus", fr: "Désactivée", tr: "Kapalı", tw: "關閉", ko: "끔", uk: "Вимк.").to_string()),
    ], crate::anim::slide_speed(), |v| crate::set_opt(Opt::HideSlide, v as u32))
}

