//! Una particion leida entera: los registros de cada elemento agrupados por
//! id (cabecera, cuerpo y grafico) y leidos con el esquema.
//!
//! Se lee de a una particion (streaming): quien llama decide que guarda de
//! cada elemento y la particion se suelta al terminar.

use super::cadena::{self, Caminante, Clase, Reglas, Tramo};
use super::objeto::{Fallo, Lectura, Planos};
use crate::esquema::Esquema;
use std::collections::BTreeMap;

/// Los registros de un elemento dentro de una particion.
#[derive(Debug, Clone, Copy, Default)]
pub struct Tramos {
    pub cabecera: Option<Tramo>,
    pub cuerpo: Option<Tramo>,
    /// El `GElement` (o `SerializedDummy`): la representacion grafica.
    pub grafico: Option<Tramo>,
}

/// Un elemento leido de una particion.
#[derive(Debug, Clone)]
pub struct ElementoLeido {
    pub id: u32,
    /// 0 es el documento; 1… las familias cargadas.
    pub documento: u16,
    pub cabecera: Option<Lectura>,
    pub cuerpo: Option<Lectura>,
    pub grafico: Option<Lectura>,
    /// El primer fallo de lectura, si lo hubo.
    pub fallo: Option<Fallo>,
    /// El primer fallo de la cabecera o del cuerpo (sin el del grafico):
    /// lo que veria quien no pidio el grafico.
    pub fallo_sin_grafico: Option<Fallo>,
}

/// Que registros leer.
#[derive(Debug, Clone, Copy)]
pub struct Que {
    pub cabecera: bool,
    pub cuerpo: bool,
    pub grafico: bool,
    /// Tambien los documentos de las familias cargadas.
    pub familias: bool,
}

impl Default for Que {
    fn default() -> Self {
        Self {
            cabecera: true,
            cuerpo: true,
            grafico: false,
            familias: false,
        }
    }
}

/// Agrupa los registros de una particion por (documento, id).
pub fn agrupar(tramos: &[Tramo], e: &Esquema) -> BTreeMap<(u16, u64), Tramos> {
    let graficos: Vec<u16> = ["GElement", "SerializedDummy"]
        .iter()
        .filter_map(|n| e.por_nombre(n).map(|c| c.etiqueta))
        .collect();
    let mut m: BTreeMap<(u16, u64), Tramos> = BTreeMap::new();
    for t in tramos {
        let x = m.entry((t.documento, t.id)).or_default();
        match t.clase {
            Clase::Cabecera => {
                x.cabecera.get_or_insert(*t);
            }
            Clase::Cuerpo if graficos.contains(&t.etiqueta) => {
                x.grafico.get_or_insert(*t);
            }
            Clase::Cuerpo => {
                x.cuerpo.get_or_insert(*t);
            }
        }
    }
    m
}

/// Lee los elementos de una particion descomprimida y llama a `cada` con
/// cada uno (en orden de documento e id).
pub fn leer_particion<F: FnMut(ElementoLeido)>(
    d: &[u8],
    reglas: &Reglas,
    e: &Esquema,
    que: Que,
    max_registros: usize,
    cada: F,
) {
    let tramos = cadena::recorrer(d, reglas, max_registros);
    let grupos: Vec<((u16, u64), Tramos)> = agrupar(&tramos, e).into_iter().collect();
    leer_grupos(d, e, que, &grupos, cada);
}

/// Como [`leer_particion`], pero los elementos se reparten en `hilos`
/// tramos seguidos que se leen a la vez (con la feature `paralelo`, fuera
/// de Wasm): la particion se descomprime y se recorre una vez, y cada hilo
/// lee sus elementos con sus propios planos. `cada` acumula en el `T` de su
/// tramo; salen los `T` en el orden de los elementos (juntarlos en orden da
/// lo mismo que leer de a uno). La memoria no crece con los hilos: lo que
/// acumula cada uno es su parte de lo que se acumularia igual.
#[allow(clippy::too_many_arguments)]
pub(crate) fn leer_particion_en_hilos<T: Send>(
    d: &[u8],
    reglas: &Reglas,
    e: &Esquema,
    que: Que,
    max_registros: usize,
    hilos: usize,
    nuevo: impl Fn() -> T + Sync,
    cada: impl Fn(&mut T, ElementoLeido) + Sync,
) -> Vec<T> {
    let tramos = cadena::recorrer(d, reglas, max_registros);
    let grupos: Vec<((u16, u64), Tramos)> = agrupar(&tramos, e).into_iter().collect();
    drop(tramos);
    // Con pocos elementos no vale la pena.
    let hilos = hilos.clamp(1, 64).min(grupos.len() / 64 + 1);
    let uno = |parte: &[((u16, u64), Tramos)]| {
        let mut t = nuevo();
        leer_grupos(d, e, que, parte, |x| cada(&mut t, x));
        t
    };
    #[cfg(all(feature = "paralelo", not(target_family = "wasm")))]
    if hilos > 1 {
        let tam = grupos.len().div_ceil(hilos);
        return std::thread::scope(|s| {
            let uno = &uno;
            let h: Vec<_> = grupos
                .chunks(tam)
                .map(|p| s.spawn(move || uno(p)))
                .collect();
            h.into_iter()
                .map(|h| h.join().unwrap_or_else(|p| std::panic::resume_unwind(p)))
                .collect()
        });
    }
    let _ = hilos;
    vec![uno(&grupos)]
}

