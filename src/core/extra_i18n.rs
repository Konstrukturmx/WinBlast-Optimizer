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
        "Every core is kept awake by the power plan \"{0}\". Cores never rest, even when the PC is idle, which means more heat and fan noise. \"Restore Stock Parking\" goes back to Windows' default (on many PCs that also keeps cores awake while plugged in); the Cool and Silent modes on the Temperatures page let idle cores rest.",
        "Güç planı \"{0}\" tüm çekirdekleri uyanık tutuyor. Bilgisayar boştayken bile çekirdekler dinlenmez; bu daha fazla ısı ve fan sesi demektir. \"Varsayılan Park Ayarını Geri Yükle\" Windows varsayılanına döner (birçok bilgisayarda bu da prizdeyken çekirdekleri uyanık tutar); Sıcaklıklar sayfasındaki Serin ve Sessiz modları boştaki çekirdekleri dinlendirir.",
        "Der Energiesparplan \"{0}\" hält alle Kerne wach. Die Kerne ruhen nie, auch nicht im Leerlauf – das bedeutet mehr Wärme und Lüftergeräusch. „Standard-Parking wiederherstellen“ kehrt zum Windows-Standard zurück (der auf vielen PCs am Netzteil ebenfalls alle Kerne wach hält); die Modi Kühl und Leise auf der Temperaturseite lassen ungenutzte Kerne ruhen.",
        "Le mode d'alimentation \"{0}\" garde tous les cœurs éveillés. Ils ne se reposent jamais, même au repos du PC, ce qui produit plus de chaleur et de bruit. « Restaurer le parking par défaut » revient au réglage de Windows (qui, sur beaucoup de PC, garde aussi les cœurs éveillés sur secteur) ; les modes Frais et Silencieux de la page Températures laissent les cœurs inactifs se reposer.",
        "El plan de energía \"{0}\" mantiene todos los núcleos despiertos. Nunca descansan, ni con el PC inactivo, lo que significa más calor y ruido. «Restaurar aparcamiento por defecto» vuelve al valor de Windows (que en muchos PC también mantiene los núcleos despiertos enchufado); los modos Fresco y Silencioso de la página Temperaturas dejan descansar los núcleos inactivos.",
        "План электропитания \"{0}\" держит все ядра активными. Ядра не отдыхают даже в простое — это больше тепла и шума. «Восстановить стандартную парковку» возвращает настройку Windows по умолчанию (на многих ПК она тоже держит ядра активными при питании от сети); режимы «Прохладный» и «Тихий» на странице температур позволяют простаивающим ядрам отдыхать.",
        "电源计划“{0}”让所有核心始终保持唤醒。即使电脑空闲，核心也不会休息，这会带来更多热量和风扇噪音。“恢复默认核心停放”会回到 Windows 默认值（很多电脑在插电时也会让核心保持唤醒）；温度页面上的“凉爽”和“静音”模式可让空闲核心休息。",
        "電源プラン「{0}」がすべてのコアを常に起動させています。PC がアイドルでもコアは休まないため、発熱とファン音が増えます。「既定のパーキングに戻す」は Windows の既定値に戻します（多くの PC では電源接続中もコアを起動したままにします）。温度ページの「低温」と「静音」モードならアイドルのコアを休ませます。",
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
    // ── Impact dots ───────────────────────────────────────────────────────
    ("ImpactHeat", ["Heat", "Isı", "Wärme", "Chaleur", "Calor", "Нагрев", "发热", "発熱"]),
    ("ImpactFan", ["Fan", "Fan", "Lüfter", "Ventil.", "Ventil.", "Вентилятор", "风扇", "ファン"]),
    ("ImpactSpeed", ["Speed", "Hız", "Tempo", "Vitesse", "Velocidad", "Скорость", "速度", "速度"]),
    ("ImpactLegend", [
        "Estimated effect after turning this on. Red dots: warmer, louder or slower. Green dots: cooler, quieter or faster. More dots mean a bigger effect.",
        "Bunu açtıktan sonraki tahmini etki. Kırmızı noktalar: daha sıcak, daha gürültülü veya daha yavaş. Yeşil noktalar: daha serin, daha sessiz veya daha hızlı. Daha çok nokta daha büyük etki demektir.",
        "Geschätzte Wirkung nach dem Einschalten. Rote Punkte: wärmer, lauter oder langsamer. Grüne Punkte: kühler, leiser oder schneller. Mehr Punkte bedeuten eine größere Wirkung.",
        "Effet estimé après activation. Points rouges : plus chaud, plus bruyant ou plus lent. Points verts : plus frais, plus silencieux ou plus rapide. Plus de points = effet plus fort.",
        "Efecto estimado al activarlo. Puntos rojos: más calor, más ruido o más lento. Puntos verdes: más fresco, más silencioso o más rápido. Más puntos significan un efecto mayor.",
        "Примерный эффект после включения. Красные точки: теплее, громче или медленнее. Зелёные точки: прохладнее, тише или быстрее. Чем больше точек, тем сильнее эффект.",
        "开启后的估计效果。红点：更热、更吵或更慢。绿点：更凉、更安静或更快。点越多，影响越大。",
        "オンにした後の推定効果。赤い点：熱く、うるさく、または遅くなる。緑の点：涼しく、静かに、または速くなる。点が多いほど効果が大きくなります。",
    ]),
    ("ThermalModesTitle", [
        "Cooling & fan modes",
        "Soğutma ve fan modları",
        "Kühl- und Lüftermodi",
        "Modes de refroidissement et ventilateurs",
        "Modos de refrigeración y ventiladores",
        "Режимы охлаждения и вентиляторов",
        "散热与风扇模式",
        "冷却とファンのモード",
    ]),
    ("ThermalModesSub", [
        "Without a special driver no program can spin your fans by hand. These modes change how much heat your processor and graphics card make, so the fans spin slower on their own. Every change can be undone.",
        "Özel bir sürücü olmadan hiçbir program fanları elle döndüremez. Bu modlar işlemcinin ve ekran kartının ne kadar ısı ürettiğini değiştirir; böylece fanlar kendiliğinden daha yavaş döner. Her değişiklik geri alınabilir.",
        "Ohne speziellen Treiber kann kein Programm die Lüfter direkt steuern. Diese Modi ändern, wie viel Wärme Prozessor und Grafikkarte erzeugen – so drehen die Lüfter von selbst langsamer. Jede Änderung lässt sich rückgängig machen.",
        "Sans pilote spécial, aucun programme ne peut piloter directement les ventilateurs. Ces modes changent la chaleur produite par le processeur et la carte graphique, donc les ventilateurs tournent moins vite d'eux-mêmes. Chaque changement peut être annulé.",
        "Sin un controlador especial ningún programa puede mover los ventiladores a mano. Estos modos cambian cuánto calor generan el procesador y la tarjeta gráfica, así que los ventiladores giran más despacio por sí solos. Cada cambio se puede deshacer.",
        "Без специального драйвера ни одна программа не может напрямую управлять вентиляторами. Эти режимы меняют, сколько тепла выделяют процессор и видеокарта, поэтому вентиляторы сами крутятся медленнее. Любое изменение можно отменить.",
        "没有专用驱动，任何程序都无法直接控制风扇。这些模式会改变处理器和显卡产生的热量，风扇就会自己转得更慢。每项更改都可以撤销。",
        "専用ドライバーがなければ、どのプログラムもファンを直接回すことはできません。これらのモードは CPU とグラフィックカードの発熱量を変えるので、ファンは自然とゆっくり回ります。すべての変更は元に戻せます。",
    ]),
    ("ThermalModeSilent", [
        "Silent",
        "Sessiz",
        "Leise",
        "Silencieux",
        "Silencioso",
        "Тихий",
        "静音",
        "静音",
    ]),
    ("ThermalModeCool", [
        "Cool",
        "Serin",
        "Kühl",
        "Frais",
        "Fresco",
        "Прохладный",
        "凉爽",
        "低温",
    ]),
    ("ThermalModeBalanced", [
        "Balanced (your settings)",
        "Dengeli (sizin ayarlarınız)",
        "Ausgewogen (Ihre Einstellungen)",
        "Équilibré (vos réglages)",
        "Equilibrado (su configuración)",
        "Сбалансированный (ваши настройки)",
        "平衡（您的设置）",
        "バランス（あなたの設定）",
    ]),
    ("ThermalModePerformance", [
        "Performance",
        "Performans",
        "Leistung",
        "Performance",
        "Rendimiento",
        "Производительность",
        "性能",
        "パフォーマンス",
    ]),
    ("ThermalModeMax", [
        "Maximum",
        "Maksimum",
        "Maximum",
        "Maximum",
        "Máximo",
        "Максимум",
        "极致",
        "最大",
    ]),
    ("ThermalModeSilentTip", [
        "Quietest. Turbo boost off, CPU capped at 70%, slow-down before fans, graphics card at 70% power, and tweaks that add heat switched off. Games and big jobs will be slower.",
        "En sessiz. Turbo kapalı, işlemci %70 ile sınırlı, fanlardan önce yavaşlama, ekran kartı %70 güçte ve ısı ekleyen ayarlar kapalı. Oyunlar ve büyük işler daha yavaş olur.",
        "Am leisesten. Turbo aus, CPU auf 70 % begrenzt, erst bremsen statt Lüfter hochdrehen, Grafikkarte mit 70 % Leistung, wärmende Tweaks aus. Spiele und große Aufgaben werden langsamer.",
        "Le plus silencieux. Turbo coupé, processeur limité à 70 %, ralentir avant d'accélérer les ventilateurs, carte graphique à 70 % de puissance, réglages qui chauffent désactivés. Jeux et gros travaux seront plus lents.",
        "El más silencioso. Turbo apagado, procesador limitado al 70 %, frenar antes de subir los ventiladores, tarjeta gráfica al 70 % y ajustes que calientan desactivados. Juegos y tareas grandes irán más lentos.",
        "Самый тихий. Турбо выключено, процессор ограничен 70%, сначала замедление, а не вентиляторы, видеокарта на 70% мощности, «горячие» твики отключены. Игры и тяжёлые задачи будут медленнее.",
        "最安静。关闭睿频，处理器限制为 70%，先降速再加速风扇，显卡 70% 功率，并关闭会增加发热的调整。游戏和大型任务会变慢。",
        "最も静か。ターボ オフ、CPU を 70% に制限、ファンより先に速度を下げ、グラフィックカードは 70% の電力、発熱を増やす調整はオフ。ゲームや重い作業は遅くなります。",
    ]),
    ("ThermalModeCoolTip", [
        "Cooler and quieter with little speed loss. Efficient turbo, CPU capped at 85%, graphics card at 85% power, and the hottest tweaks switched off.",
        "Az hız kaybıyla daha serin ve sessiz. Verimli turbo, işlemci %85 ile sınırlı, ekran kartı %85 güçte ve en çok ısıtan ayarlar kapalı.",
        "Kühler und leiser bei wenig Tempoverlust. Sparsamer Turbo, CPU auf 85 % begrenzt, Grafikkarte mit 85 % Leistung, die heißesten Tweaks aus.",
        "Plus frais et plus silencieux avec peu de perte de vitesse. Turbo économe, processeur limité à 85 %, carte graphique à 85 %, réglages les plus chauds désactivés.",
        "Más fresco y silencioso con poca pérdida de velocidad. Turbo eficiente, procesador al 85 %, tarjeta gráfica al 85 % y los ajustes que más calientan desactivados.",
        "Прохладнее и тише при небольшой потере скорости. Экономное турбо, процессор до 85%, видеокарта на 85% мощности, самые «горячие» твики отключены.",
        "更凉更安静，速度损失很小。高效睿频，处理器限制为 85%，显卡 85% 功率，并关闭发热最多的调整。",
        "速度をあまり落とさずに涼しく静かに。効率的なターボ、CPU を 85% に制限、グラフィックカードは 85% の電力、最も発熱する調整はオフ。",
    ]),
    ("ThermalModeBalancedTip", [
        "Puts back every setting exactly as it was before you used these modes, and switches the tweaks a cooling mode turned off back on.",
        "Bu modları kullanmadan önceki tüm ayarları aynen geri getirir ve soğutma modunun kapattığı ayarları yeniden açar.",
        "Stellt jede Einstellung genau so wieder her, wie sie vor diesen Modi war, und schaltet die von einem Kühlmodus abgeschalteten Tweaks wieder ein.",
        "Remet chaque réglage exactement comme avant l'utilisation de ces modes et réactive les réglages qu'un mode de refroidissement avait désactivés.",
        "Devuelve cada ajuste exactamente como estaba antes de usar estos modos y vuelve a activar los ajustes que un modo de refrigeración desactivó.",
        "Возвращает все настройки точно такими, какими они были до этих режимов, и снова включает твики, отключённые режимом охлаждения.",
        "把每项设置恢复到使用这些模式之前的样子，并重新开启散热模式关闭的调整。",
        "これらのモードを使う前の設定をそのまま元に戻し、冷却モードがオフにした調整を再びオンにします。",
    ]),
    ("ThermalModePerformanceTip", [
        "Faster for games and heavy work. Strong turbo, full CPU speed, half the cores always awake, fans spin up before the CPU slows down. Warmer and louder.",
        "Oyunlar ve ağır işler için daha hızlı. Güçlü turbo, tam işlemci hızı, çekirdeklerin yarısı hep uyanık, işlemci yavaşlamadan önce fanlar hızlanır. Daha sıcak ve gürültülü.",
        "Schneller für Spiele und schwere Arbeit. Starker Turbo, volle CPU-Leistung, die Hälfte der Kerne immer wach, Lüfter drehen hoch, bevor die CPU bremst. Wärmer und lauter.",
        "Plus rapide pour les jeux et les gros travaux. Turbo fort, pleine vitesse, la moitié des cœurs toujours éveillés, les ventilateurs accélèrent avant que le processeur ne ralentisse. Plus chaud et plus bruyant.",
        "Más rápido para juegos y trabajo pesado. Turbo fuerte, velocidad completa, la mitad de los núcleos siempre despiertos, los ventiladores suben antes de frenar el procesador. Más calor y ruido.",
        "Быстрее для игр и тяжёлой работы. Сильное турбо, полная скорость, половина ядер всегда активна, вентиляторы раскручиваются раньше замедления процессора. Теплее и громче.",
        "游戏和重负载更快。强睿频、处理器全速、一半核心始终唤醒，处理器降速前先提高风扇转速。更热也更吵。",
        "ゲームや重い作業向けに高速。強いターボ、CPU フル速度、半分のコアは常に起動、CPU が遅くなる前にファンが回ります。熱く、うるさくなります。",
    ]),
    ("ThermalModeMaxTip", [
        "Everything at full power: all cores awake, strongest turbo, graphics card at its highest power limit. Hottest and loudest. Use only while plugged in and when you need every bit of speed.",
        "Her şey tam güçte: tüm çekirdekler uyanık, en güçlü turbo, ekran kartı en yüksek güç sınırında. En sıcak ve en gürültülü. Yalnızca prizdeyken ve gerçekten hız gerektiğinde kullanın.",
        "Alles auf voller Leistung: alle Kerne wach, stärkster Turbo, Grafikkarte am höchsten Leistungslimit. Am heißesten und lautesten. Nur am Netzteil und wenn jede Leistung zählt.",
        "Tout à pleine puissance : tous les cœurs éveillés, turbo maximal, carte graphique à sa limite la plus haute. Le plus chaud et le plus bruyant. À utiliser seulement sur secteur et quand chaque gain compte.",
        "Todo a máxima potencia: todos los núcleos despiertos, el turbo más fuerte y la tarjeta gráfica en su límite más alto. El más caliente y ruidoso. Úselo solo enchufado y cuando necesite toda la velocidad.",
        "Всё на полную мощность: все ядра активны, сильнейшее турбо, видеокарта на максимальном лимите. Самый горячий и шумный. Только от сети и когда нужна вся скорость.",
        "全部满功率：所有核心唤醒、最强睿频、显卡达到最高功率上限。最热也最吵。只在插电并且需要全部性能时使用。",
        "すべてフルパワー：全コア起動、最強ターボ、グラフィックカードは最大電力。最も熱く、うるさいモードです。電源接続中で最大の速度が必要なときだけ使ってください。",
    ]),
    ("ThermalAutoLabel", [
        "Automatic",
        "Otomatik",
        "Automatisch",
        "Automatique",
        "Automático",
        "Автоматически",
        "自动",
        "自動",
    ]),
    ("ThermalAutoTip", [
        "Picks the mode for you every few seconds: quiet when the PC is idle, faster when it is busy, and one step cooler when the processor gets too hot. It never goes above the limit you choose.",
        "Birkaç saniyede bir modu sizin için seçer: bilgisayar boştayken sessiz, meşgulken daha hızlı, işlemci çok ısınınca bir adım daha serin. Seçtiğiniz sınırın üstüne çıkmaz.",
        "Wählt alle paar Sekunden den Modus: leise im Leerlauf, schneller bei Last und eine Stufe kühler, wenn der Prozessor zu heiß wird. Er geht nie über die gewählte Grenze.",
        "Choisit le mode toutes les quelques secondes : silencieux au repos, plus rapide en charge, un cran plus frais si le processeur chauffe trop. Il ne dépasse jamais la limite choisie.",
        "Elige el modo cada pocos segundos: silencioso en reposo, más rápido con carga y un paso más fresco si el procesador se calienta demasiado. Nunca pasa del límite que elija.",
        "Каждые несколько секунд выбирает режим: тихий в простое, быстрее под нагрузкой и на шаг прохладнее, если процессор перегревается. Никогда не превышает выбранный предел.",
        "每隔几秒自动选择模式：空闲时安静，忙碌时更快，处理器过热时降低一级。不会超过您选择的上限。",
        "数秒ごとにモードを自動で選びます：アイドル時は静か、負荷時は高速、CPU が熱くなりすぎたら一段階涼しく。選んだ上限を超えることはありません。",
    ]),
    ("ThermalAutoCeiling", [
        "Hottest mode Automatic may use",
        "Otomatiğin kullanabileceği en sıcak mod",
        "Heißester Modus für Automatisch",
        "Mode le plus chaud autorisé",
        "Modo más caliente permitido",
        "Самый горячий режим для автомата",
        "自动模式可用的最高档",
        "自動で使える最も高いモード",
    ]),
    ("ThermalAutoInputTemp", [
        "Automatic is using the CPU temperature ({0} °C) and CPU load ({1}%).",
        "Otomatik, işlemci sıcaklığını ({0} °C) ve işlemci yükünü (%{1}) kullanıyor.",
        "Automatisch nutzt die CPU-Temperatur ({0} °C) und die CPU-Last ({1} %).",
        "Le mode automatique utilise la température du processeur ({0} °C) et sa charge ({1} %).",
        "El modo automático usa la temperatura del procesador ({0} °C) y su carga ({1} %).",
        "Автомат использует температуру процессора ({0} °C) и его загрузку ({1}%).",
        "自动模式正在使用处理器温度（{0} °C）和处理器负载（{1}%）。",
        "自動モードは CPU 温度（{0} °C）と CPU 負荷（{1}%）を使っています。",
    ]),
    ("ThermalAutoInputLoad", [
        "No trustworthy CPU temperature sensor was found, so Automatic uses CPU load only ({0}%).",
        "Güvenilir bir işlemci sıcaklık sensörü bulunamadı; otomatik yalnızca işlemci yükünü kullanıyor (%{0}).",
        "Kein verlässlicher CPU-Temperatursensor gefunden, daher nutzt Automatisch nur die CPU-Last ({0} %).",
        "Aucun capteur de température fiable trouvé : le mode automatique utilise seulement la charge ({0} %).",
        "No se encontró un sensor de temperatura fiable, así que el modo automático usa solo la carga ({0} %).",
        "Надёжный датчик температуры процессора не найден, поэтому автомат использует только загрузку ({0}%).",
        "未找到可靠的处理器温度传感器，自动模式仅使用处理器负载（{0}%）。",
        "信頼できる CPU 温度センサーが見つからないため、自動モードは CPU 負荷のみを使います（{0}%）。",
    ]),
    ("ThermalAutoWaiting", [
        "Automatic is collecting its first readings…",
        "Otomatik ilk ölçümleri topluyor…",
        "Automatisch sammelt die ersten Messwerte…",
        "Le mode automatique recueille ses premières mesures…",
        "El modo automático está tomando sus primeras lecturas…",
        "Автомат собирает первые показания…",
        "自动模式正在收集首批读数…",
        "自動モードが最初の測定値を集めています…",
    ]),
    ("ThermalRestoreBtn", [
        "Restore my original settings",
        "Orijinal ayarlarımı geri yükle",
        "Meine ursprünglichen Einstellungen wiederherstellen",
        "Restaurer mes réglages d'origine",
        "Restaurar mi configuración original",
        "Вернуть мои исходные настройки",
        "恢复我的原始设置",
        "元の設定に戻す",
    ]),
    ("ThermalRestoreTip", [
        "Turns Automatic off, puts every setting these modes changed back to what it was, and switches the tweaks a cooling mode turned off back on.",
        "Otomatiği kapatır, bu modların değiştirdiği her ayarı eski haline getirir ve soğutma modunun kapattığı ayarları yeniden açar.",
        "Schaltet Automatisch aus, setzt jede von diesen Modi geänderte Einstellung zurück und schaltet abgeschaltete Tweaks wieder ein.",
        "Désactive le mode automatique, remet chaque réglage modifié par ces modes et réactive les réglages désactivés.",
        "Apaga el modo automático, devuelve cada ajuste que cambiaron estos modos y reactiva los ajustes desactivados.",
        "Выключает автомат, возвращает все изменённые этими режимами настройки и снова включает отключённые твики.",
        "关闭自动模式，恢复这些模式改过的所有设置，并重新开启被散热模式关闭的调整。",
        "自動モードをオフにし、これらのモードが変えた設定をすべて元に戻し、冷却モードがオフにした調整を再びオンにします。",
    ]),
    ("ThermalStepsTitle", [
        "What the last mode change did (biggest effect on CPU heat first)",
        "Son mod değişikliğinin yaptıkları (işlemci ısısına en büyük etki önce)",
        "Was der letzte Moduswechsel getan hat (größte Wirkung auf die CPU-Wärme zuerst)",
        "Ce qu'a fait le dernier changement de mode (plus grand effet sur la chaleur d'abord)",
        "Lo que hizo el último cambio de modo (mayor efecto sobre el calor primero)",
        "Что сделала последняя смена режима (сначала самое сильное влияние на нагрев)",
        "上次切换模式做了什么（按对处理器发热的影响从大到小）",
        "前回のモード変更の内容（CPU の発熱への影響が大きい順）",
    ]),
    ("LeverBoost", [
        "Turbo boost",
        "Turbo hızlandırma",
        "Turbo-Boost",
        "Turbo Boost",
        "Turbo",
        "Турбо-ускорение",
        "睿频加速",
        "ターボ ブースト",
    ]),
    ("LeverMaxState", [
        "Maximum CPU speed",
        "Maksimum işlemci hızı",
        "Maximale CPU-Leistung",
        "Vitesse maximale du processeur",
        "Velocidad máxima del procesador",
        "Максимальная скорость процессора",
        "处理器最高速度",
        "CPU の最大速度",
    ]),
    ("LeverPowerMode", [
        "Windows power mode",
        "Windows güç modu",
        "Windows-Energiemodus",
        "Mode d'alimentation Windows",
        "Modo de energía de Windows",
        "Режим питания Windows",
        "Windows 电源模式",
        "Windows の電源モード",
    ]),
    ("LeverEpp", [
        "Energy or speed preference",
        "Enerji veya hız tercihi",
        "Energie- oder Tempovorliebe",
        "Préférence énergie ou vitesse",
        "Preferencia energía o velocidad",
        "Приоритет: энергия или скорость",
        "节能或速度偏好",
        "省エネか速度かの優先",
    ]),
    ("LeverParking", [
        "Core parking",
        "Çekirdek park etme",
        "Kern-Parking",
        "Parking des cœurs",
        "Aparcamiento de núcleos",
        "Парковка ядер",
        "核心停放",
        "コア パーキング",
    ]),
    ("LeverCoolingPolicy", [
        "Cooling policy",
        "Soğutma ilkesi",
        "Kühlrichtlinie",
        "Stratégie de refroidissement",
        "Directiva de refrigeración",
        "Политика охлаждения",
        "散热策略",
        "冷却ポリシー",
    ]),
    ("LeverGpuPower", [
        "Graphics card power limit",
        "Ekran kartı güç sınırı",
        "Leistungslimit der Grafikkarte",
        "Limite de puissance de la carte graphique",
        "Límite de potencia de la tarjeta gráfica",
        "Лимит мощности видеокарты",
        "显卡功率上限",
        "グラフィックカードの電力上限",
    ]),
    ("LeverVendorFan", [
        "Laptop maker fan mode",
        "Üretici fan modu",
        "Lüftermodus des Herstellers",
        "Mode ventilateur du fabricant",
        "Modo de ventilador del fabricante",
        "Режим вентилятора производителя",
        "厂商风扇模式",
        "メーカーのファン モード",
    ]),
    ("LeverAll", [
        "All settings",
        "Tüm ayarlar",
        "Alle Einstellungen",
        "Tous les réglages",
        "Todos los ajustes",
        "Все настройки",
        "全部设置",
        "すべての設定",
    ]),
    ("LeverBoostTip", [
        "Turbo lets the processor run above its normal speed for short bursts. It is the biggest source of heat; turning it down cools the PC the most.",
        "Turbo, işlemcinin kısa süreler normal hızının üstünde çalışmasını sağlar. En büyük ısı kaynağıdır; kısmak bilgisayarı en çok serinletir.",
        "Turbo lässt den Prozessor kurz schneller als normal laufen. Das ist die größte Wärmequelle; ihn zu drosseln kühlt am meisten.",
        "Le turbo fait tourner le processeur plus vite que la normale par moments. C'est la plus grosse source de chaleur ; le réduire refroidit le plus.",
        "El turbo hace que el procesador vaya más rápido de lo normal a ratos. Es la mayor fuente de calor; bajarlo es lo que más enfría.",
        "Турбо позволяет процессору ненадолго работать быстрее обычного. Это главный источник тепла; его ограничение охлаждает сильнее всего.",
        "睿频让处理器短时间超过正常速度运行。它是最大的发热来源，降低它最能给电脑降温。",
        "ターボは CPU を短時間だけ通常より速く動かします。最大の発熱源なので、抑えると最もよく冷えます。",
    ]),
    ("LeverMaxStateTip", [
        "The highest speed the processor may use, in percent. A lower cap means less heat and quieter fans, but slower heavy tasks.",
        "İşlemcinin kullanabileceği en yüksek hız (yüzde). Daha düşük sınır daha az ısı ve daha sessiz fan, ama ağır işlerde daha yavaş demektir.",
        "Die höchste erlaubte Prozessorleistung in Prozent. Ein niedrigeres Limit heißt weniger Wärme und leisere Lüfter, aber langsamere schwere Aufgaben.",
        "La vitesse maximale que le processeur peut utiliser, en pourcentage. Plus bas = moins de chaleur et de bruit, mais tâches lourdes plus lentes.",
        "La velocidad máxima que puede usar el procesador, en porcentaje. Un límite menor da menos calor y ruido, pero tareas pesadas más lentas.",
        "Наибольшая скорость процессора в процентах. Ниже предел — меньше тепла и шума, но тяжёлые задачи медленнее.",
        "处理器可以使用的最高速度（百分比）。上限越低，发热越少、风扇越安静，但重任务会变慢。",
        "CPU が使える最高速度（％）。上限を下げると発熱とファン音が減りますが、重い作業は遅くなります。",
    ]),
    ("LeverPowerModeTip", [
        "The Power mode slider in Windows Settings. Many laptops use it to pick their own fan and heat plan. Works only with the Balanced power plan.",
        "Windows Ayarlar'daki Güç modu kaydırıcısı. Birçok dizüstü bunu kendi fan ve ısı planı için kullanır. Yalnızca Dengeli güç planıyla çalışır.",
        "Der Energiemodus-Regler in den Windows-Einstellungen. Viele Laptops wählen damit ihren eigenen Lüfter- und Wärmeplan. Funktioniert nur mit dem Energiesparplan „Ausbalanciert“.",
        "Le curseur Mode d'alimentation des Paramètres Windows. Beaucoup de portables s'en servent pour leur plan de ventilation. Fonctionne seulement avec le mode Équilibré.",
        "El control Modo de energía de la Configuración de Windows. Muchos portátiles lo usan para su propio plan de ventilación. Solo funciona con el plan Equilibrado.",
        "Ползунок «Режим питания» в параметрах Windows. Многие ноутбуки выбирают по нему свой план охлаждения. Работает только со схемой «Сбалансированная».",
        "Windows 设置中的“电源模式”滑块。很多笔记本用它选择自己的风扇和散热方案。仅在“平衡”电源计划下有效。",
        "Windows 設定の「電源モード」スライダー。多くのノート PC はこれで独自のファンと発熱の設定を選びます。「バランス」電源プランでのみ有効です。",
    ]),
    ("LeverEppTip", [
        "Tells the processor whether to save energy or go fast. Leaning to energy saving keeps it cooler and quieter.",
        "İşlemciye enerji mi tasarruf etsin yoksa hızlı mı çalışsın söyler. Enerji tasarrufuna yakın olmak onu daha serin ve sessiz tutar.",
        "Sagt dem Prozessor, ob er Energie sparen oder schnell sein soll. Richtung Energiesparen bleibt er kühler und leiser.",
        "Indique au processeur s'il doit économiser l'énergie ou aller vite. Pencher vers l'économie le garde plus frais et silencieux.",
        "Le dice al procesador si debe ahorrar energía o ir rápido. Inclinarse al ahorro lo mantiene más fresco y silencioso.",
        "Говорит процессору, экономить энергию или работать быстрее. Уклон в экономию делает его прохладнее и тише.",
        "告诉处理器是省电还是追求速度。偏向省电会让它更凉、更安静。",
        "CPU に省エネと速度のどちらを優先するかを伝えます。省エネ寄りにすると涼しく静かになります。",
    ]),
    ("LeverParkingTip", [
        "Lets Windows put unused processor cores to sleep. Sleeping cores make no heat. Faster modes keep more cores awake.",
        "Windows'un kullanılmayan çekirdekleri uyutmasına izin verir. Uyuyan çekirdek ısı üretmez. Hızlı modlar daha çok çekirdeği uyanık tutar.",
        "Erlaubt Windows, ungenutzte Kerne schlafen zu legen. Schlafende Kerne erzeugen keine Wärme. Schnellere Modi halten mehr Kerne wach.",
        "Permet à Windows d'endormir les cœurs inutilisés. Un cœur endormi ne chauffe pas. Les modes rapides gardent plus de cœurs éveillés.",
        "Permite a Windows dormir los núcleos sin uso. Un núcleo dormido no genera calor. Los modos rápidos mantienen más núcleos despiertos.",
        "Позволяет Windows усыплять неиспользуемые ядра. Спящие ядра не греются. Быстрые режимы держат больше ядер активными.",
        "允许 Windows 让闲置的核心休眠。休眠的核心不发热。更快的模式会让更多核心保持唤醒。",
        "使っていないコアを Windows が休ませられるようにします。休んでいるコアは発熱しません。速いモードほど多くのコアを起動したままにします。",
    ]),
    ("LeverCoolingPolicyTip", [
        "When the PC gets warm, Windows can either slow the processor down first (quieter) or spin the fans up first (faster).",
        "Bilgisayar ısındığında Windows ya önce işlemciyi yavaşlatır (daha sessiz) ya da önce fanları hızlandırır (daha hızlı).",
        "Wird der PC warm, bremst Windows entweder zuerst den Prozessor (leiser) oder dreht zuerst die Lüfter hoch (schneller).",
        "Quand le PC chauffe, Windows peut d'abord ralentir le processeur (plus silencieux) ou d'abord accélérer les ventilateurs (plus rapide).",
        "Cuando el PC se calienta, Windows puede frenar primero el procesador (más silencioso) o subir primero los ventiladores (más rápido).",
        "Когда ПК нагревается, Windows может сначала замедлить процессор (тише) или сначала раскрутить вентиляторы (быстрее).",
        "电脑变热时，Windows 可以先给处理器降速（更安静），或先提高风扇转速（更快）。",
        "PC が熱くなったとき、Windows は先に CPU を遅くする（静か）か、先にファンを回す（速い）かを選べます。",
    ]),
    ("LeverGpuPowerTip", [
        "The most power your NVIDIA graphics card may draw. Less power means less heat and quieter fans. Windows resets it after a restart.",
        "NVIDIA ekran kartınızın çekebileceği en fazla güç. Daha az güç, daha az ısı ve daha sessiz fan demektir. Yeniden başlatınca sıfırlanır.",
        "Die höchste Leistung, die Ihre NVIDIA-Grafikkarte ziehen darf. Weniger Leistung heißt weniger Wärme und leisere Lüfter. Nach einem Neustart wird sie zurückgesetzt.",
        "La puissance maximale de votre carte graphique NVIDIA. Moins de puissance = moins de chaleur et de bruit. Elle est réinitialisée au redémarrage.",
        "La potencia máxima que puede usar su tarjeta gráfica NVIDIA. Menos potencia = menos calor y ruido. Se restablece al reiniciar.",
        "Максимальная мощность видеокарты NVIDIA. Меньше мощность — меньше тепла и шума. Сбрасывается после перезагрузки.",
        "NVIDIA 显卡可以使用的最大功率。功率越低，发热越少、风扇越安静。重启后会恢复默认。",
        "NVIDIA グラフィックカードが使える最大電力。電力が少ないほど発熱とファン音が減ります。再起動すると元に戻ります。",
    ]),
    ("LeverVendorFanTip", [
        "Some ASUS and Lenovo Legion laptops have their own quiet, balanced and turbo fan modes. WinBlast0 switches them when it finds them.",
        "Bazı ASUS ve Lenovo Legion dizüstülerinin kendi sessiz, dengeli ve turbo fan modları vardır. WinBlast0 bulduğunda bunları değiştirir.",
        "Manche ASUS- und Lenovo-Legion-Laptops haben eigene Lüftermodi (leise, ausgewogen, Turbo). WinBlast0 schaltet sie, wenn es sie findet.",
        "Certains portables ASUS et Lenovo Legion ont leurs propres modes de ventilation (silencieux, équilibré, turbo). WinBlast0 les change s'il les trouve.",
        "Algunos portátiles ASUS y Lenovo Legion tienen sus propios modos de ventilador (silencioso, equilibrado, turbo). WinBlast0 los cambia si los encuentra.",
        "У некоторых ноутбуков ASUS и Lenovo Legion есть свои режимы вентилятора (тихий, сбалансированный, турбо). WinBlast0 переключает их, если находит.",
        "部分华硕和联想拯救者笔记本有自己的静音、平衡和狂暴风扇模式。WinBlast0 找到后会切换它们。",
        "一部の ASUS や Lenovo Legion のノート PC には独自の静音・バランス・ターボのファン モードがあります。WinBlast0 は見つけたら切り替えます。",
    ]),
    ("StepApplied", [
        "Changed",
        "Değiştirildi",
        "Geändert",
        "Modifié",
        "Cambiado",
        "Изменено",
        "已更改",
        "変更済み",
    ]),
    ("StepRestored", [
        "Put back",
        "Geri alındı",
        "Wiederhergestellt",
        "Restauré",
        "Restaurado",
        "Восстановлено",
        "已恢复",
        "元に戻しました",
    ]),
    ("StepOriginal", [
        "Already at your setting",
        "Zaten sizin ayarınızda",
        "Bereits Ihre Einstellung",
        "Déjà à votre réglage",
        "Ya está en su ajuste",
        "Уже ваша настройка",
        "已是您的设置",
        "すでにあなたの設定です",
    ]),
    ("StepUnsupported", [
        "Not available on this PC",
        "Bu bilgisayarda kullanılamaz",
        "Auf diesem PC nicht verfügbar",
        "Indisponible sur ce PC",
        "No disponible en este PC",
        "Недоступно на этом ПК",
        "此电脑不可用",
        "この PC では利用できません",
    ]),
    ("StepFailed", [
        "Failed",
        "Başarısız",
        "Fehlgeschlagen",
        "Échec",
        "Error",
        "Ошибка",
        "失败",
        "失敗",
    ]),
    ("StepTweakOff", [
        "Tweak switched off",
        "Ayar kapatıldı",
        "Tweak ausgeschaltet",
        "Réglage désactivé",
        "Ajuste desactivado",
        "Твик отключён",
        "已关闭调整",
        "調整をオフにしました",
    ]),
    ("StepTweakOn", [
        "Tweak switched back on",
        "Ayar yeniden açıldı",
        "Tweak wieder eingeschaltet",
        "Réglage réactivé",
        "Ajuste reactivado",
        "Твик снова включён",
        "已重新开启调整",
        "調整を再びオンにしました",
    ]),
    ("ThermalModeDone", [
        "{0} mode applied.",
        "{0} modu uygulandı.",
        "Modus „{0}“ angewendet.",
        "Mode « {0} » appliqué.",
        "Modo «{0}» aplicado.",
        "Режим «{0}» применён.",
        "已应用“{0}”模式。",
        "「{0}」モードを適用しました。",
    ]),
    ("ThermalModePartly", [
        "{0} mode applied, but some settings could not be changed. See the list on the Temperatures page.",
        "{0} modu uygulandı ancak bazı ayarlar değiştirilemedi. Sıcaklıklar sayfasındaki listeye bakın.",
        "Modus „{0}“ angewendet, aber einige Einstellungen ließen sich nicht ändern. Siehe Liste auf der Temperaturseite.",
        "Mode « {0} » appliqué, mais certains réglages n'ont pas pu être modifiés. Voir la liste sur la page Températures.",
        "Modo «{0}» aplicado, pero algunos ajustes no se pudieron cambiar. Vea la lista en la página Temperaturas.",
        "Режим «{0}» применён, но некоторые настройки изменить не удалось. См. список на странице температур.",
        "已应用“{0}”模式，但部分设置无法更改。请查看温度页面上的列表。",
        "「{0}」モードを適用しましたが、一部の設定は変更できませんでした。温度ページの一覧を確認してください。",
    ]),
    ("ParkingRestoreTip", [
        "Goes back to Windows' own default core parking settings for this power plan. You can undo it in Backup & Undo.",
        "Bu güç planı için Windows'un kendi varsayılan çekirdek park ayarlarına döner. Yedekleme ve Geri Alma'dan geri alabilirsiniz.",
        "Kehrt für diesen Energiesparplan zu den Windows-Standardwerten für Kern-Parking zurück. Rückgängig unter Sicherung & Rückgängig.",
        "Revient aux réglages de parking des cœurs par défaut de Windows pour ce mode d'alimentation. Annulable dans Sauvegarde et annulation.",
        "Vuelve a la configuración predeterminada de Windows para el aparcamiento de núcleos en este plan. Puede deshacerlo en Copia y deshacer.",
        "Возвращает стандартные настройки парковки ядер Windows для этой схемы питания. Отменить можно в разделе «Резервное копирование и отмена».",
        "为此电源计划恢复 Windows 自带的默认核心停放设置。可在“备份与撤销”中撤销。",
        "この電源プランのコア パーキング設定を Windows の既定値に戻します。「バックアップと元に戻す」で取り消せます。",
    ]),
    ("ThermalBusy", [
        "Another change is still running. Try again when it has finished.",
        "Başka bir değişiklik hâlâ sürüyor. Bitince tekrar deneyin.",
        "Eine andere Änderung läuft noch. Bitte versuchen Sie es danach erneut.",
        "Une autre modification est en cours. Réessayez quand elle sera terminée.",
        "Otro cambio sigue en curso. Inténtelo de nuevo cuando termine.",
        "Другое изменение ещё выполняется. Повторите, когда оно завершится.",
        "另一项更改仍在进行中。请在完成后重试。",
        "別の変更がまだ実行中です。終わってからもう一度お試しください。",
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
