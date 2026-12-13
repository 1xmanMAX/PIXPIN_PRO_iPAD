//! **Los PDF de la web, en el lector de PinDesk** (Android `PdfsDeLaWeb`,
//! ee125307; el dueño: «un PDF de la web, que se abra en el lector de la
//! app y no se descargue a ciegas»).
//!
//! En el PC el WebView2 sí pinta un PDF (el visor de Edge), pero una
//! descarga (`Content-Disposition: attachment`) se paraba. Ahora, si es un
//! PDF ([`es_pdf`]: por el tipo, por el nombre de la disposición o por la
//! dirección), el navegador la deja en una carpeta «de paso» y se abre en el
//! lector de PinDesk; y una página que es un PDF trae su botón «Abrir en el
//! lector» ([`direccion_de_pdf`]).

/// Lo más que se trae (un PDF más grande va a la descarga de siempre).
pub const LIMITE: u64 = 300 * 1024 * 1024;

const TIPOS_PDF: [&str; 6] = [
    "application/pdf",
    "application/x-pdf",
    "application/acrobat",
    "applications/vnd.pdf",
    "text/pdf",
    "application/vnd.pdf",
];

/// Los tipos que no dicen nada (ahí manda la dirección).
const TIPOS_GENERICOS: [&str; 7] = [
    "",
    "application/octet-stream",
    "binary/octet-stream",
    "application/force-download",
    "application/download",
    "application/x-download",
    "application/binary",
];

/// El tipo sin parámetros, en minúsculas.
pub fn tipo_base(tipo: &str) -> String {
    tipo.split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
}

/// **El nombre de archivo de `Content-Disposition`** (`filename*=UTF-8''…`
/// antes que `filename=…`).
pub fn nombre_de_la_disposicion(disposicion: &str) -> Option<String> {
    let partes: Vec<&str> = disposicion.split(';').map(str::trim).collect();
    let valor = |clave: &str| {
        partes.iter().find_map(|p| {
            let (k, v) = p.split_once('=')?;
            k.trim().eq_ignore_ascii_case(clave).then(|| v.trim())
        })
    };
    if let Some(v) = valor("filename*") {
        // charset'idioma'valor-con-%XX
        let mut trozos = v.trim_matches('"').splitn(3, '\'');
        let (_, _, cod) = (trozos.next(), trozos.next(), trozos.next());
        if let Some(n) = cod.and_then(descodificar_por_ciento)
            && !n.trim().is_empty()
        {
            return Some(n.trim().to_string());
        }
    }
    let v = valor("filename")?.trim().trim_matches('"').trim();
    (!v.is_empty()).then(|| v.to_string())
}

