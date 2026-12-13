//! **El buscador de los ajustes** (13-nov-2026, puerto de
//! `ajustes/BuscadorDeAjustes.kt` de Android 0.215, 2dcc3d7f). El usuario,
//! en el movil: «el buscador de configuraciones esta mal».
//!
//! En el PC el indice ya salia del propio registro (las filas que pinta la
//! ventana, en el idioma puesto, con el titulo de su grupo y su seccion),
//! pero se buscaba por trozos exactos: «voces» no encontraba «voz», una
//! letra bailada («microfno») lo dejaba en blanco y «micro» o «dark» no
//! encontraban nada. Ahora cada palabra buscada casa con una de la fila:
//!
//! - **entera** o **sin tildes ni mayusculas** (tambien la `ı` turca, las
//!   vocales del arabe y su `ال`);
//! - **en singular o en plural** ([`formas`]: «voces» → «voz», «claves» →
//!   «clave», «Einstellungen» → «Einstellung», «ayarlar» → «ayar»);
//! - **por su principio** («diag» → «diagnostico»; en chino, japones y
//!   coreano, que no separan palabras, por cualquier trozo);
//! - **por un sinonimo**, en los catorce idiomas ([`SINONIMOS`]: «micro» →
//!   «microfono», «dark» → «oscuro», «contraseña» → «clave»);
//! - y, si no hay otra cosa, **con una letra de mas, de menos, cambiada o
//!   dos bailadas** ([`distancia`]), solo en palabras de cinco letras o mas.
//!
//! **Todas** las palabras tienen que casar («barra pin» afina en vez de
//! ensanchar); las que no dicen nada («de», «la», «the») no cuentan si hay
//! otras. Lo que casa en el titulo pesa el triple, en el grupo o la seccion
//! el doble y en la explicacion solo si casa de verdad. Un titulo que es
//! justo lo buscado va arriba del todo, y lo flojo (las erratas) solo sale
//! si no hay nada mejor ([`quedarse_con_lo_bueno`]).
//!
//! Sin ventanas: se prueba aqui, con los textos de los catorce idiomas.

/// Las palabras que no dicen nada, en los catorce idiomas (ya normales).
const VACIAS: &[&str] = &[
    "de",
    "la",
    "el",
    "los",
    "las",
    "del",
    "y",
    "o",
    "en",
    "a",
    "al",
    "un",
    "una",
    "por",
    "para",
    "con",
    "the",
    "of",
    "and",
    "or",
    "in",
    "to",
    "for",
    "a",
    "an",
    "on",
    "le",
    "les",
    "des",
    "du",
    "et",
    "ou",
    "der",
    "die",
    "das",
    "und",
    "oder",
    "im",
    "zu",
    "di",
    "il",
    "e",
    "da",
    "do",
    "dos",
    "das",
    "no",
    "na",
    "em",
    "dan",
    "di",
    "ke",
    "yang",
    "ve",
    "ile",
    "и",
    "в",
    "на",
    "с",
    "для",
    "का",
    "की",
    "के",
    "में",
    "और",
    "في",
    "و",
    "من",
];

