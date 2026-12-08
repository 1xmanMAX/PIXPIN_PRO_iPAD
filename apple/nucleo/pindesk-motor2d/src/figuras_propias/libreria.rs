//! **La libreria de figuras propias** («Mias», Android `FigurasPropias.kt`,
//! 4 y 5-dic-2026): PNG en `<datos>/figuras-propias/<id>.png`, la misma
//! carpeta que el movil (`files/figuras-propias/`) y la que viaja al
//! sincronizar (`pindesk_sincro::figuras`).
//!
//! Aqui va lo que no necesita pintar ni decodificar: listar, nombrar con
//! azar (dos aparatos que anaden una figura en el mismo instante no la
//! llaman igual), no duplicar la misma imagen y borrar.
//!
//! **Las figuras vectoriales** (Android `94caf066`, «Tomar del PDF») son el
//! SVG propio de la libreria de PDF, `<id>.svg` en la misma carpeta
//! ([`guardar_svg`], [`super::vectorial`]): viajan igual al sincronizar.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::UNIX_EPOCH;

/// La carpeta, dentro de la raiz de los datos.
pub const CARPETA: &str = "figuras-propias";

/// Una figura de la libreria: su PNG (o su SVG) y su hora (el orden en
/// «Mias»).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Figura {
    pub id: String,
    pub ruta: PathBuf,
    /// La hora del fichero, en ms.
    pub cuando: i64,
    pub bytes: u64,
}

impl Figura {
    /// Si es una figura vectorial (un SVG propio, lo tomado de un PDF).
    pub fn vectorial(&self) -> bool {
        self.ruta
            .extension()
            .and_then(|x| x.to_str())
            .is_some_and(|x| x.eq_ignore_ascii_case(super::vectorial::EXTENSION))
    }
}

/// Las extensiones de la libreria.
const EXTENSIONES: [&str; 2] = ["png", super::vectorial::EXTENSION];

/// La carpeta de las figuras en la raiz de los datos.
pub fn carpeta(raiz: &Path) -> PathBuf {
    raiz.join(CARPETA)
}

/// El id que viene de fuera, comprobado: nada de rutas, solo letras y
/// cifras ASCII, guiones y subrayados (`FigurasQueViajan.esIdValido`).
pub fn es_id_valido(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 80
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn hora_de(m: &std::fs::Metadata) -> i64 {
    m.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as i64)
}

/// **Las figuras**, la ultima arriba (por hora y, a la misma hora, por id).
pub fn todas(carpeta: &Path) -> Vec<Figura> {
    let Ok(l) = std::fs::read_dir(carpeta) else {
        return Vec::new();
    };
    let mut v: Vec<Figura> = l
        .flatten()
        .filter_map(|e| {
            let ruta = e.path();
            let (id, ext) = ruta.file_name()?.to_str()?.rsplit_once('.')?;
            if !EXTENSIONES.contains(&ext) {
                return None;
            }
            let id = id.to_string();
            let m = e.metadata().ok().filter(|m| m.is_file())?;
            es_id_valido(&id).then(|| Figura {
                id,
                cuando: hora_de(&m),
                bytes: m.len(),
                ruta,
            })
        })
        .collect();
    v.sort_by(|a, b| b.cuando.cmp(&a.cuando).then_with(|| b.id.cmp(&a.id)));
    v
}

/// La hora en base 36 (como `Long.toString(n, 36)`).
pub fn base36(mut n: u64) -> String {
    const CIFRAS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    if n == 0 {
        return "0".into();
    }
    let mut v = Vec::new();
    while n > 0 {
        v.push(CIFRAS[(n % 36) as usize]);
        n /= 36;
    }
    v.reverse();
    String::from_utf8(v).unwrap_or_default()
}

/// Un numero al azar (el `RandomState` de la biblioteca estandar se siembra
/// al azar en cada proceso; el contador lo cambia en cada llamada).
pub fn azar() -> u64 {
    static CUENTA: AtomicU64 = AtomicU64::new(0);
    let mut h = RandomState::new().build_hasher();
    h.write_u64(CUENTA.fetch_add(1, Ordering::Relaxed));
    h.finish()
}

