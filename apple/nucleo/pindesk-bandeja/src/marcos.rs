//! **Los marcos de los visores en la bandeja** (13-dic-2026), lo puro.
//!
//! El dueno pidio ver en la bandeja, aparte del historial, los marcos que
//! pone en los visores: agrupados por documento, cada uno con su miniatura,
//! para copiarlos o arrastrarlos como cualquier otra fila.
//!
//! Los marcos **no se guardan otra vez**: siguen en su sitio de siempre (el
//! `<fichero>.pixpin-marcos` de cada documento, o el del mensaje de un
//! adjunto). La bandeja solo apunta **que documentos tienen marcos**
//! ([`Indice`], el `marcos.txt` de su carpeta, una ruta por linea) y guarda
//! en una cache los recortes PNG que hacen falta para copiarlos y
//! arrastrarlos ([`carpeta_del_recorte`]), que se rehacen si el marco, su
//! numero o el documento cambian y se barren cuando el marco se va.
//!
//! Aqui: el indice, la carpeta de cada recorte y recortar una imagen.

use std::path::{Path, PathBuf};

use crate::modelo::huella;

/// Cuantos documentos se recuerdan como mucho (los ultimos tocados).
pub const MAX_DOCUMENTOS: usize = 200;

/// **Los documentos con marcos**, el ultimo tocado primero.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Indice {
    pub documentos: Vec<PathBuf>,
}

impl Indice {
    /// Del texto de `marcos.txt` (una ruta por linea; las vacias no cuentan
    /// y una repetida vale una vez).
    pub fn de_texto(texto: &str) -> Indice {
        let mut i = Indice::default();
        for l in texto.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let r = PathBuf::from(l);
            if !i.documentos.contains(&r) && i.documentos.len() < MAX_DOCUMENTOS {
                i.documentos.push(r);
            }
        }
        i
    }

    pub fn a_texto(&self) -> String {
        let mut t = String::new();
        for d in &self.documentos {
            t.push_str(&d.to_string_lossy());
            t.push('\n');
        }
        t
    }

    /// **Un documento cambio sus marcos**: con alguno, sube el primero; sin
    /// ninguno, se va. `true` si el indice cambio.
    pub fn apuntar(&mut self, doc: &Path, con_marcos: bool) -> bool {
        let antes = self.documentos.clone();
        self.documentos.retain(|d| d != doc);
        if con_marcos {
            self.documentos.insert(0, doc.to_path_buf());
            self.documentos.truncate(MAX_DOCUMENTOS);
        }
        self.documentos != antes
    }
}

/// La carpeta de los recortes de un documento (dentro de la cache).
pub fn carpeta_del_documento(cache: &Path, doc: &Path) -> PathBuf {
    cache.join(format!("{:016x}", huella(doc.to_string_lossy().as_bytes())))
}

/// **La carpeta del recorte de un marco**: cambia si cambia el marco (su
/// `clave`, la de su caja y su parte), su numero `n` o el documento (su
/// `sello`: fecha y peso), asi que un recorte viejo nunca se confunde con
/// uno nuevo. Dentro va el PNG con su nombre (el que se lleva al soltarlo)
/// y su miniatura.
pub fn carpeta_del_recorte(cache: &Path, doc: &Path, clave: u64, n: usize, sello: u64) -> PathBuf {
    let mut b = Vec::with_capacity(24);
    b.extend_from_slice(&clave.to_le_bytes());
    b.extend_from_slice(&(n as u64).to_le_bytes());
    b.extend_from_slice(&sello.to_le_bytes());
    carpeta_del_documento(cache, doc).join(format!("{:016x}", huella(&b)))
}