/// **Lo que la gente escribe por lo que la pantalla dice**, en los catorce
/// idiomas. Cada fila es un grupo de palabras que valen unas por otras; ya
/// sin tildes. Cortas a proposito: un sinonimo de mas ensucia mas que ayuda.
pub const SINONIMOS: &[&[&str]] = &[
    &[
        "voz",
        "habla",
        "hablar",
        "dictado",
        "dictar",
        "voice",
        "speech",
        "dictation",
        "voix",
        "dictee",
        "stimme",
        "sprache",
        "diktat",
        "voce",
        "dettatura",
        "fala",
        "ditado",
        "suara",
        "dikte",
        "голос",
        "речь",
        "диктовка",
        "ses",
        "konusma",
        "音声",
        "语音",
        "声音",
        "음성",
        "목소리",
        "आवाज",
        "आवाज़",
        "صوت",
    ],
    &[
        "microfono",
        "micro",
        "mic",
        "microphone",
        "mikrofon",
        "mikrofonu",
        "microfone",
        "микрофон",
        "麦克风",
        "话筒",
        "マイク",
        "마이크",
        "माइक",
        "माइक्रोफोन",
        "ميكروفون",
    ],
    &[
        "oscuro",
        "noche",
        "negro",
        "dark",
        "night",
        "sombre",
        "nuit",
        "dunkel",
        "nacht",
        "scuro",
        "notte",
        "escuro",
        "noite",
        "gelap",
        "malam",
        "karanlik",
        "gece",
        "темный",
        "темная",
        "ночь",
        "暗色",
        "深色",
        "夜间",
        "ダーク",
        "夜",
        "다크",
        "어두운",
        "डार्क",
        "रात",
        "داكن",
        "ليلي",
    ],
    &[
        "tema",
        "aspecto",
        "apariencia",
        "theme",
        "appearance",
        "look",
        "theme",
        "apparence",
        "design",
        "erscheinungsbild",
        "aspetto",
        "aparencia",
        "tampilan",
        "gorunum",
        "тема",
        "оформление",
        "主题",
        "外观",
        "テーマ",
        "外観",
        "테마",
        "모양",
        "थीम",
        "سمة",
        "مظهر",
    ],
    &[
        "clave",
        "contrasena",
        "password",
        "token",
        "llave",
        "key",
        "cle",
        "mot",
        "passe",
        "schlussel",
        "passwort",
        "chiave",
        "senha",
        "chave",
        "kunci",
        "sandi",
        "anahtar",
        "sifre",
        "ключ",
        "пароль",
        "密钥",
        "密码",
        "キー",
        "パスワード",
        "키",
        "비밀번호",
        "कुंजी",
        "पासवर्ड",
        "مفتاح",
        "كلمة",
    ],
    &[
        "idioma",
        "lenguaje",
        "lengua",
        "language",
        "langue",
        "sprache",
        "lingua",
        "bahasa",
        "dil",
        "язык",
        "语言",
        "言語",
        "언어",
        "भाषा",
        "لغة",
        "اللغة",
    ],
    &[
        "borrar",
        "eliminar",
        "quitar",
        "suprimir",
        "delete",
        "remove",
        "erase",
        "supprimer",
        "effacer",
        "loschen",
        "entfernen",
        "eliminare",
        "cancellare",
        "excluir",
        "apagar",
        "hapus",
        "sil",
        "kaldir",
        "удалить",
        "удаление",
        "删除",
        "削除",
        "삭제",
        "हटाएँ",
        "हटाना",
        "حذف",
    ],
    &[
        "atajo",
        "tecla",
        "teclado",
        "shortcut",
        "hotkey",
        "key",
        "raccourci",
        "touche",
        "tastenkurzel",
        "kurzbefehl",
        "scorciatoia",
        "tasto",
        "atalho",
        "tecla",
        "pintasan",
        "kisayol",
        "сочетание",
        "горячая",
        "快捷键",
        "ショートカット",
        "단축키",
        "शॉर्टकट",
        "اختصار",
    ],
    &[
        "captura",
        "pantallazo",
        "screenshot",
        "recorte",
        "capture",
        "bildschirmfoto",
        "schnappschuss",
        "cattura",
        "screenshot",
        "tangkapan",
        "ekran",
        "скриншот",
        "снимок",
        "截图",
        "截屏",
        "スクリーンショット",
        "キャプチャ",
        "스크린샷",
        "캡처",
        "स्क्रीनशॉट",
        "لقطة",
    ],
    &[
        "ia",
        "asistente",
        "inteligencia",
        "chatbot",
        "bot",
        "ai",
        "assistant",
        "ki",
        "assistent",
        "assistente",
        "asisten",
        "yz",
        "asistan",
        "ии",
        "ассистент",
        "助手",
        "人工智能",
        "アシスタント",
        "어시스턴트",
        "비서",
        "सहायक",
        "مساعد",
    ],
    &[
        "rendimiento",
        "velocidad",
        "lento",
        "lentitud",
        "fluidez",
        "performance",
        "speed",
        "slow",
        "lag",
        "leistung",
        "geschwindigkeit",
        "langsam",
        "prestazioni",
        "velocita",
        "lento",
        "desempenho",
        "kinerja",
        "lambat",
        "performans",
        "hiz",
        "производительность",
        "скорость",
        "性能",
        "速度",
        "パフォーマンス",
        "성능",
        "속도",
        "प्रदर्शन",
        "أداء",
    ],
    &[
        "letra",
        "fuente",
        "tipografia",
        "font",
        "police",
        "schrift",
        "schriftart",
        "carattere",
        "fonte",
        "huruf",
        "yazi",
        "шрифт",
        "字体",
        "フォント",
        "글꼴",
        "फ़ॉन्ट",
        "خط",
    ],
    &[
        "restablecer",
        "fabrica",
        "reset",
        "reiniciar",
        "defecto",
        "predeterminado",
        "default",
        "reinitialiser",
        "zurucksetzen",
        "standard",
        "ripristina",
        "redefinir",
        "padrao",
        "atur",
        "sifirla",
        "varsayilan",
        "сброс",
        "умолчанию",
        "重置",
        "默认",
        "リセット",
        "既定",
        "재설정",
        "기본값",
        "रीसेट",
        "إعادة",
    ],
    &[
        "telefono",
        "movil",
        "celular",
        "dispositivo",
        "aparato",
        "phone",
        "mobile",
        "device",
        "telephone",
        "portable",
        "handy",
        "telefon",
        "gerat",
        "cellulare",
        "telefone",
        "dispositivo",
        "ponsel",
        "perangkat",
        "cihaz",
        "телефон",
        "устройство",
        "手机",
        "设备",
        "スマホ",
        "携帯",
        "端末",
        "휴대폰",
        "기기",
        "फ़ोन",
        "डिवाइस",
        "هاتف",
        "جهاز",
    ],
    &[
        "bajar",
        "descargar",
        "descarga",
        "download",
        "telecharger",
        "herunterladen",
        "scaricare",
        "baixar",
        "unduh",
        "indir",
        "скачать",
        "загрузка",
        "下载",
        "ダウンロード",
        "다운로드",
        "डाउनलोड",
        "تنزيل",
    ],
    &[
        "transcribir",
        "transcripcion",
        "texto",
        "transcribe",
        "transcription",
        "transcrire",
        "transkription",
        "trascrizione",
        "transcricao",
        "transkripsi",
        "transkripsiyon",
        "расшифровка",
        "转写",
        "文字起こし",
        "전사",
        "प्रतिलेखन",
        "نسخ",
    ],
];