/// `%XX` a bytes, y esos bytes como UTF-8.
fn descodificar_por_ciento(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let h = std::str::from_utf8(&b[i + 1..i + 3]).ok()?;
            out.push(u8::from_str_radix(h, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// La dirección acaba en `.pdf` (sin la consulta ni el fragmento).
pub fn direccion_de_pdf(url: &str) -> bool {
    let sin = url.split('#').next().unwrap_or("");
    let sin = sin.split('?').next().unwrap_or("");
    sin.trim_end_matches('/')
        .to_ascii_lowercase()
        .ends_with(".pdf")
}

/// **¿Es un PDF?** Por el tipo (`application/pdf` y parientes); por el
/// nombre de la disposición acabado en `.pdf`; o por la dirección acabada en
/// `.pdf` cuando el tipo no dice nada. Una página (`text/html`) en una
/// dirección `.pdf` no lo es.
pub fn es_pdf(url: &str, tipo: &str, disposicion: &str) -> bool {
    let t = tipo_base(tipo);
    if TIPOS_PDF.contains(&t.as_str()) {
        return true;
    }
    if nombre_de_la_disposicion(disposicion)
        .is_some_and(|n| n.to_ascii_lowercase().ends_with(".pdf"))
    {
        return true;
    }
    TIPOS_GENERICOS.contains(&t.as_str()) && direccion_de_pdf(url)
}

/// **El nombre** con el que se abre: el de la disposición, o el último trozo
/// de la dirección; acabado en `.pdf` y sin caracteres que Windows no deja.
pub fn nombre(url: &str, disposicion: &str) -> String {
    let n = nombre_de_la_disposicion(disposicion).unwrap_or_else(|| {
        let sin = url.split(['#', '?']).next().unwrap_or("");
        let ultimo = sin.trim_end_matches('/').rsplit('/').next().unwrap_or("");
        descodificar_por_ciento(ultimo).unwrap_or_else(|| ultimo.to_string())
    });
    let limpio: String = n
        .chars()
        .map(|c| {
            if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    let limpio = limpio.trim();
    let cuantos = limpio.chars().count();
    let limpio: String = limpio.chars().skip(cuantos.saturating_sub(120)).collect();
    if limpio.to_ascii_lowercase().ends_with(".pdf") && limpio.len() > 4 {
        return limpio;
    }
    let base = match limpio.rsplit_once('.') {
        Some((b, _)) => b,
        None => &limpio,
    };
    let base = base.trim().trim_matches('.');
    format!("{}.pdf", if base.is_empty() { "documento" } else { base })
}

/// Si `cabeza` empieza (en su primer kilobyte) como un PDF: `%PDF-`.
pub fn parece_un_pdf(cabeza: &[u8]) -> bool {
    let hasta = cabeza.len().min(1024);
    cabeza[..hasta].windows(5).any(|w| w == b"%PDF-")
}

/// El tipo del documento de la pagina (`application/pdf` en el visor de
/// PDF del navegador).
pub const GUION_TIPO: &str = "(function(){ return String(document.contentType || ''); })();";

/// **Baja la pagina de ahora** (un PDF que se esta viendo) con un enlace
/// `download` de la misma pagina: la descarga lleva su sesion y el
/// navegador la desvia al lector. Devuelve `true` si se pidio.
pub const GUION_BAJAR: &str = "(function(){ try { var a = document.createElement('a'); a.href = location.href; a.download = ''; (document.body || document.documentElement).appendChild(a); a.click(); a.remove(); return true; } catch (e) { return false; } })();";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_pdf_por_el_tipo_la_disposicion_o_la_direccion() {
        assert!(es_pdf(
            "https://a.es/x",
            "application/pdf; charset=binary",
            ""
        ));
        assert!(es_pdf(
            "https://a.es/bajar?id=3",
            "application/octet-stream",
            "attachment; filename=\"Informe 2026.PDF\""
        ));
        assert!(es_pdf("https://a.es/doc.pdf?v=2#p3", "", ""));
        assert!(es_pdf(
            "https://a.es/doc.pdf",
            "application/force-download",
            ""
        ));
        // Una página en una dirección .pdf no lo es; ni un zip.
        assert!(!es_pdf("https://a.es/doc.pdf", "text/html", ""));
        assert!(!es_pdf("https://a.es/b.zip", "application/zip", ""));
        assert!(!es_pdf("https://a.es/b", "application/octet-stream", ""));
    }

    #[test]
    fn el_nombre_de_la_disposicion() {
        assert_eq!(
            nombre_de_la_disposicion("attachment; filename*=UTF-8''Gu%C3%ADa%20f%C3%ADsica.pdf"),
            Some("Guía física.pdf".into())
        );
        assert_eq!(
            nombre_de_la_disposicion("inline; filename=\"a b.pdf\"; filename*=UTF-8''c.pdf"),
            Some("c.pdf".into())
        );
        assert_eq!(
            nombre_de_la_disposicion("attachment; filename=tema1.pdf"),
            Some("tema1.pdf".into())
        );
        assert_eq!(nombre_de_la_disposicion("attachment"), None);
        assert_eq!(nombre_de_la_disposicion(""), None);
    }

    #[test]
    fn el_nombre_con_el_que_se_abre() {
        assert_eq!(
            nombre("https://a.es/temas/Tema%201.pdf?x=1", ""),
            "Tema 1.pdf"
        );
        assert_eq!(
            nombre("https://a.es/bajar", "attachment; filename=\"a/b:c.pdf\""),
            "a_b_c.pdf"
        );
        assert_eq!(nombre("https://a.es/bajar.php", ""), "bajar.pdf");
        assert_eq!(nombre("https://a.es/", ""), "a.pdf");
        assert_eq!(nombre("", ""), "documento.pdf");
    }

    #[test]
    fn parece_un_pdf_por_su_cabeza() {
        assert!(parece_un_pdf(b"%PDF-1.7\n..."));
        assert!(parece_un_pdf(b"\xef\xbb\xbf\n%PDF-1.4"));
        assert!(!parece_un_pdf(b"<!DOCTYPE html><html>"));
        assert!(!parece_un_pdf(b""));
        let mut lejos = vec![b' '; 2000];
        lejos.extend_from_slice(b"%PDF-");
        assert!(!parece_un_pdf(&lejos));
    }
}
