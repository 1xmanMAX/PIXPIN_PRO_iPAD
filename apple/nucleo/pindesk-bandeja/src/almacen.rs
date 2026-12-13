//! **La carpeta de la bandeja** en disco, con solo `std`.
//!
//! ```text
//! <carpeta>/
//!   bandeja.json          el historial (Historial, en JSON)
//!   elementos/<id>/<nombre>   cada copia en su carpeta: al sacarla de la
//!                         bandeja lleva su nombre de verdad, sin numeros
//!   miniaturas/<id>.png   la miniatura, si la tiene (la hace la app)
//! ```
//!
//! El JSON se escribe en un `.tmp` y se cambia de nombre: un corte de luz
//! no lo deja a medias. Si no se entiende, se aparta como
//! `bandeja.json.roto` y se empieza de cero.
//!
//! Copiar algo grande no debe tener la bandeja cerrada para los demas: por
//! eso se hace en dos pasos, [`Almacen::preparar`] (da el id y el destino)
//! y [`Almacen::meter`] (con lo copiado ya en su sitio), y quien llama copia
//! entre medias sin el candado.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::limites::Limites;
use crate::modelo::{Elemento, Historial, Origen, nombre_valido};

pub const JSON: &str = "bandeja.json";
const ELEMENTOS: &str = "elementos";
const MINIATURAS: &str = "miniaturas";

/// Un elemento con su id y su destino, a falta de copiar lo suyo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preparado {
    pub elemento: Elemento,
    /// Donde va la copia (en un enlace, el original: no se copia nada).
    pub destino: PathBuf,
}

#[derive(Debug, Clone)]
pub struct Almacen {
    carpeta: PathBuf,
    pub historial: Historial,
}

impl Almacen {
    /// **Abre la bandeja de `carpeta`** (la crea si hace falta). Lo que no
    /// se entiende se aparta y se empieza vacia.
    pub fn abrir(carpeta: impl Into<PathBuf>) -> Almacen {
        let carpeta = carpeta.into();
        let ruta = carpeta.join(JSON);
        let historial = match fs::read_to_string(&ruta) {
            Ok(texto) => Historial::de_json(&texto).unwrap_or_else(|| {
                let _ = fs::rename(&ruta, carpeta.join(format!("{JSON}.roto")));
                Historial::default()
            }),
            Err(_) => Historial::default(),
        };
        Almacen { carpeta, historial }
    }

    pub fn carpeta(&self) -> &Path {
        &self.carpeta
    }

    /// Escribe el historial (en un `.tmp` y cambiando el nombre).
    pub fn guardar(&self) -> io::Result<()> {
        // Temporal bajado y renombrado (`pindesk_sistema::duradero`).
        pindesk_sistema::duradero::escribir(
            &self.carpeta.join(JSON),
            self.historial.a_json().as_bytes(),
        )
    }

    fn carpeta_de(&self, id: u64) -> PathBuf {
        self.carpeta.join(ELEMENTOS).join(id.to_string())
    }

    /// **Donde esta lo de un elemento**: su copia o, si es un enlace, el
    /// original; de un grupo, su carpeta (con todas sus piezas dentro).
    pub fn ruta(&self, e: &Elemento) -> PathBuf {
        if e.es_grupo() {
            return self.carpeta_de(e.id);
        }
        match (&e.desde, e.enlace) {
            (Some(d), true) => PathBuf::from(d),
            _ => self.carpeta_de(e.id).join(&e.nombre),
        }
    }

    /// **Lo que se suelta o se copia de un elemento**: sus piezas, si es un
    /// grupo; si no, lo suyo.
    pub fn rutas(&self, e: &Elemento) -> Vec<PathBuf> {
        if e.es_grupo() {
            let dir = self.carpeta_de(e.id);
            e.piezas.iter().map(|p| dir.join(p)).collect()
        } else {
            vec![self.ruta(e)]
        }
    }

    pub fn ruta_miniatura(&self, id: u64) -> PathBuf {
        self.carpeta.join(MINIATURAS).join(format!("{id}.png"))
    }