/// Si es una letra de las escrituras que no separan palabras (chino,
/// japones, coreano): ahi se busca por trozos.
fn es_cjk(c: char) -> bool {
    matches!(c as u32,
        0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0xAC00..=0xD7AF | 0x1100..=0x11FF)
}

/// **Sin tildes ni mayusculas**: la `ı` y la `İ` del turco, la `ß`, las
/// vocales cortas y las variantes del alif del arabe. Tambien las tildes
/// **descompuestas** (letra y marca aparte, U+0300 a U+036F), como las
/// escriben algunos lectores de texto (OCR) y el texto pegado de un Mac
/// (8-dic-2026, como `GaleriaLogica.plegar` de Android del 7-dic).
pub fn normal(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        match c {
            'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' | 'ā' => out.push('a'),
            'é' | 'è' | 'ë' | 'ê' | 'ē' | 'ę' => out.push('e'),
            'í' | 'ì' | 'ï' | 'î' | 'ı' | 'ī' => out.push('i'),
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' | 'ø' | 'ō' => out.push('o'),
            'ú' | 'ù' | 'ü' | 'û' | 'ū' => out.push('u'),
            'ñ' | 'ń' => out.push('n'),
            'ç' | 'ć' | 'č' => out.push('c'),
            'ş' | 'ś' | 'š' => out.push('s'),
            'ğ' => out.push('g'),
            'ý' | 'ÿ' => out.push('y'),
            'ž' | 'ź' | 'ż' => out.push('z'),
            'ł' => out.push('l'),
            'ß' => out.push_str("ss"),
            'ё' => out.push('е'),
            'й' => out.push('и'),
            // El punto de la `İ` turca en minuscula y las vocales del arabe.
            '\u{0300}'..='\u{036F}' | '\u{064B}'..='\u{0652}' | '\u{0640}' => {}
            'أ' | 'إ' | 'آ' => out.push('ا'),
            'ة' => out.push('ه'),
            'ى' => out.push('ي'),
            otro => out.push(otro),
        }
    }
    out
}