fn leer_grupos<F: FnMut(ElementoLeido)>(
    d: &[u8],
    e: &Esquema,
    que: Que,
    grupos: &[((u16, u64), Tramos)],
    mut cada: F,
) {
    let mut planos = Planos::para(e);
    for &((documento, id), t) in grupos {
        if documento != 0 && !que.familias {
            continue;
        }
        let Ok(id) = u32::try_from(id) else { continue };
        let mut fallo = None;
        let mut leer = |x: Option<Tramo>, si: bool, fallo: &mut Option<Fallo>| -> Option<Lectura> {
            let x = x.filter(|_| si)?;
            let (l, f) = super::leer_tramo_parcial(d, &x, e, &mut planos);
            if let Some(f) = f {
                fallo.get_or_insert(f);
            }
            // Una lectura parcial sirve si alcanzo a leer la raiz.
            l.raiz().is_some_and(|r| !r.campos.is_empty()).then_some(l)
        };
        let cabecera = leer(t.cabecera, que.cabecera, &mut fallo);
        let cuerpo = leer(t.cuerpo, que.cuerpo, &mut fallo);
        let fallo_sin_grafico = fallo.clone();
        let grafico = leer(t.grafico, que.grafico, &mut fallo);
        cada(ElementoLeido {
            id,
            documento,
            cabecera,
            cuerpo,
            grafico,
            fallo,
            fallo_sin_grafico,
        });
    }
}

/// Lo que entrega [`leer_en_corriente`]: un elemento llega en dos veces.
#[derive(Debug, Clone)]
pub enum Trozo {
    /// La cabecera y el cuerpo de un elemento (sin su grafico): una vez
    /// por elemento, como lo daria [`leer_particion`] sin pedir el grafico.
    Elemento(ElementoLeido),
    /// Su registro grafico (`GElement`), si se pidio y se pudo leer.
    Grafico { id: u32, lectura: Lectura },
}

/// El estado de una lectura en corriente.
struct Corriente<'a, F: FnMut(Trozo)> {
    e: &'a Esquema,
    que: Que,
    max: usize,
    graficos: Vec<u16>,
    planos: Planos,
    /// Los registros de las cabeceras, copiados: van todos antes que los
    /// cuerpos y hacen falta al llegar el cuerpo de cada elemento (son
    /// unos cientos de bytes por elemento).
    cabeceras: Vec<u8>,
    /// Por id: donde esta su cabecera en `cabeceras` y si ya se entrego.
    de_cabecera: BTreeMap<u32, (Tramo, bool)>,
    con_cuerpo: std::collections::BTreeSet<u32>,
    con_grafico: std::collections::BTreeSet<u32>,
    registros: usize,
    /// Se llego al final del documento (o al tope de registros).
    fin: bool,
    cada: F,
}