    /// La miniatura de la pieza `k` de un grupo (`miniaturas/<id>-<k>.png`;
    /// la de la primera es la del elemento).
    pub fn ruta_miniatura_pieza(&self, id: u64, k: usize) -> PathBuf {
        if k == 0 {
            return self.ruta_miniatura(id);
        }
        self.carpeta.join(MINIATURAS).join(format!("{id}-{k}.png"))
    }

    /// Si existe lo suyo (una copia borrada a mano, un enlace cuyo original
    /// se movio).
    pub fn existe(&self, e: &Elemento) -> bool {
        self.ruta(e).exists()
    }

    /// El elemento cuya copia es `ruta` (algo sacado de la bandeja y
    /// soltado otra vez encima).
    pub fn de_la_bandeja(&self, ruta: &Path) -> Option<u64> {
        let dentro = ruta.strip_prefix(self.carpeta.join(ELEMENTOS)).ok()?;
        let id: u64 = dentro
            .components()
            .next()?
            .as_os_str()
            .to_str()?
            .parse()
            .ok()?;
        self.historial.get(id).map(|e| e.id)
    }

    /// **Si `ruta` ya esta guardada**: una copia de la bandeja, o la misma
    /// ruta con el mismo peso. Guardarla otra vez solo la sube arriba.
    ///
    /// Y **el duplicado** (13-dic-2026): un fichero con el mismo nombre y el
    /// mismo peso que uno que ya esta (venga de donde venga) no entra otra
    /// vez; se omite y el que ya estaba sube arriba.
    pub fn ya_esta(&self, ruta: &Path) -> Option<u64> {
        let vivo = |id: &u64| self.historial.get(*id).is_some_and(|e| self.existe(e));
        let bytes = peso(ruta);
        self.de_la_bandeja(ruta)
            .or_else(|| {
                self.historial
                    .de_la_ruta(&ruta.to_string_lossy(), bytes)
                    .filter(vivo)
            })
            .or_else(|| {
                if ruta.is_dir() {
                    return None;
                }
                let nombre = ruta.file_name()?.to_string_lossy().into_owned();
                self.historial
                    .mismo_nombre_y_peso(&nombre, bytes)
                    .filter(vivo)
            })
    }

    /// **Da id y destino** a algo que va a entrar. Con `enlace`, el destino
    /// es el mismo `desde` (no se copia); si no, `elementos/<id>/<nombre>`
    /// (la carpeta ya creada).
    pub fn preparar(
        &mut self,
        nombre: &str,
        origen: Origen,
        desde: Option<&Path>,
        enlace: bool,
        ahora_ms: u64,
    ) -> io::Result<Preparado> {
        let id = self.historial.nuevo_id();
        let nombre = nombre_valido(nombre);
        let enlace = enlace && desde.is_some();
        let destino = match desde {
            Some(d) if enlace => d.to_path_buf(),
            _ => {
                let dir = self.carpeta_de(id);
                fs::create_dir_all(&dir)?;
                dir.join(&nombre)
            }
        };
        Ok(Preparado {
            elemento: Elemento {
                id,
                nombre,
                origen,
                desde: desde.map(|d| d.to_string_lossy().into_owned()),
                enlace,
                creado_ms: ahora_ms,
                usado_ms: ahora_ms,
                ..Elemento::default()
            },
            destino,
        })
    }

    /// Mete lo preparado, ya copiado (con su peso). Un enlace no pesa.
    pub fn meter(&mut self, mut e: Elemento) {
        if e.enlace {
            e.bytes = 0;
        }
        self.historial.meter(e);
    }

    /// Si lo de `ruta` se guarda como enlace (una carpeta, o mas grande de
    /// lo que se copia).
    pub fn va_como_enlace(ruta: &Path, l: &Limites) -> bool {
        ruta.is_dir() || peso(ruta) > l.copia_maxima
    }