/// Lo que separa palabras: espacios y signos (no las marcas de las vocales
/// del hindi, que van pegadas a su letra).
pub(crate) fn separa(c: char) -> bool {
    c.is_whitespace()
        || c.is_ascii_punctuation()
        || matches!(
            c,
            '«' | '»'
                | '¿'
                | '¡'
                | '…'
                | '–'
                | '—'
                | '·'
                | '‹'
                | '›'
                | '“'
                | '”'
                | '‘'
                | '’'
                | '、'
                | '。'
                | '，'
                | '：'
                | '；'
                | '（'
                | '）'
                | '・'
                | '「'
                | '」'
                | '！'
                | '？'
                | '،'
                | '؛'
                | '؟'
                | '।'
        )
}

/// Las palabras de un texto, ya normales.
pub fn palabras(s: &str) -> Vec<String> {
    normal(s)
        .split(separa)
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect()
}

/// **Las formas de una palabra** para que el singular y el plural se
/// encuentren: «voces» → «voz», «claves» → «clave», «idiomas» → «idioma»,
/// «paneles» → «panel», «entries» → «entry», «Einstellungen» →
/// «einstellung», «ayarlar» → «ayar».
pub fn formas(p: &str) -> Vec<String> {
    let mut f = vec![p.to_string()];
    let n = p.chars().count();
    let mut quitar = |suf: &str, por: &str, minimo: usize| {
        if n > minimo
            && let Some(raiz) = p.strip_suffix(suf)
        {
            let nueva = format!("{raiz}{por}");
            if !f.contains(&nueva) {
                f.push(nueva);
            }
        }
    };
    quitar("ces", "z", 3);
    quitar("ies", "y", 4);
    quitar("es", "", 4);
    quitar("s", "", 3);
    quitar("en", "", 5);
    quitar("ler", "", 5);
    quitar("lar", "", 5);
    f
}

/// Cuantas letras de mas, de menos o cambiadas hay entre dos palabras, con
/// dos bailadas («vzo») como una, hasta `tope` (mas: `tope + 1`).
pub fn distancia(a: &str, b: &str, tope: usize) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.len().abs_diff(b.len()) > tope {
        return tope + 1;
    }
    let mut antes_de_antes = vec![0usize; b.len() + 1];
    let mut antes: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut ahora = vec![0usize; b.len() + 1];
        ahora[0] = i;
        let mut minimo = ahora[0];
        for j in 1..=b.len() {
            let igual = usize::from(a[i - 1] != b[j - 1]);
            let mut v = (antes[j] + 1)
                .min(ahora[j - 1] + 1)
                .min(antes[j - 1] + igual);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(antes_de_antes[j - 2] + 1);
            }
            ahora[j] = v;
            minimo = minimo.min(v);
        }
        if minimo > tope {
            return tope + 1;
        }
        antes_de_antes = antes;
        antes = ahora;
    }
    antes[b.len()]
}

fn sinonimos(p: &str) -> impl Iterator<Item = &'static [&'static str]> + '_ {
    SINONIMOS.iter().copied().filter(move |g| g.contains(&p))
}