/// **Un nombre nuevo**: la hora en base 36 y cuatro letras al azar, que no
/// este ya en la carpeta.
pub fn id_nuevo(carpeta: &Path, ahora_ms: i64, mut azar: impl FnMut() -> u64) -> String {
    const LETRAS: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    loop {
        let mut cola = String::with_capacity(4);
        for _ in 0..4 {
            cola.push(LETRAS[(azar() % LETRAS.len() as u64) as usize] as char);
        }
        let id = format!("{}-{cola}", base36(ahora_ms.max(0) as u64));
        if EXTENSIONES
            .iter()
            .all(|x| !carpeta.join(format!("{id}.{x}")).exists())
        {
            return id;
        }
    }
}

/// Si `bytes` son un PNG (por su firma).
pub fn es_png(bytes: &[u8]) -> bool {
    bytes.len() > 8 && bytes.starts_with(b"\x89PNG")
}

/// **La que ya es igual byte a byte**, si la hay: pegar dos veces el mismo
/// recorte no la duplica.
pub fn igual(carpeta: &Path, png: &[u8]) -> Option<Figura> {
    todas(carpeta).into_iter().find(|f| {
        !f.vectorial()
            && f.bytes == png.len() as u64
            && std::fs::read(&f.ruta).is_ok_and(|b| b == png)
    })
}

/// **Guarda los bytes de un PNG** en la libreria (o devuelve la que ya era
/// igual). El segundo valor dice si es nueva.
pub fn guardar_png(carpeta: &Path, png: &[u8], ahora_ms: i64) -> io::Result<(Figura, bool)> {
    if !es_png(png) {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "no es un PNG"));
    }
    if let Some(f) = igual(carpeta, png) {
        return Ok((f, false));
    }
    std::fs::create_dir_all(carpeta)?;
    let id = id_nuevo(carpeta, ahora_ms, azar);
    let ruta = carpeta.join(format!("{id}.png"));
    let tmp = carpeta.join(format!(".{id}.nueva"));
    std::fs::write(&tmp, png)?;
    std::fs::rename(&tmp, &ruta)?;
    let m = std::fs::metadata(&ruta)?;
    Ok((
        Figura {
            id,
            cuando: hora_de(&m),
            bytes: m.len(),
            ruta,
        },
        true,
    ))
}

/// Borra una figura (de aqui y, al sincronizar, de todos). `true` si estaba.
pub fn borrar(carpeta: &Path, id: &str) -> bool {
    es_id_valido(id)
        && EXTENSIONES
            .iter()
            .any(|x| std::fs::remove_file(carpeta.join(format!("{id}.{x}"))).is_ok())
}

/// **Guarda un SVG propio como figura vectorial** (lo que da «Tomar del
/// PDF»): tal cual, como `<id>.svg`; el mismo dos veces no se duplica. Un
/// SVG que no se sabe pintar no entra. El segundo valor dice si es nueva.
pub fn guardar_svg(carpeta: &Path, svg: &[u8], ahora_ms: i64) -> io::Result<(Figura, bool)> {
    let legible = std::str::from_utf8(svg)
        .ok()
        .and_then(super::vectorial::leer)
        .is_some();
    if !legible {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "no es un SVG que se sepa pintar",
        ));
    }
    if let Some(f) = todas(carpeta).into_iter().find(|f| {
        f.vectorial()
            && f.bytes == svg.len() as u64
            && std::fs::read(&f.ruta).is_ok_and(|b| b == svg)
    }) {
        return Ok((f, false));
    }
    std::fs::create_dir_all(carpeta)?;
    let id = id_nuevo(carpeta, ahora_ms, azar);
    let ruta = carpeta.join(format!("{id}.{}", super::vectorial::EXTENSION));
    let tmp = carpeta.join(format!(".{id}.nueva"));
    std::fs::write(&tmp, svg)?;
    std::fs::rename(&tmp, &ruta)?;
    let m = std::fs::metadata(&ruta)?;
    Ok((
        Figura {
            id,
            cuando: hora_de(&m),
            bytes: m.len(),
            ruta,
        },
        true,
    ))
}