    /// **Guarda un fichero o una carpeta** de una vez (preparar, copiar y
    /// meter, con el candado puesto todo el rato: para lo pequeno y las
    /// pruebas). Devuelve su id; si ya estaba, lo sube arriba.
    pub fn anadir_fichero(
        &mut self,
        ruta: &Path,
        origen: Origen,
        ahora_ms: u64,
        l: &Limites,
    ) -> io::Result<u64> {
        if let Some(id) = self.ya_esta(ruta) {
            self.historial.tocar(id, ahora_ms);
            return Ok(id);
        }
        if !ruta.exists() {
            return Err(io::Error::new(io::ErrorKind::NotFound, "no existe"));
        }
        let nombre = ruta
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let enlace = Self::va_como_enlace(ruta, l);
        let p = self.preparar(&nombre, origen, Some(ruta), enlace, ahora_ms)?;
        let mut e = p.elemento;
        if !e.enlace {
            match copiar(ruta, &p.destino) {
                Ok(n) => e.bytes = n,
                Err(err) => {
                    let _ = fs::remove_dir_all(self.carpeta_de(e.id));
                    return Err(err);
                }
            }
        }
        let id = e.id;
        self.meter(e);
        Ok(id)
    }

    /// **Guarda unos bytes** como fichero `nombre` (una captura, un texto
    /// soltado). Devuelve su id.
    pub fn anadir_bytes(
        &mut self,
        nombre: &str,
        bytes: &[u8],
        origen: Origen,
        ahora_ms: u64,
    ) -> io::Result<u64> {
        let p = self.preparar(nombre, origen, None, false, ahora_ms)?;
        if let Err(err) = fs::write(&p.destino, bytes) {
            let _ = fs::remove_dir_all(self.carpeta_de(p.elemento.id));
            return Err(err);
        }
        let mut e = p.elemento;
        e.bytes = bytes.len() as u64;
        let id = e.id;
        self.meter(e);
        Ok(id)
    }

    /// **Guarda unos bytes sin repetirlos** (un texto o una imagen copiados,
    /// que no traen ruta): si ya hay uno con la misma `huella` (y su copia
    /// sigue ahi), solo se sube arriba. Devuelve su id y si es nuevo.
    pub fn anadir_unico(
        &mut self,
        nombre: &str,
        bytes: &[u8],
        huella: u64,
        origen: Origen,
        ahora_ms: u64,
    ) -> io::Result<(u64, bool)> {
        let ya = self
            .historial
            .de_la_huella(huella)
            .filter(|id| self.historial.get(*id).is_some_and(|e| self.existe(e)));
        if let Some(id) = ya {
            self.historial.tocar(id, ahora_ms);
            return Ok((id, false));
        }
        let id = self.anadir_bytes(nombre, bytes, origen, ahora_ms)?;
        if let Some(e) = self.historial.get_mut(id) {
            e.huella = Some(huella);
        }
        Ok((id, true))
    }

    /// **Guarda un texto** como `nombre` (un `.txt`), con su extracto para la
    /// fila y sin repetirlo. Devuelve su id y si es nuevo.
    pub fn anadir_texto(
        &mut self,
        nombre: &str,
        texto: &str,
        origen: Origen,
        ahora_ms: u64,
    ) -> io::Result<(u64, bool)> {
        let bytes = texto.as_bytes();
        let r = self.anadir_unico(
            nombre,
            bytes,
            crate::modelo::huella(bytes),
            origen,
            ahora_ms,
        )?;
        if let Some(e) = self.historial.get_mut(r.0) {
            e.extracto = Some(crate::modelo::extracto(texto, 120));
        }
        Ok(r)
    }

