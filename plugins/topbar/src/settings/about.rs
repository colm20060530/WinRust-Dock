use super::*;

pub(super) const SECTION: usize = 5;

pub(super) fn rows() -> Vec<Row> {
    let project = "https://github.com/colm20060530/WinRust-Dock";
    let version = String::from("1.0.7");
    let copied = t!("Скопировано", "Copied", ar: "نُسخ", ja: "コピーしました", pt: "Copiado", zh: "已复制", es: "Copiado", de: "Kopiert", fr: "Copié", tr: "Kopyalandı", tw: "已複製", ko: "복사됨", uk: "Скопійовано");
    vec![
        head("WinRust"),
        Row::new(t!("Установленная версия", "Installed version", ar: "الإصدار المثبّت", ja: "インストール済みバージョン", pt: "Versão instalada", zh: "已安装版本", es: "Versión instalada", de: "Installierte Version", fr: "Version installée", tr: "Kurulu sürüm", tw: "已安裝版本", ko: "설치된 버전", uk: "Встановлена версія"), Kind::Action, {
            let version = version.clone();
            move |_| if unsafe { super::hist::set_text(WIN.get(), &version) } { COPIED.set(Some(0)) }
        }).hint(if COPIED.get() == Some(0) { copied } else { &version }),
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
    fn the_section_is_the_last_one() {
        assert_eq!(sections().len(), SECTION + 1);
        assert_eq!(rows().iter().filter(|r| r.live()).count(), 3);
    }
}