/// **Un PNG con transparencia que ya cabe** se guarda tal cual, byte a byte
/// (el recorte de sujeto de Android, una pegatina ya hecha).
pub fn png_listo(bytes: &[u8], con_transparencia: bool, ancho: usize, alto: usize) -> bool {
    es_png(bytes) && con_transparencia && ancho.max(alto) <= super::recortes::LADO_MAXIMO
}

/// **Lo que se hace con una imagen que llega** (del portapapeles, de un
/// fichero o soltada encima): con transparencia, lista (se guarda tal cual o
/// pasada a PNG); opaca, al taller, empezando por rodear.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Destino {
    TalCual,
    Taller,
}

/// `HerramientaDeFigura.deEntrada`: con transparencia ya es una figura.
pub fn destino_de(con_transparencia: bool) -> Destino {
    if con_transparencia {
        Destino::TalCual
    } else {
        Destino::Taller
    }
}

/// **«Pegar el recorte que copiaste» no se ofrece dos veces**: se recuerda
/// la marca del portapapeles (su numero de secuencia en Windows) de lo
/// ultimo que se pego o se descarto, y con la misma marca no se vuelve a
/// ofrecer. Si se ofrece otra vez tras reabrir la aplicacion, pegarlo no
/// duplica ([`igual`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OfertaDelPortapapeles {
    ultimo: Option<u64>,
}

impl OfertaDelPortapapeles {
    /// Si hay que ofrecer lo que hay ahora (con imagen y marca `marca`).
    pub fn ofrecer(&self, con_imagen: bool, marca: u64) -> bool {
        con_imagen && self.ultimo != Some(marca)
    }

    /// Lo de `marca` ya se pego o se descarto.
    pub fn hecho(&mut self, marca: u64) {
        self.ultimo = Some(marca);
    }
}

/// **En que se comparte una figura de «Mias»** (Android `246201d8`,
/// `FigurasPropias.FormatoAlCompartir`): PNG (lo que mejor va en los
/// mensajes), SVG o PDF.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatoAlCompartir {
    Png,
    Svg,
    Pdf,
}

impl FormatoAlCompartir {
    pub fn extension(self) -> &'static str {
        match self {
            FormatoAlCompartir::Png => "png",
            FormatoAlCompartir::Svg => "svg",
            FormatoAlCompartir::Pdf => "pdf",
        }
    }

    /// El nombre del formato tal cual (no se traduce).
    pub fn rotulo(self) -> &'static str {
        match self {
            FormatoAlCompartir::Png => "PNG",
            FormatoAlCompartir::Svg => "SVG",
            FormatoAlCompartir::Pdf => "PDF",
        }
    }
}

/// **Los formatos en que se puede compartir una figura**, en el orden del
/// menu: PNG primero (el «Compartir» de un clic), luego SVG si es vectorial
/// y PDF siempre.
pub fn formatos_para_compartir(vectorial: bool) -> Vec<FormatoAlCompartir> {
    if vectorial {
        vec![
            FormatoAlCompartir::Png,
            FormatoAlCompartir::Svg,
            FormatoAlCompartir::Pdf,
        ]
    } else {
        vec![FormatoAlCompartir::Png, FormatoAlCompartir::Pdf]
    }
}

/// El nombre del fichero que se comparte: `PinDesk-<id>.<ext>`.
pub fn nombre_para_compartir(id: &str, formato: FormatoAlCompartir) -> String {
    format!("PinDesk-{id}.{}", formato.extension())
}

/// **El lado mayor del PNG de una figura vectorial al compartirla**
/// (Android: 2048 px), y su ancho para una figura de `ancho` × `alto`.
pub const LADO_AL_COMPARTIR: u32 = 2048;

pub fn ancho_al_compartir(ancho: f64, alto: f64) -> u32 {
    let lado = f64::from(LADO_AL_COMPARTIR);
    if ancho >= alto {
        LADO_AL_COMPARTIR
    } else {
        ((lado * ancho / alto.max(1e-9)) as u32).max(1)
    }
}