impl<F: FnMut(Trozo)> Corriente<'_, F> {
    /// Lee un registro; lo parcial sirve si alcanzo a leer la raiz.
    fn leer(&mut self, d: &[u8], t: &Tramo, fallo: &mut Option<Fallo>) -> Option<Lectura> {
        let (l, f) = super::leer_tramo_parcial(d, t, self.e, &mut self.planos);
        if let Some(f) = f {
            fallo.get_or_insert(f);
        }
        l.raiz().is_some_and(|r| !r.campos.is_empty()).then_some(l)
    }

    fn cabecera_de(&mut self, id: u32, fallo: &mut Option<Fallo>) -> Option<Lectura> {
        let (t, usada) = self.de_cabecera.get_mut(&id)?;
        *usada = true;
        let t = *t;
        if !self.que.cabecera {
            return None;
        }
        let cabeceras = std::mem::take(&mut self.cabeceras);
        let l = self.leer(&cabeceras, &t, fallo);
        self.cabeceras = cabeceras;
        l
    }

    /// Un registro de la cadena, con `d` la ventana donde esta entero.
    /// `false` para dejar de leer.
    fn tratar(&mut self, t: Tramo, d: &[u8]) -> bool {
        if t.documento != 0 || self.registros >= self.max {
            self.fin = true;
            return false;
        }
        self.registros += 1;
        let Ok(id) = u32::try_from(t.id) else {
            return true;
        };
        match t.clase {
            Clase::Cabecera => {
                if !self.de_cabecera.contains_key(&id)
                    && let Some(bytes) = d.get(t.inicio..t.siguiente())
                {
                    let base = self.cabeceras.len();
                    self.cabeceras.extend_from_slice(bytes);
                    let mut c = t;
                    c.inicio = base;
                    c.objeto = t.objeto - t.inicio + base;
                    c.fin = t.fin - t.inicio + base;
                    self.de_cabecera.insert(id, (c, false));
                }
            }
            Clase::Cuerpo if self.graficos.contains(&t.etiqueta) => {
                if self.con_grafico.insert(id) && self.que.grafico {
                    let mut fallo = None;
                    if let Some(lectura) = self.leer(d, &t, &mut fallo) {
                        (self.cada)(Trozo::Grafico { id, lectura });
                    }
                }
            }
            Clase::Cuerpo => {
                if self.con_cuerpo.insert(id) {
                    let mut fallo = None;
                    let cabecera = self.cabecera_de(id, &mut fallo);
                    let cuerpo = if self.que.cuerpo {
                        self.leer(d, &t, &mut fallo)
                    } else {
                        None
                    };
                    (self.cada)(Trozo::Elemento(ElementoLeido {
                        id,
                        documento: 0,
                        cabecera,
                        cuerpo,
                        grafico: None,
                        fallo_sin_grafico: fallo.clone(),
                        fallo,
                    }));
                }
            }
        }
        true
    }

    /// Lo que quedo sin entregar: los elementos que solo tienen cabecera
    /// y los que solo tienen grafico.
    fn cerrar(&mut self) {
        let sueltas: Vec<u32> = self
            .de_cabecera
            .iter()
            .filter(|(_, (_, usada))| !usada)
            .map(|(id, _)| *id)
            .collect();
        for id in sueltas {
            let mut fallo = None;
            let cabecera = self.cabecera_de(id, &mut fallo);
            (self.cada)(Trozo::Elemento(ElementoLeido {
                id,
                documento: 0,
                cabecera,
                cuerpo: None,
                grafico: None,
                fallo_sin_grafico: fallo.clone(),
                fallo,
            }));
        }
        let solo_grafico: Vec<u32> = self
            .con_grafico
            .iter()
            .filter(|id| !self.de_cabecera.contains_key(id) && !self.con_cuerpo.contains(id))
            .copied()
            .collect();
        for id in solo_grafico {
            (self.cada)(Trozo::Elemento(ElementoLeido {
                id,
                documento: 0,
                cabecera: None,
                cuerpo: None,
                grafico: None,
                fallo: None,
                fallo_sin_grafico: None,
            }));
        }
    }
}

/// Cuanto de lo ya recorrido se junta antes de soltarlo de la ventana.
const SOLTAR_CADA: usize = 1 << 20;

/// **El documento de una particion leido en corriente**: los miembros se
/// descomprimen de a uno y los registros se leen segun llegan, soltando lo
/// ya leido. Nunca esta en memoria ni el flujo guardado entero ni el
/// descomprimido (la particion de una obra de 95 MB son 90 MB guardados y
/// 250 MB de documento): solo una ventana de cada uno y las cabeceras.
///
/// Da lo mismo que [`leer_particion`] (sin los documentos de las familias),
/// con cada elemento en dos veces ([`Trozo`]) y en el orden del flujo, no
/// por id: quien acumula tiene que ordenar lo que dependa del orden.
/// `mas` agrega al bufer los bytes guardados que siguen, ya sin colas de
/// pagina (0 al final).
#[allow(clippy::too_many_arguments)]
pub fn leer_en_corriente(
    mas: impl FnMut(&mut Vec<u8>) -> crate::Resultado<usize>,
    tope_miembro: usize,
    tope_total: usize,
    reglas: &Reglas,
    e: &Esquema,
    que: Que,
    max_registros: usize,
    cada: impl FnMut(Trozo),
) -> crate::Resultado<()> {
    let mut c = Corriente {
        e,
        que,
        max: max_registros,
        graficos: ["GElement", "SerializedDummy"]
            .iter()
            .filter_map(|n| e.por_nombre(n).map(|k| k.etiqueta))
            .collect(),
        planos: Planos::para(e),
        cabeceras: Vec::new(),
        de_cabecera: BTreeMap::new(),
        con_cuerpo: Default::default(),
        con_grafico: Default::default(),
        registros: 0,
        fin: false,
        cada,
    };
    let mut ventana: Vec<u8> = Vec::new();
    let mut caminante = Caminante::default();
    let mut miembros = 0usize;
    crate::inflar::miembros_en_corriente(mas, tope_miembro, tope_total, |m| {
        miembros += 1;
        ventana.extend_from_slice(&m.datos);
        while let Some(t) = caminante.siguiente(&ventana, reglas) {
            if !c.tratar(t, &ventana) {
                return false;
            }
        }
        let k = caminante.pendiente().min(ventana.len());
        if k >= SOLTAR_CADA {
            ventana.drain(..k);
            caminante.correr(k);
        }
        true
    })?;
    if miembros == 0 {
        return Err(crate::Error::Descompresion(
            "el flujo no tiene ningun miembro gzip",
        ));
    }
    if !c.fin {
        // El flujo se acabo: lo que queda, como con el flujo entero.
        let quedan = c.max.saturating_sub(c.registros);
        for t in caminante.resto(&ventana, reglas, quedan) {
            if !c.tratar(t, &ventana) {
                break;
            }
        }
    }
    drop(ventana);
    c.cerrar();
    Ok(())
}
