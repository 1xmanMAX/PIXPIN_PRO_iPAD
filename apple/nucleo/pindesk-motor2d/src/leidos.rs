//! **Los ultimos lienzos leidos, por fichero y sello** (Android 0.283,
//! `ExcalidrawStore.leidas`; el usuario en el P40: «abrir el lienzo tarda
//! unos 5 segundos»).
//!
//! Leer un lienzo grande es pasar por `serde_json` decenas de megas: el
//! cuaderno de 20 hojas y 5 000 trazos de la prueba del movil son 22 MB de
//! JSON y unos 145 ms aqui (`tests/apertura_del_lienzo.rs`). Un
//! [`Lienzo`] leido no cambia (quien lo edita trabaja sobre su escena y
//! escribe uno nuevo), asi que el mismo sirve a quien vuelva a pedir ese
//! fichero **mientras el fichero no cambie**: su sello es la fecha y el
//! tamano, como en el movil. Cualquier escritura (guardar al cerrar, la
//! sincronizacion, el asistente) cambia el sello y se vuelve a leer.
//!
//! Se comparte por `Arc`: clonar el lienzo grande cuesta la mitad que
//! leerlo (73 ms), y devolver una copia se comeria lo ganado.
//!
//! **Acotado por peso**, como el movil: los puntos de los trazos, que es lo
//! que ocupa (cada punto va tambien en el JSON original del elemento, para
//! devolverlo intacto). Hasta [`PUNTOS_MAXIMOS`] entre todos y
//! [`LIENZOS_MAXIMOS`] lienzos; uno solo mas pesado que todo el tope no se
//! recuerda (echaria a todos los demas).
//!
//! No cambia el formato ni escribe nada: es memoria del proceso. Si se
//! vacia, solo se pierde la prisa.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use crate::elemento::Figura;
use crate::excalidraw::{self, Entrada, ErrorExcalidraw, Lienzo};

/// Lo que se deja pesar a los recordados, en puntos de trazo: los del
/// movil (unos 24 MB alli; aqui, con el JSON original, algo mas).
pub const PUNTOS_MAXIMOS: u64 = 600_000;
/// Cuantos lienzos como mucho.
pub const LIENZOS_MAXIMOS: usize = 4;

/// La fecha y el tamano del fichero: si cambia cualquiera, es otro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sello {
    pub modificado: Option<SystemTime>,
    pub largo: u64,
}

/// El sello de `ruta` ahora, sin leerla. `None` si no esta.
pub fn sello_de(ruta: &Path) -> Option<Sello> {
    let m = std::fs::metadata(ruta).ok().filter(|m| m.is_file())?;
    Some(Sello {
        modificado: m.modified().ok(),
        largo: m.len(),
    })
}

/// Por que no se pudo leer.
#[derive(Debug, thiserror::Error)]
pub enum Fallo {
    #[error("no se pudo leer el fichero: {0}")]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Formato(#[from] ErrorExcalidraw),
}

struct Recordado {
    ruta: PathBuf,
    sello: Sello,
    lienzo: Arc<Lienzo>,
    peso: u64,
}

/// Los recordados, el mas reciente al final.
#[derive(Default)]
pub struct Leidos {
    lista: Vec<Recordado>,
    peso: u64,
    aciertos: u64,
}

/// Lo que pesa un lienzo: uno por entrada mas los puntos de sus trazos.
pub fn peso_de(lienzo: &Lienzo) -> u64 {
    lienzo
        .entradas
        .iter()
        .map(|e| match e {
            Entrada::Nuestro { elemento, .. } => {
                1 + match &elemento.figura {
                    Figura::Lapiz { puntos, .. }
                    | Figura::Resaltador { puntos }
                    | Figura::Linea { puntos }
                    | Figura::Flecha { puntos, .. }
                    | Figura::Cota { puntos } => puntos.len() as u64,
                    _ => 0,
                }
            }
            // Lo ajeno no se mira por dentro: cuenta como uno.
            Entrada::Ajeno(_) => 1,
        })
        .sum()
}