/// **Recorta** la caja `[x0, y0, x1, y1]` (en pixeles, puede salirse) de una
/// imagen RGBA de `ancho` x `alto`. `None` si no queda nada dentro.
pub fn recortar(
    ancho: u32,
    alto: u32,
    pixeles: &[u8],
    caja: [f64; 4],
) -> Option<(u32, u32, Vec<u8>)> {
    if pixeles.len() < ancho as usize * alto as usize * 4 {
        return None;
    }
    let lim = |v: f64, tope: u32| v.round().clamp(0.0, f64::from(tope)) as u32;
    let (x0, x1) = (
        lim(caja[0].min(caja[2]), ancho),
        lim(caja[0].max(caja[2]), ancho),
    );
    let (y0, y1) = (
        lim(caja[1].min(caja[3]), alto),
        lim(caja[1].max(caja[3]), alto),
    );
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let (w, h) = (x1 - x0, y1 - y0);
    let mut v = Vec::with_capacity(w as usize * h as usize * 4);
    for y in y0..y1 {
        let i = (y as usize * ancho as usize + x0 as usize) * 4;
        v.extend_from_slice(&pixeles[i..i + w as usize * 4]);
    }
    Some((w, h, v))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_indice_sube_lo_ultimo_y_quita_lo_que_se_queda_sin_marcos() {
        let mut i = Indice::de_texto("C:\\a.pdf\n\nC:\\b.png\nC:\\a.pdf\n");
        assert_eq!(
            i.documentos,
            vec![PathBuf::from("C:\\a.pdf"), PathBuf::from("C:\\b.png")]
        );
        assert!(i.apuntar(Path::new("C:\\b.png"), true));
        assert_eq!(i.documentos[0], PathBuf::from("C:\\b.png"));
        // Ya el primero: nada cambia.
        assert!(!i.apuntar(Path::new("C:\\b.png"), true));
        assert!(i.apuntar(Path::new("C:\\a.pdf"), false));
        assert_eq!(i.documentos, vec![PathBuf::from("C:\\b.png")]);
        // Caso negativo: quitar uno que no esta no cambia nada.
        assert!(!i.apuntar(Path::new("C:\\c.pdf"), false));
        assert_eq!(Indice::de_texto(&i.a_texto()), i);
    }

    #[test]
    fn el_recorte_cambia_de_carpeta_si_cambia_el_marco_su_numero_o_el_documento() {
        let c = Path::new("cache");
        let d = Path::new("C:\\plano.pdf");
        let base = carpeta_del_recorte(c, d, 7, 1, 100);
        assert_eq!(base, carpeta_del_recorte(c, d, 7, 1, 100));
        assert_ne!(base, carpeta_del_recorte(c, d, 8, 1, 100));
        assert_ne!(base, carpeta_del_recorte(c, d, 7, 2, 100));
        assert_ne!(base, carpeta_del_recorte(c, d, 7, 1, 101));
        assert!(base.starts_with(carpeta_del_documento(c, d)));
        assert_ne!(
            carpeta_del_documento(c, d),
            carpeta_del_documento(c, Path::new("C:\\otro.pdf"))
        );
    }

    #[test]
    fn recorta_lo_de_dentro_y_nada_si_cae_fuera() {
        // 3 x 2: cada pixel lleva su indice en el rojo.
        let px: Vec<u8> = (0..6u8).flat_map(|i| [i, 0, 0, 255]).collect();
        let (w, h, v) = recortar(3, 2, &px, [1.0, 0.0, 3.0, 2.0]).expect("recorte");
        assert_eq!((w, h), (2, 2));
        assert_eq!(
            v.chunks(4).map(|p| p[0]).collect::<Vec<_>>(),
            vec![1, 2, 4, 5]
        );
        // Al reves y saliendose: se ordena y se acota.
        let (w, h, _) = recortar(3, 2, &px, [9.0, 9.0, 2.0, -4.0]).expect("acotado");
        assert_eq!((w, h), (1, 2));
        assert!(recortar(3, 2, &px, [5.0, 0.0, 8.0, 2.0]).is_none());
        assert!(recortar(3, 2, &px[..8], [0.0, 0.0, 1.0, 1.0]).is_none());
    }
}