    /// **Suma una pieza a una tanda** (la pila de capturas fundida con la
    /// bandeja): escribe `bytes` como `nombre` en la carpeta del elemento
    /// `id` (que no puede ser un enlace) y lo sube arriba. El primero se
    /// vuelve grupo con la segunda pieza. Devuelve el numero de la pieza.
    pub fn anadir_a_grupo(
        &mut self,
        id: u64,
        nombre: &str,
        bytes: &[u8],
        ahora_ms: u64,
    ) -> io::Result<usize> {
        let dir = self.carpeta_de(id);
        let Some(e) = self.historial.get(id) else {
            return Err(io::Error::new(io::ErrorKind::NotFound, "no esta"));
        };
        if e.enlace {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "es un enlace"));
        }
        let mut piezas = if e.piezas.is_empty() {
            vec![e.nombre.clone()]
        } else {
            e.piezas.clone()
        };
        // Un nombre que no pise a otra pieza.
        let base = nombre_valido(nombre);
        let mut nombre = base.clone();
        let mut n = 2;
        while piezas.iter().any(|p| p.eq_ignore_ascii_case(&nombre)) {
            nombre = match base.rsplit_once('.') {
                Some((b, x)) => format!("{b} ({n}).{x}"),
                None => format!("{base} ({n})"),
            };
            n += 1;
        }
        fs::create_dir_all(&dir)?;
        fs::write(dir.join(&nombre), bytes)?;
        piezas.push(nombre);
        let k = piezas.len() - 1;
        if let Some(e) = self.historial.get_mut(id) {
            e.piezas = piezas;
            e.bytes += bytes.len() as u64;
            e.usado_ms = e.usado_ms.max(ahora_ms);
            e.huella = None;
        }
        Ok(k)
    }

    /// **Saca la pieza `k` de un grupo** (borra su fichero y su miniatura).
    /// Con una sola que quede, vuelve a ser un elemento corriente.
    pub fn quitar_pieza(&mut self, id: u64, k: usize) -> bool {
        let dir = self.carpeta_de(id);
        let Some(e) = self.historial.get(id) else {
            return false;
        };
        if !e.es_grupo() || k >= e.piezas.len() {
            return false;
        }
        let mut piezas = e.piezas.clone();
        let fuera = piezas.remove(k);
        let peso_fuera = fs::metadata(dir.join(&fuera)).map(|m| m.len()).unwrap_or(0);
        let _ = fs::remove_file(dir.join(&fuera));
        // Las miniaturas van por numero: se rehacen los nombres de las que
        // siguen (la de la 0 es la del elemento).
        let viejas: Vec<PathBuf> = (0..=piezas.len())
            .map(|j| self.ruta_miniatura_pieza(id, j))
            .collect();
        let _ = fs::remove_file(&viejas[k]);
        for j in k + 1..viejas.len() {
            let _ = fs::rename(&viejas[j], &viejas[j - 1]);
        }
        if let Some(e) = self.historial.get_mut(id) {
            e.bytes = e.bytes.saturating_sub(peso_fuera);
            if piezas.len() == 1 {
                e.nombre = piezas.remove(0);
            } else {
                e.nombre = piezas[0].clone();
                e.piezas = piezas;
                return true;
            }
            e.piezas.clear();
        }
        true
    }

    /// Apunta que el elemento tiene miniatura.
    pub fn con_miniatura(&mut self, id: u64) {
        if let Some(e) = self.historial.get_mut(id) {
            e.miniatura = true;
        }
    }

    /// **Quita un elemento** y borra su copia y su miniatura (de un enlace,
    /// el original no se toca nunca).
    pub fn quitar(&mut self, id: u64) -> bool {
        let Some(e) = self.historial.quitar(id) else {
            return false;
        };
        self.borrar_lo_de(&e);
        true
    }

    fn borrar_lo_de(&self, e: &Elemento) {
        let _ = fs::remove_dir_all(self.carpeta_de(e.id));
        for k in 0..e.piezas.len().max(1) {
            let _ = fs::remove_file(self.ruta_miniatura_pieza(e.id, k));
        }
    }

    pub fn fijar(&mut self, id: u64, si: bool) -> bool {
        self.historial.fijar(id, si)
    }

    /// **Vacia el historial**: se va todo lo que no esta fijado. Devuelve
    /// cuantos se fueron.
    pub fn vaciar(&mut self) -> usize {
        let fuera: Vec<u64> = self
            .historial
            .elementos
            .iter()
            .filter(|e| !e.fijado)
            .map(|e| e.id)
            .collect();
        for id in &fuera {
            self.quitar(*id);
        }
        fuera.len()
    }

    /// **La limpieza**: lo que se paso de los limites y las copias que ya
    /// no estan (borradas a mano). Devuelve cuantos se fueron.
    pub fn limpiar(&mut self, ahora_ms: u64, l: &Limites) -> usize {
        let mut fuera = l.a_limpiar(&self.historial, ahora_ms);
        fuera.extend(
            self.historial
                .elementos
                .iter()
                .filter(|e| !e.enlace && !self.existe(e))
                .map(|e| e.id),
        );
        fuera.sort_unstable();
        fuera.dedup();
        for id in &fuera {
            self.quitar(*id);
        }
        fuera.len()
    }

    /// **Barre lo huerfano**: carpetas de `elementos/` y miniaturas que el
    /// historial ya no nombra (un cierre a medio guardar). Solo al abrir: a
    /// mitad de una copia, lo preparado aun no esta en el historial.
    pub fn barrer(&self) -> usize {
        let mut n = 0;
        let vivo = |nombre: &str| {
            let n = nombre.trim_end_matches(".png");
            // `<id>.png` o, de una pieza de un grupo, `<id>-<k>.png`.
            n.split('-')
                .next()
                .unwrap_or(n)
                .parse::<u64>()
                .is_ok_and(|id| self.historial.get(id).is_some())
        };
        for sub in [ELEMENTOS, MINIATURAS] {
            let Ok(dir) = fs::read_dir(self.carpeta.join(sub)) else {
                continue;
            };
            for f in dir.flatten() {
                let nombre = f.file_name().to_string_lossy().into_owned();
                if vivo(&nombre) {
                    continue;
                }
                let p = f.path();
                let ok = if p.is_dir() {
                    fs::remove_dir_all(&p)
                } else {
                    fs::remove_file(&p)
                };
                if ok.is_ok() {
                    n += 1;
                }
            }
        }
        n
    }
}