impl Leidos {
    /// El lienzo de `ruta` si se recuerda con este mismo `sello`.
    pub fn buscar(&mut self, ruta: &Path, sello: Sello) -> Option<Arc<Lienzo>> {
        let i = self.lista.iter().position(|r| r.ruta == ruta)?;
        if self.lista[i].sello != sello {
            // Cambio el fichero: lo de antes ya no vale para nada.
            let r = self.lista.remove(i);
            self.peso -= r.peso;
            return None;
        }
        // Al final: el mas reciente es el ultimo en irse.
        let r = self.lista.remove(i);
        let lienzo = r.lienzo.clone();
        self.lista.push(r);
        self.aciertos += 1;
        Some(lienzo)
    }

    /// Recuerda `lienzo` como lo leido de `ruta` con `sello`. Echa a los mas
    /// viejos si se pasa del tope.
    pub fn recordar(&mut self, ruta: &Path, sello: Sello, lienzo: Arc<Lienzo>) {
        self.olvidar(ruta);
        let peso = peso_de(&lienzo);
        if peso > PUNTOS_MAXIMOS {
            return;
        }
        self.lista.push(Recordado {
            ruta: ruta.to_path_buf(),
            sello,
            lienzo,
            peso,
        });
        self.peso += peso;
        while self.peso > PUNTOS_MAXIMOS || self.lista.len() > LIENZOS_MAXIMOS {
            let viejo = self.lista.remove(0);
            self.peso -= viejo.peso;
        }
    }

    pub fn olvidar(&mut self, ruta: &Path) {
        if let Some(i) = self.lista.iter().position(|r| r.ruta == ruta) {
            let r = self.lista.remove(i);
            self.peso -= r.peso;
        }
    }

    pub fn vaciar(&mut self) {
        self.lista.clear();
        self.peso = 0;
    }

    pub fn cuantos(&self) -> usize {
        self.lista.len()
    }

    pub fn peso(&self) -> u64 {
        self.peso
    }

    /// Cuantas veces se sirvio uno recordado (para el registro y las pruebas).
    pub fn aciertos(&self) -> u64 {
        self.aciertos
    }
}

static LEIDOS: Mutex<Option<Leidos>> = Mutex::new(None);

fn con<R>(f: impl FnOnce(&mut Leidos) -> R) -> R {
    let mut g = LEIDOS.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(Leidos::default))
}

/// **Lee el lienzo de `ruta`**, o lo da ya leido si el fichero no cambio
/// desde la ultima vez. Lee exactamente como antes (`read_to_string` y
/// [`excalidraw::leer`]): lo recordado es lo que saldria de leerlo.
///
/// El sello se toma **antes** de leer: si el fichero cambia mientras se lee,
/// lo recordado lleva el sello viejo y la siguiente vez no vale.
pub fn leer(ruta: &Path) -> Result<Arc<Lienzo>, Fallo> {
    let sello = sello_de(ruta);
    if let Some(s) = sello
        && let Some(l) = con(|c| c.buscar(ruta, s))
    {
        return Ok(l);
    }
    let texto = std::fs::read_to_string(ruta)?;
    let lienzo = Arc::new(excalidraw::leer(&texto)?);
    if let Some(s) = sello {
        con(|c| c.recordar(ruta, s, lienzo.clone()));
    }
    Ok(lienzo)
}

/// El de `ruta`, si ya esta leido y el fichero no ha cambiado (sin leerlo).
pub fn ya_leido(ruta: &Path) -> Option<Arc<Lienzo>> {
    let s = sello_de(ruta)?;
    con(|c| c.buscar(ruta, s))
}

/// Olvida lo leido de `ruta` (quien lo escribe por otro camino y quiere
/// asegurarse de que no se sirve lo de antes; el sello ya lo cubriria).
pub fn olvidar(ruta: &Path) {
    con(|c| c.olvidar(ruta));
}

/// Fuera todo (poca memoria).
pub fn vaciar() {
    con(Leidos::vaciar);
}