/// **Cuanto casa una palabra buscada `q` con una de la fila `p`** (las dos
/// ya normales): 0 es que no.
pub fn casa(q: &str, p: &str) -> u32 {
    if q == p {
        return 100;
    }
    let fq = formas(q);
    let fp = formas(p);
    if fq.iter().any(|f| fp.contains(f)) {
        return 90;
    }
    let lq = q.chars().count();
    // Chino, japones y coreano: cualquier trozo (no hay espacios).
    if q.chars().any(es_cjk) {
        return if p.contains(q) { 80 } else { 0 };
    }
    // Por el principio: «diag» encuentra «diagnostico». Una letra sola no
    // dice nada.
    if lq >= 2 && p.starts_with(q) {
        return 80;
    }
    if fq
        .iter()
        .any(|f| f.chars().count() >= 3 && p.starts_with(f.as_str()))
    {
        return 75;
    }
    // El articulo pegado del arabe: «الإجابات» empieza por «ال».
    if let Some(sin) = p.strip_prefix("ال")
        && sin.starts_with(q)
        && lq >= 2
    {
        return 75;
    }
    let por_sinonimo = |a: &str| sinonimos(a).any(|g| fp.iter().any(|f| g.contains(&f.as_str())));
    if por_sinonimo(q) || fq.iter().any(|f| por_sinonimo(f)) {
        return 60;
    }
    // Dentro de la palabra: «grafica» en «tarjetagrafica».
    if lq >= 4 && p.contains(q) {
        return 50;
    }
    // Con una letra mal (dos en las largas): solo palabras de cierto tamano,
    // o todo casa con todo.
    if lq >= 5 {
        let tope = if lq >= 9 { 2 } else { 1 };
        if distancia(q, p, tope) <= tope {
            return 30;
        }
        let principio: String = p.chars().take(lq).collect();
        if p.chars().count() > lq && distancia(q, &principio, 1) <= 1 {
            return 25;
        }
    }
    0
}

/// Las palabras buscadas que cuentan: sin las vacias, salvo que no haya
/// otras.
pub fn buscadas(consulta: &str) -> Vec<String> {
    let todas = palabras(consulta);
    let llenas: Vec<String> = todas
        .iter()
        .filter(|p| !VACIAS.contains(&p.as_str()))
        .cloned()
        .collect();
    if llenas.is_empty() { todas } else { llenas }
}

/// **Los puntos de una fila** para `consulta`: `titulo` (la etiqueta),
/// `resto` (su grupo y su seccion) y `ayuda` (la explicacion). `None` si
/// alguna palabra no casa (o no hay nada que buscar).
pub fn puntuar(consulta: &str, titulo: &str, resto: &str, ayuda: &str) -> Option<u32> {
    let q = buscadas(consulta);
    if q.is_empty() {
        return None;
    }
    let t = palabras(titulo);
    let r = palabras(resto);
    let a = palabras(ayuda);
    let mejor_en = |w: &str, lista: &[String]| lista.iter().map(|p| casa(w, p)).max().unwrap_or(0);
    let mut puntos = 0;
    for w in &q {
        let en_titulo = mejor_en(w, &t);
        let en_resto = mejor_en(w, &r);
        // En la explicacion, solo lo que casa de verdad: una letra bailada
        // contra un parrafo casa con casi todo.
        let en_ayuda = Some(mejor_en(w, &a)).filter(|v| *v >= 75).unwrap_or(0);
        let mejor = (en_titulo * 3).max(en_resto * 2).max(en_ayuda);
        if mejor == 0 {
            return None;
        }
        puntos += mejor;
    }
    // El titulo que es justo lo buscado, arriba del todo (sin contar «de»,
    // «la»...: «calidad de las respuestas» es justo «Calidad de las
    // respuestas»).
    let llenas: Vec<&String> = t.iter().filter(|p| !VACIAS.contains(&p.as_str())).collect();
    let llenas: Vec<&String> = if llenas.is_empty() {
        t.iter().collect()
    } else {
        llenas
    };
    if llenas.len() == q.len() && q.iter().all(|w| llenas.iter().any(|p| casa(w, p) >= 90)) {
        puntos += 150;
    }
    Some(puntos)
}