/// Lo que pesa un fichero o, una carpeta, todo lo de dentro.
pub fn peso(ruta: &Path) -> u64 {
    match fs::symlink_metadata(ruta) {
        Ok(m) if m.is_dir() => fs::read_dir(ruta)
            .map(|d| d.flatten().map(|f| peso(&f.path())).sum())
            .unwrap_or(0),
        Ok(m) => m.len(),
        Err(_) => 0,
    }
}

/// **Copia** un fichero o una carpeta entera a `destino`. Devuelve lo
/// copiado.
pub fn copiar(origen: &Path, destino: &Path) -> io::Result<u64> {
    if origen.is_dir() {
        fs::create_dir_all(destino)?;
        let mut n = 0;
        for f in fs::read_dir(origen)? {
            let f = f?;
            n += copiar(&f.path(), &destino.join(f.file_name()))?;
        }
        Ok(n)
    } else {
        fs::copy(origen, destino)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn carpeta(nombre: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("pindesk-bandeja-{nombre}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn guardar_un_fichero_lo_copia_con_su_nombre_y_sobrevive_al_reabrir() {
        let d = carpeta("copia");
        let original = d.join("Plano A-01.png");
        fs::write(&original, b"png de prueba").unwrap();
        let l = Limites::default();
        let mut a = Almacen::abrir(d.join("bandeja"));
        let id = a
            .anadir_fichero(&original, Origen::Soltado, 1000, &l)
            .unwrap();
        let e = a.historial.get(id).unwrap().clone();
        let copia = a.ruta(&e);
        assert!(copia.ends_with("Plano A-01.png"), "{copia:?}");
        assert_eq!(fs::read(&copia).unwrap(), b"png de prueba");
        assert_eq!(e.bytes, 13);
        a.guardar().unwrap();
        // Al reabrir sigue ahi.
        let b = Almacen::abrir(d.join("bandeja"));
        assert_eq!(b.historial.get(id), Some(&e));
        // Guardar lo mismo otra vez (o su copia) no lo duplica: lo sube.
        let mut b = b;
        assert_eq!(
            b.anadir_fichero(&original, Origen::Exportado, 2000, &l)
                .unwrap(),
            id
        );
        assert_eq!(
            b.anadir_fichero(&copia, Origen::Soltado, 3000, &l).unwrap(),
            id
        );
        assert_eq!(b.historial.elementos.len(), 1);
        assert_eq!(b.historial.get(id).unwrap().usado_ms, 3000);
        // Caso negativo: lo que no existe no entra.
        assert!(
            b.anadir_fichero(&d.join("no-esta.png"), Origen::Soltado, 1, &l)
                .is_err()
        );
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn lo_grande_y_las_carpetas_van_como_enlace_y_quitarlas_no_borra_el_original() {
        let d = carpeta("enlace");
        let grande = d.join("video.mp4");
        fs::write(&grande, vec![0u8; 64]).unwrap();
        let obra = d.join("Obra");
        fs::create_dir_all(&obra).unwrap();
        fs::write(obra.join("a.txt"), b"a").unwrap();
        let l = Limites {
            copia_maxima: 10,
            ..Limites::default()
        };
        let mut a = Almacen::abrir(d.join("bandeja"));
        let v = a.anadir_fichero(&grande, Origen::Soltado, 1, &l).unwrap();
        let c = a.anadir_fichero(&obra, Origen::Soltado, 2, &l).unwrap();
        let ev = a.historial.get(v).unwrap().clone();
        assert!(ev.enlace && ev.bytes == 0);
        assert_eq!(a.ruta(&ev), grande);
        assert_eq!(
            a.historial.get(c).unwrap().tipo(),
            crate::modelo::Tipo::Carpeta
        );
        assert!(a.quitar(v) && a.quitar(c));
        // Caso negativo: el original de un enlace nunca se borra.
        assert!(grande.exists() && obra.join("a.txt").exists());
        assert!(!a.quitar(v), "quitar dos veces no hace nada");
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn vaciar_y_limpiar_respetan_lo_fijado_y_borran_las_copias() {
        let d = carpeta("vaciar");
        let mut a = Almacen::abrir(d.join("bandeja"));
        let uno = a
            .anadir_bytes("uno.txt", b"1", Origen::Soltado, 10)
            .unwrap();
        let dos = a
            .anadir_bytes("dos.txt", b"2", Origen::Captura, 20)
            .unwrap();
        let tres = a
            .anadir_bytes("tres.txt", b"3", Origen::Soltado, 30)
            .unwrap();
        assert!(a.fijar(dos, true));
        let ruta_uno = a.ruta(a.historial.get(uno).unwrap());
        assert!(ruta_uno.exists());
        // Limpiar con dias de sobra pero un solo hueco: se va el mas viejo.
        let l = Limites {
            elementos: 1,
            ..Limites::default()
        };
        assert_eq!(a.limpiar(40, &l), 1);
        assert!(a.historial.get(uno).is_none() && !ruta_uno.exists());
        // Una copia borrada a mano se va del historial al limpiar.
        fs::remove_file(a.ruta(a.historial.get(tres).unwrap())).unwrap();
        assert_eq!(a.limpiar(40, &Limites::default()), 1);
        let cuatro = a
            .anadir_bytes("cuatro.txt", b"4", Origen::Soltado, 50)
            .unwrap();
        assert_eq!(a.vaciar(), 1);
        assert!(a.historial.get(cuatro).is_none());
        // Caso negativo: lo fijado sigue ahi tras limpiar y vaciar.
        assert!(a.historial.get(dos).is_some());
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn un_duplicado_por_nombre_y_peso_no_entra_dos_veces() {
        let d = carpeta("duplicado");
        let a1 = d.join("uno").join("Informe.pdf");
        let a2 = d.join("dos").join("informe.PDF");
        let a3 = d.join("tres").join("Informe.pdf");
        for (r, b) in [(&a1, &b"12345"[..]), (&a2, b"54321"), (&a3, b"123456")] {
            fs::create_dir_all(r.parent().unwrap()).unwrap();
            fs::write(r, b).unwrap();
        }
        let l = Limites::default();
        let mut a = Almacen::abrir(d.join("bandeja"));
        let id = a.anadir_fichero(&a1, Origen::Soltado, 1, &l).unwrap();
        // Otro sitio, mismo nombre y mismo peso: se omite y sube el que esta.
        assert_eq!(a.anadir_fichero(&a2, Origen::Copiado, 5, &l).unwrap(), id);
        assert_eq!(a.historial.elementos.len(), 1);
        assert_eq!(a.historial.get(id).unwrap().usado_ms, 5);
        // Caso negativo: el mismo nombre con otro peso si entra.
        let otro = a.anadir_fichero(&a3, Origen::Soltado, 6, &l).unwrap();
        assert_ne!(otro, id);
        assert_eq!(a.historial.elementos.len(), 2);
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn un_texto_o_una_imagen_copiados_otra_vez_solo_suben() {
        let d = carpeta("unico");
        let mut a = Almacen::abrir(d.join("bandeja"));
        let (id, nuevo) = a
            .anadir_texto("Texto.txt", "Losa de 20 cm\n", Origen::Copiado, 1)
            .unwrap();
        assert!(nuevo);
        let e = a.historial.get(id).unwrap().clone();
        assert_eq!(e.extracto.as_deref(), Some("Losa de 20 cm"));
        assert_eq!(fs::read_to_string(a.ruta(&e)).unwrap(), "Losa de 20 cm\n");
        let (otra_vez, nuevo) = a
            .anadir_texto("Texto 2.txt", "Losa de 20 cm\n", Origen::Copiado, 9)
            .unwrap();
        assert_eq!((otra_vez, nuevo), (id, false));
        assert_eq!(a.historial.get(id).unwrap().usado_ms, 9);
        // Caso negativo: un texto distinto entra aparte.
        let (otro, nuevo) = a
            .anadir_texto("T.txt", "otro", Origen::Copiado, 10)
            .unwrap();
        assert!(nuevo && otro != id);
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn una_tanda_junta_sus_capturas_en_un_elemento_y_se_deshace() {
        let d = carpeta("grupo");
        let mut a = Almacen::abrir(d.join("bandeja"));
        let id = a
            .anadir_bytes("Captura.png", b"uno", Origen::Captura, 1)
            .unwrap();
        assert_eq!(a.anadir_a_grupo(id, "Captura.png", b"dos!", 2).unwrap(), 1);
        assert_eq!(a.anadir_a_grupo(id, "Otra.png", b"tres", 3).unwrap(), 2);
        let e = a.historial.get(id).unwrap().clone();
        assert!(e.es_grupo());
        assert_eq!(e.piezas, vec!["Captura.png", "Captura (2).png", "Otra.png"]);
        assert_eq!(e.bytes, 11);
        assert_eq!(e.usado_ms, 3);
        let rutas = a.rutas(&e);
        assert_eq!(rutas.len(), 3);
        assert!(rutas.iter().all(|r| r.exists()));
        assert!(a.existe(&e), "la carpeta del grupo existe");
        a.guardar().unwrap();
        assert_eq!(
            Almacen::abrir(d.join("bandeja")).historial.get(id),
            Some(&e)
        );
        // Sacar piezas: con una sola vuelve a ser un elemento corriente.
        assert!(a.quitar_pieza(id, 1));
        assert!(!rutas[1].exists());
        assert!(a.quitar_pieza(id, 0));
        let e = a.historial.get(id).unwrap().clone();
        assert!(!e.es_grupo() && e.piezas.is_empty());
        assert_eq!(e.nombre, "Otra.png");
        assert_eq!(a.rutas(&e), vec![rutas[2].clone()]);
        // Caso negativo: un elemento corriente no tiene piezas que quitar.
        assert!(!a.quitar_pieza(id, 0));
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn un_json_roto_se_aparta_y_lo_huerfano_se_barre() {
        let d = carpeta("roto");
        let b = d.join("bandeja");
        fs::create_dir_all(b.join("elementos").join("99")).unwrap();
        fs::create_dir_all(b.join("miniaturas")).unwrap();
        fs::write(b.join("miniaturas").join("99.png"), b"x").unwrap();
        fs::write(b.join(JSON), "{ roto").unwrap();
        let mut a = Almacen::abrir(&b);
        assert!(a.historial.elementos.is_empty());
        assert!(b.join("bandeja.json.roto").exists());
        let id = a
            .anadir_bytes("vivo.txt", b"v", Origen::Soltado, 1)
            .unwrap();
        assert_eq!(a.barrer(), 2, "la carpeta 99 y su miniatura");
        // Caso negativo: lo que el historial nombra no se barre.
        assert!(a.ruta(a.historial.get(id).unwrap()).exists());
        let _ = fs::remove_dir_all(d);
    }
}