/// Cuantas veces se sirvio un lienzo ya leido en este proceso.
pub fn aciertos() -> u64 {
    con(|c| c.aciertos())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn dir(etiqueta: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("pindesk-leidos-{etiqueta}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn trazo(id: &str, puntos: usize) -> String {
        let p: Vec<String> = (0..puntos).map(|i| format!("[{i},{i}]")).collect();
        format!(
            r#"{{"id":"{id}","type":"freedraw","x":0,"y":0,"width":1,"height":1,"seed":1,"points":[{}]}}"#,
            p.join(",")
        )
    }

    fn documento(trazos: &[String]) -> String {
        format!(
            r#"{{"type":"excalidraw","version":2,"elements":[{}],"files":{{}}}}"#,
            trazos.join(",")
        )
    }

    fn sello(n: u64) -> Sello {
        Sello {
            modificado: None,
            largo: n,
        }
    }

    fn lienzo(puntos: usize) -> Arc<Lienzo> {
        Arc::new(excalidraw::leer(&documento(&[trazo("a", puntos)])).unwrap())
    }

    #[test]
    fn lo_recordado_sale_igual_que_leido_y_es_el_mismo() {
        let d = dir("igual");
        let ruta = d.join("hoja.excalidraw");
        let texto = documento(&[trazo("a", 5), trazo("b", 3)]);
        std::fs::write(&ruta, &texto).unwrap();
        let primera = leer(&ruta).unwrap();
        let segunda = leer(&ruta).unwrap();
        assert!(Arc::ptr_eq(&primera, &segunda), "la segunda no se lee");
        let de_nuevo = excalidraw::leer(&texto).unwrap();
        assert_eq!(
            excalidraw::escribir(&segunda),
            excalidraw::escribir(&de_nuevo)
        );
        assert!(ya_leido(&ruta).is_some());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn si_el_fichero_cambia_se_vuelve_a_leer() {
        let d = dir("cambia");
        let ruta = d.join("hoja.excalidraw");
        std::fs::write(&ruta, documento(&[trazo("a", 5)])).unwrap();
        let antes = leer(&ruta).unwrap();
        // Otro tamano: aunque la fecha no cambiara (sistemas de ficheros
        // con poca resolucion), el sello si.
        std::fs::write(&ruta, documento(&[trazo("a", 5), trazo("b", 9)])).unwrap();
        assert!(ya_leido(&ruta).is_none());
        let despues = leer(&ruta).unwrap();
        assert!(!Arc::ptr_eq(&antes, &despues));
        assert_eq!(despues.entradas.len(), 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn un_fichero_roto_o_que_no_esta_es_un_error_y_no_se_recuerda() {
        let d = dir("roto");
        let ruta = d.join("hoja.excalidraw");
        assert!(matches!(leer(&ruta), Err(Fallo::Io(_))));
        std::fs::write(&ruta, "{no es json").unwrap();
        assert!(matches!(leer(&ruta), Err(Fallo::Formato(_))));
        assert!(ya_leido(&ruta).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn el_peso_echa_a_los_mas_viejos_y_el_que_no_cabe_no_entra() {
        let mut c = Leidos::default();
        let medio = (PUNTOS_MAXIMOS / 2) as usize;
        c.recordar(Path::new("a"), sello(1), lienzo(medio));
        c.recordar(Path::new("b"), sello(1), lienzo(medio - 10));
        assert_eq!(c.cuantos(), 2);
        // Usar «a» la hace la mas reciente: se va «b».
        assert!(c.buscar(Path::new("a"), sello(1)).is_some());
        c.recordar(Path::new("c"), sello(1), lienzo(100));
        assert!(c.buscar(Path::new("b"), sello(1)).is_none());
        assert!(c.buscar(Path::new("a"), sello(1)).is_some());
        assert!(c.peso() <= PUNTOS_MAXIMOS);
        // Uno mas pesado que todo el tope no echa a nadie.
        c.recordar(
            Path::new("d"),
            sello(1),
            lienzo(PUNTOS_MAXIMOS as usize + 1),
        );
        assert!(c.buscar(Path::new("d"), sello(1)).is_none());
        assert!(c.buscar(Path::new("c"), sello(1)).is_some());
    }

    #[test]
    fn no_pasan_de_cuatro_y_otro_sello_lo_olvida() {
        let mut c = Leidos::default();
        for i in 0..6 {
            c.recordar(Path::new(&format!("{i}")), sello(1), lienzo(2));
        }
        assert_eq!(c.cuantos(), LIENZOS_MAXIMOS);
        assert!(c.buscar(Path::new("0"), sello(1)).is_none());
        assert!(c.buscar(Path::new("5"), sello(2)).is_none());
        assert!(c.buscar(Path::new("5"), sello(1)).is_none(), "ya se olvido");
        assert_eq!(c.cuantos(), LIENZOS_MAXIMOS - 1);
        c.vaciar();
        assert_eq!((c.cuantos(), c.peso()), (0, 0));
    }
}
