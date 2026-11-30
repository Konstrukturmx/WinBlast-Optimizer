//! Keyed 8-language strings (v1.7.2+): core parking hints, thermal & fan modes, impact dots.
//!
//! Unlike the positional catalogs, every entry carries all 8 translations side by side, so a new
//! string can never shift other keys. Order: EN, TR, DE, FR, ES, RU, ZH, JA (`Language` repr).
//! `{0}`, `{1}` … are positional placeholders filled by [`fill`].

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::core::i18n::Language;

/// One keyed string in all 8 languages.
pub type Entry = (&'static str, [&'static str; 8]);

/// All keyed strings. Tests enforce: unique keys, no empty text, identical placeholders per entry.
pub static EXTRA: &[Entry] = &[
    // ── Core parking ──────────────────────────────────────────────────────
    ("ParkingHintAllAwake", [
        "Every core is kept awake by the power plan \"{0}\". Cores never rest, even when the PC is idle, which means more heat and fan noise. Press \"Restore Stock Parking\" to let Windows rest idle cores again.",
        "Güç planı \"{0}\" tüm çekirdekleri uyanık tutuyor. Bilgisayar boştayken bile çekirdekler dinlenmez; bu daha fazla ısı ve fan sesi demektir. Windows'un boştaki çekirdekleri yeniden dinlendirmesi için \"Varsayılan Park Ayarını Geri Yükle\"ye basın.",
        "Der Energiesparplan \"{0}\" hält alle Kerne wach. Die Kerne ruhen nie, auch nicht im Leerlauf – das bedeutet mehr Wärme und Lüftergeräusch. Mit \"Standard-Parking wiederherstellen\" darf Windows ungenutzte Kerne wieder schlafen legen.",
        "Le mode d'alimentation \"{0}\" garde tous les cœurs éveillés. Ils ne se reposent jamais, même au repos du PC, ce qui produit plus de chaleur et de bruit de ventilateur. Cliquez sur \"Restaurer le parking par défaut\" pour que Windows remette en veille les cœurs inactifs.",
        "El plan de energía \"{0}\" mantiene todos los núcleos despiertos. Nunca descansan, ni siquiera con el PC inactivo, lo que significa más calor y ruido del ventilador. Pulse \"Restaurar aparcamiento por defecto\" para que Windows vuelva a dormir los núcleos inactivos.",
        "План электропитания \"{0}\" держит все ядра активными. Ядра не отдыхают даже в простое — это больше тепла и шума вентиляторов. Нажмите \"Восстановить стандартную парковку\", чтобы Windows снова усыпляла простаивающие ядра.",
        "电源计划“{0}”让所有核心始终保持唤醒。即使电脑空闲，核心也不会休息，这会带来更多热量和风扇噪音。点击“恢复默认核心停放”可让 Windows 重新让空闲核心休息。",
        "電源プラン「{0}」がすべてのコアを常に起動させています。PC がアイドルでもコアは休まないため、発熱とファン音が増えます。「既定のパーキングに戻す」を押すと、Windows が再びアイドルのコアを休ませます。",
    ]),
    ("ParkingHintAllowed", [
        "Parking is allowed (minimum {0}% of cores awake). Windows rests cores only when the PC is idle, so while you use it every core can still show as awake. That is normal.",
        "Park etme açık (çekirdeklerin en az %{0} kadarı uyanık). Windows çekirdekleri yalnızca bilgisayar boştayken dinlendirir; bu yüzden kullanırken tüm çekirdekler uyanık görünebilir. Bu normaldir.",
        "Parking ist erlaubt (mindestens {0} % der Kerne wach). Windows legt Kerne nur im Leerlauf schlafen – während Sie arbeiten, können daher alle Kerne wach erscheinen. Das ist normal.",
        "Le parking est autorisé (au moins {0} % des cœurs éveillés). Windows ne met les cœurs en veille que lorsque le PC est inactif : pendant l'utilisation, tous peuvent apparaître éveillés. C'est normal.",
        "El aparcamiento está permitido (mínimo {0} % de núcleos despiertos). Windows solo duerme núcleos cuando el PC está inactivo, así que mientras lo usa todos pueden aparecer despiertos. Es normal.",
        "Парковка разрешена (минимум {0}% ядер активны). Windows усыпляет ядра только в простое, поэтому во время работы все ядра могут выглядеть активными. Это нормально.",
        "已允许核心停放（至少 {0}% 的核心保持唤醒）。Windows 只在电脑空闲时让核心休息，因此使用电脑时所有核心都可能显示为唤醒。这是正常的。",
        "パーキングは有効です（最低 {0}% のコアが起動）。Windows は PC がアイドルのときだけコアを休ませるため、使用中はすべてのコアが起動中と表示されることがあります。これは正常です。",
    ]),
    ("ParkingPlanLabel", [
        "Power plan", "Güç planı", "Energiesparplan", "Mode d'alimentation", "Plan de energía", "План электропитания", "电源计划", "電源プラン",
    ]),
];

fn index() -> &'static HashMap<&'static str, &'static [&'static str; 8]> {
    static IDX: OnceLock<HashMap<&'static str, &'static [&'static str; 8]>> = OnceLock::new();
    IDX.get_or_init(|| EXTRA.iter().map(|(k, v)| (*k, v)).collect())
}

/// Look up a keyed string; `None` if the key is unknown.
pub fn tr_extra(lang: Language, key: &str) -> Option<&'static str> {
    index().get(key).map(|t| t[(lang as usize).min(7)])
}

/// True if `key` exists in this catalog.
pub fn is_extra_key(key: &str) -> bool {
    index().contains_key(key)
}

/// Replace `{0}`, `{1}` … with `args`.
pub fn fill(template: &str, args: &[&str]) -> String {
    let mut out = template.to_string();
    for (i, a) in args.iter().enumerate() {
        out = out.replace(&format!("{{{i}}}"), a);
    }
    out
}

/// Localized + filled; unknown keys echo the key so a gap is visible.
pub fn trf(lang: Language, key: &str, args: &[&str]) -> String {
    fill(tr_extra(lang, key).unwrap_or(key), args)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placeholders(s: &str) -> Vec<String> {
        let mut v: Vec<String> = (0..10)
            .map(|i| format!("{{{i}}}"))
            .filter(|p| s.contains(p.as_str()))
            .collect();
        v.sort();
        v
    }

    #[test]
    fn keys_unique_texts_nonempty_placeholders_consistent() {
        let mut seen = std::collections::HashSet::new();
        for (key, texts) in EXTRA {
            assert!(seen.insert(*key), "duplicate key {key}");
            let p0 = placeholders(texts[0]);
            for (i, t) in texts.iter().enumerate() {
                assert!(!t.trim().is_empty(), "{key}: empty text for language {i}");
                assert_eq!(placeholders(t), p0, "{key}: placeholder mismatch in language {i}");
            }
        }
    }

    #[test]
    fn lookup_and_fill() {
        assert_eq!(tr_extra(Language::German, "ParkingPlanLabel"), Some("Energiesparplan"));
        assert!(tr_extra(Language::English, "NoSuchKey").is_none());
        assert_eq!(fill("a {0} b {1}", &["x", "y"]), "a x b y");
        assert!(trf(Language::English, "ParkingHintAllowed", &["10"]).contains("10%"));
    }
}