/// **Lo flojo solo si no hay nada mejor**: con «idioma» bien escrito no hace
/// falta adivinar erratas. `v`: (puntos, lo que sea) de una misma busqueda
/// de `cuantas` palabras.
pub fn quedarse_con_lo_bueno<T>(v: Vec<(u32, T)>, cuantas: usize) -> Vec<(u32, T)> {
    let n = cuantas.max(1) as u32;
    let mejor = v.iter().map(|(p, _)| p / n).max().unwrap_or(0);
    if mejor >= 150 {
        v.into_iter().filter(|(p, _)| p / n >= 75).collect()
    } else {
        v
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use pindesk_store::{Catalogo, Idioma};

    #[test]
    fn las_tildes_descompuestas_se_pliegan_como_las_compuestas() {
        // «Señor árbol» con cada tilde aparte de su letra (NFD).
        let descompuesto = "Sen\u{0303}or a\u{0301}rbol";
        assert_eq!(normal(descompuesto), "senor arbol");
        assert_eq!(normal(descompuesto), normal("Señor árbol"));
        // Caso negativo: una letra sin marca se queda como esta.
        assert_eq!(normal("Arbol"), "arbol");
    }

    #[test]
    fn sin_tildes_en_plural_y_con_erratas() {
        assert!(puntuar("voces", "Voz del asistente", "", "").is_some());
        assert!(puntuar("claves", "Clave de la API", "", "").is_some());
        assert!(puntuar("IDIOMAS", "Idioma de la app", "", "").is_some());
        assert!(puntuar("energia", "Ahorro de energía", "", "").is_some());
        assert!(puntuar("microfno", "Probar el micrófono", "", "").is_some());
        assert!(puntuar("diag", "Diagnóstico", "", "").is_some());
        assert!(puntuar("micro", "Probar el micrófono", "", "").is_some());
        assert!(puntuar("dark", "Modo oscuro", "", "").is_some());
        assert!(puntuar("contraseña", "Clave de Claude", "", "").is_some());
        assert!(puntuar("einstellungen", "Einstellung", "", "").is_some());
        assert!(puntuar("ayarlar", "Ayar", "", "").is_some());
    }

    #[test]
    fn todas_las_palabras_tienen_que_casar_y_las_vacias_no_cuentan() {
        assert!(puntuar("gif fotogramas", "Fotogramas del GIF", "", "").is_some());
        assert!(puntuar("gif dias", "Fotogramas del GIF", "", "").is_none());
        assert!(puntuar("   ", "Fotogramas", "", "").is_none());
        assert!(puntuar("de", "Calidad de las respuestas", "", "").is_some());
        // El titulo justo va arriba del todo.
        let justo = puntuar(
            "calidad de las respuestas",
            "Calidad de las respuestas",
            "",
            "",
        );
        let de_lado = puntuar("calidad", "Calidad del audio", "", "");
        assert!(justo.unwrap() > de_lado.unwrap() + 150);
    }

    #[test]
    fn el_titulo_pesa_mas_que_el_grupo_y_la_ayuda_solo_si_casa_de_verdad() {
        let titulo = puntuar("voz", "Voz", "", "").unwrap();
        let grupo = puntuar("voz", "Motor", "Voz", "").unwrap();
        let ayuda = puntuar("voz", "Motor", "", "La voz que lee").unwrap();
        assert!(titulo > grupo && grupo > ayuda);
        // Caso negativo: una errata contra la explicacion no vale.
        assert!(puntuar("microfno", "Motor", "", "El microfono que se usa").is_none());
    }

    #[test]
    fn lo_flojo_solo_si_no_hay_nada_mejor() {
        let q = "idioma";
        let v = vec![
            (puntuar(q, "Idioma", "", "").unwrap(), "idioma"),
            // Una errata en el grupo: floja al lado del titulo justo.
            (puntuar(q, "Motor", "Idiota", "").unwrap_or(0), "errata"),
        ];
        let v: Vec<_> = v.into_iter().filter(|(p, _)| *p > 0).collect();
        let quedan = quedarse_con_lo_bueno(v, 1);
        assert_eq!(
            quedan.iter().map(|(_, n)| *n).collect::<Vec<_>>(),
            ["idioma"]
        );
    }

    /// Quien viene del movil busca «Modo ligero» (Android 0.282): es el
    /// «Ahorro de energia» de aqui, que lo dice en su explicacion.
    #[test]
    fn el_modo_ligero_del_movil_lleva_al_ahorro() {
        for (idioma, buscado) in [
            (Idioma::Espanol, "modo ligero"),
            (Idioma::Ingles, "lite mode"),
        ] {
            let t = Catalogo::nuevo(idioma);
            assert!(
                puntuar(
                    buscado,
                    &t.t("ajustes2-ahorro"),
                    "",
                    &t.t("ajustes2-ayuda-ahorro")
                )
                .is_some(),
                "{idioma:?}"
            );
            // Caso negativo: no saca otra fila cualquiera.
            assert!(
                puntuar(buscado, &t.t("ajustes2-escala"), "", "").is_none(),
                "{idioma:?}"
            );
        }
    }

    #[test]
    fn la_distancia_cuenta_las_bailadas_como_una() {
        assert_eq!(distancia("voz", "vzo", 2), 1);
        assert_eq!(distancia("microfono", "microfno", 2), 1);
        assert!(distancia("abc", "xyzuvw", 1) > 1);
    }

    /// Las claves de las filas de Ajustes con que se prueba cada idioma.
    const FILAS: &[&str] = &[
        "ajustes2-asistente-calidad",
        "ajustes2-escala",
        "ajustes2-caducidad",
        "ajustes2-ahorro",
        "ajustes2-agrupar-bandeja",
    ];

    /// **En los catorce idiomas**: cada titulo se encuentra entero, por cada
    /// principio de su palabra mas larga (en chino, japones y coreano, por
    /// cada trozo desde el principio), con una errata en las palabras largas,
    /// y no se encuentra con el titulo de otra fila.
    #[test]
    fn en_los_catorce_idiomas_con_cada_principio_y_una_errata() {
        for idioma in Idioma::TODOS {
            let t = Catalogo::nuevo(idioma);
            let titulos: Vec<String> = FILAS.iter().map(|k| t.t(k)).collect();
            for (i, titulo) in titulos.iter().enumerate() {
                assert!(
                    puntuar(titulo, titulo, "", "").is_some_and(|p| p >= 150),
                    "{idioma:?}: «{titulo}» no se encuentra a si mismo"
                );
                let larga = palabras(titulo)
                    .into_iter()
                    .filter(|p| !VACIAS.contains(&p.as_str()))
                    .max_by_key(|p| p.chars().count())
                    .unwrap();
                let letras: Vec<char> = larga.chars().collect();
                let desde = if larga.chars().any(es_cjk) { 1 } else { 2 };
                for n in desde..=letras.len() {
                    let principio: String = letras[..n].iter().collect();
                    assert!(
                        puntuar(&principio, titulo, "", "").is_some(),
                        "{idioma:?}: «{principio}» no encuentra «{titulo}»"
                    );
                }
                if letras.len() >= 6 && !larga.chars().any(es_cjk) {
                    let mut mal = letras.clone();
                    mal.swap(2, 3);
                    let mal: String = mal.into_iter().collect();
                    assert!(
                        puntuar(&mal, titulo, "", "").is_some(),
                        "{idioma:?}: la errata «{mal}» no encuentra «{titulo}»"
                    );
                }
                // Caso negativo: el titulo de otra fila entero no casa.
                let otro = &titulos[(i + 2) % titulos.len()];
                assert!(
                    puntuar(otro, titulo, "", "").is_none(),
                    "{idioma:?}: «{otro}» no deberia encontrar «{titulo}»"
                );
            }
        }
    }
}
