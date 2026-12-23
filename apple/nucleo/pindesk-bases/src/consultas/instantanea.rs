//! **Instantanea columnar e incremental** de las filas de una base (§11.4;
//! `InstantaneaColumnar.kt`). Inmutable: [`InstantaneaColumnar::con`] da otra
//! sin tocar esta. Es la unica instantanea del PC:
//! [`crate::repositorio::InstantaneaFilas`] es este mismo tipo (en Android,
//! `InstantaneaFilas` es una interfaz con la de referencia, una lista, y
//! esta).
//!
//! Como esta hecha:
//! - **Huecos fisicos y orden logico.** Cada fila ocupa un *hueco* (indice
//!   fisico) que no cambia mientras vive; `orden` da los huecos en orden de
//!   antiguedad ([`Fila::por_antiguedad`]), que es lo que ven
//!   [`InstantaneaColumnar::ids`] y [`InstantaneaColumnar::fila_en`]. Al
//!   quitar una fila su hueco queda vacio; cuando los vacios pasan de la
//!   cuarta parte (y de 64) se compacta reconstruyendo.
//! - **Columnas perezosas por propiedad**, tipadas segun la [`Familia`]
//!   (texto normalizado, `f64` + [`Decimal`] exacto, indice de opcion en un
//!   diccionario, listas con diccionario, dias y segundos del dia con la
//!   zona, bits de casilla y el texto del cuerpo). Se construyen la primera
//!   vez que una consulta las pide y se guardan en la instantanea.
//! - **Trozos de [`TROZO`] filas.** Cada columna es una tabla de trozos
//!   compartidos (`Arc`); cambiar una fila solo rehace su trozo en las
//!   columnas ya construidas y copia la tabla. Las filas tambien van en
//!   `Arc`: `con` copia punteros, no filas.
//! - **Ids** en una tabla de huecos ordenada por id (busqueda binaria): no
//!   hay un mapa que copiar en cada cambio.
//!
//! Se puede leer desde varios hilos (las columnas se construyen bajo un
//! `Mutex`).

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard};

use super::normal;
use crate::decimal::Decimal;
use crate::lugar::LugarDeMapa;
use crate::modelo::*;

/// Filas por trozo de columna.
pub const TROZO: usize = 64;
const COMPACTAR_DESDE: usize = 64;

/// Como se guarda una columna.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Familia {
    Texto,
    Telefono,
    /// Un LUGAR, por su nombre (sin nombre, sus coordenadas).
    Lugar,
    Numero,
    Opcion,
    Lista,
    Fecha,
    Casilla,
    Cuerpo,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct ClaveColumna {
    prop: IdProp,
    familia: Familia,
}

/// Una columna construida (cada variante, compartida).
#[derive(Clone)]
pub(crate) enum Columna {
    Texto(Arc<ColTexto>),
    Numero(Arc<ColNumero>),
    Opcion(Arc<ColOpcion>),
    Lista(Arc<ColLista>),
    Fecha(Arc<ColFecha>),
    Casilla(Arc<ColCasilla>),
}

type Huecos = Vec<Option<Arc<Fila>>>;
pub type Inversa = Arc<HashMap<IdFila, Vec<usize>>>;

/// La instantanea. Ver la documentacion del modulo.
pub struct InstantaneaColumnar {
    pub base: IdBase,
    pub version: i64,
    huecos: Arc<Huecos>,
    orden: Arc<Vec<u32>>,
    pos_de_hueco: Arc<Vec<i32>>,
    /// Los huecos ocupados, ordenados por el id de su fila.
    por_id: Arc<Vec<u32>>,
    columnas: Mutex<HashMap<ClaveColumna, Columna>>,
    inversas: Mutex<HashMap<IdProp, Inversa>>,
}

fn bloquear<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Clone for InstantaneaColumnar {
    fn clone(&self) -> Self {
        InstantaneaColumnar {
            base: self.base.clone(),
            version: self.version,
            huecos: self.huecos.clone(),
            orden: self.orden.clone(),
            pos_de_hueco: self.pos_de_hueco.clone(),
            por_id: self.por_id.clone(),
            columnas: Mutex::new(bloquear(&self.columnas).clone()),
            inversas: Mutex::new(bloquear(&self.inversas).clone()),
        }
    }
}

impl PartialEq for InstantaneaColumnar {
    fn eq(&self, otra: &Self) -> bool {
        self.base == otra.base
            && self.version == otra.version
            && self.tamano() == otra.tamano()
            && self.filas().zip(otra.filas()).all(|(a, b)| a == b)
    }
}

impl fmt::Debug for InstantaneaColumnar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "InstantaneaColumnar({}, v{}, {} filas)",
            self.base.as_str(),
            self.version,
            self.tamano()
        )
    }
}

impl InstantaneaColumnar {
    pub fn vacia(base: IdBase) -> InstantaneaColumnar {
        InstantaneaColumnar::de(base, Vec::new(), 0)
    }

    /// Construye la instantanea (las columnas, al pedirlas). Si llegan dos
    /// filas con el mismo id, manda la ultima.
    pub fn de(base: IdBase, filas: Vec<Fila>, version: i64) -> InstantaneaColumnar {
        InstantaneaColumnar::de_compartidas(
            base,
            filas.into_iter().map(Arc::new).collect(),
            version,
        )
    }

    /// Igual que [`InstantaneaColumnar::de`], con las filas ya compartidas.
    pub fn de_compartidas(
        base: IdBase,
        filas: Vec<Arc<Fila>>,
        version: i64,
    ) -> InstantaneaColumnar {
        let mut ultima: HashMap<IdFila, usize> = HashMap::with_capacity(filas.len());
        for (i, f) in filas.iter().enumerate() {
            ultima.insert(f.id.clone(), i);
        }
        let mut lista: Vec<Arc<Fila>> = filas
            .into_iter()
            .enumerate()
            .filter(|(i, f)| ultima.get(&f.id) == Some(i))
            .map(|(_, f)| f)
            .collect();
        lista.sort_by(|a, b| Fila::por_antiguedad(a, b));
        let n = lista.len();
        let mut por_id: Vec<u32> = (0..n as u32).collect();
        por_id.sort_by(|&a, &b| lista[a as usize].id.cmp(&lista[b as usize].id));
        InstantaneaColumnar {
            base,
            version,
            huecos: Arc::new(lista.into_iter().map(Some).collect()),
            orden: Arc::new((0..n as u32).collect()),
            pos_de_hueco: Arc::new((0..n as i32).collect()),
            por_id: Arc::new(por_id),
            columnas: Mutex::new(HashMap::new()),
            inversas: Mutex::new(HashMap::new()),
        }
    }

    /// Si es esta misma (una copia sin ningun cambio): no compara las filas.
    pub fn es_la_misma(&self, otra: &InstantaneaColumnar) -> bool {
        self.base == otra.base
            && Arc::ptr_eq(&self.huecos, &otra.huecos)
            && Arc::ptr_eq(&self.orden, &otra.orden)
    }

    pub fn tamano(&self) -> usize {
        self.orden.len()
    }

    pub fn ids(&self) -> Vec<IdFila> {
        self.filas().map(|f| f.id.clone()).collect()
    }

    /// Las filas en orden de antiguedad.
    pub fn filas(&self) -> impl ExactSizeIterator<Item = &Fila> + DoubleEndedIterator + Clone + '_ {
        self.orden.iter().map(move |&h| self.hueco(h as usize))
    }

    fn hueco(&self, h: usize) -> &Fila {
        self.huecos[h].as_deref().expect("hueco ocupado")
    }

    pub fn fila(&self, id: &IdFila) -> Option<&Fila> {
        self.hueco_de(id).map(|h| self.hueco(h))
    }

    pub fn fila_en(&self, i: usize) -> &Fila {
        self.hueco(self.orden[i] as usize)
    }

    /// La fila de la posicion `i`, compartida.
    pub fn fila_compartida(&self, i: usize) -> Arc<Fila> {
        self.huecos[self.orden[i] as usize]
            .clone()
            .expect("hueco ocupado")
    }

    /// -1 si no esta.
    pub fn indice(&self, id: &IdFila) -> i64 {
        self.hueco_de(id)
            .map_or(-1, |h| i64::from(self.pos_de_hueco[h]))
    }

    /// Numero de huecos fisicos (incluidos los vacios): el tamano de las
    /// columnas.
    pub fn huecos_totales(&self) -> usize {
        self.huecos.len()
    }

    /// Hueco de la fila `id`.
    pub fn hueco_de(&self, id: &IdFila) -> Option<usize> {
        buscar(&self.por_id, &self.huecos, id)
            .ok()
            .map(|k| self.por_id[k] as usize)
    }

    /// Hueco de la fila que va en la posicion logica `i`.
    pub fn hueco_en(&self, i: usize) -> usize {
        self.orden[i] as usize
    }

    /// La fila de un hueco (nada si esta vacio).
    pub fn fila_del_hueco(&self, h: usize) -> Option<&Fila> {
        self.huecos.get(h).and_then(|x| x.as_deref())
    }

    /// Posicion logica de un hueco (-1 si esta vacio).
    pub fn posicion_del_hueco(&self, h: usize) -> i64 {
        self.pos_de_hueco.get(h).map_or(-1, |&p| i64::from(p))
    }

    // ───────────── Columnas ─────────────

    /// Cuantas columnas hay construidas (para las pruebas y la memoria).
    pub fn columnas_construidas(&self) -> usize {
        bloquear(&self.columnas).len()
    }

    /// Deja construida la columna de `prop` con la familia `familia` (para
    /// tenerla lista antes de la primera consulta; el cuerpo, con
    /// [`Familia::Cuerpo`] y cualquier `prop`).
    pub fn calentar(&self, prop: &IdProp, familia: Familia) {
        let prop = if familia == Familia::Cuerpo {
            cuerpo()
        } else {
            prop.clone()
        };
        self.columna(ClaveColumna { prop, familia });
    }

    fn columna(&self, k: ClaveColumna) -> Columna {
        let mut m = bloquear(&self.columnas);
        if let Some(c) = m.get(&k) {
            return c.clone();
        }
        let c = construir(&k, &self.huecos, None, &[]);
        m.insert(k, c.clone());
        c
    }

    pub(crate) fn texto(&self, p: &IdProp, telefono: bool) -> Arc<ColTexto> {
        self.de_texto(
            p,
            if telefono {
                Familia::Telefono
            } else {
                Familia::Texto
            },
        )
    }

    pub(crate) fn lugar(&self, p: &IdProp) -> Arc<ColTexto> {
        self.de_texto(p, Familia::Lugar)
    }

    fn de_texto(&self, p: &IdProp, familia: Familia) -> Arc<ColTexto> {
        match self.columna(ClaveColumna {
            prop: p.clone(),
            familia,
        }) {
            Columna::Texto(c) => c,
            _ => unreachable!(),
        }
    }

    pub(crate) fn cuerpo(&self) -> Arc<ColTexto> {
        match self.columna(ClaveColumna {
            prop: cuerpo(),
            familia: Familia::Cuerpo,
        }) {
            Columna::Texto(c) => c,
            _ => unreachable!(),
        }
    }

    pub(crate) fn numero(&self, p: &IdProp) -> Arc<ColNumero> {
        match self.columna(ClaveColumna {
            prop: p.clone(),
            familia: Familia::Numero,
        }) {
            Columna::Numero(c) => c,
            _ => unreachable!(),
        }
    }

    pub(crate) fn opcion(&self, p: &IdProp) -> Arc<ColOpcion> {
        match self.columna(ClaveColumna {
            prop: p.clone(),
            familia: Familia::Opcion,
        }) {
            Columna::Opcion(c) => c,
            _ => unreachable!(),
        }
    }

    pub(crate) fn lista(&self, p: &IdProp) -> Arc<ColLista> {
        match self.columna(ClaveColumna {
            prop: p.clone(),
            familia: Familia::Lista,
        }) {
            Columna::Lista(c) => c,
            _ => unreachable!(),
        }
    }

    pub(crate) fn fecha(&self, p: &IdProp) -> Arc<ColFecha> {
        match self.columna(ClaveColumna {
            prop: p.clone(),
            familia: Familia::Fecha,
        }) {
            Columna::Fecha(c) => c,
            _ => unreachable!(),
        }
    }

    pub(crate) fn casilla(&self, p: &IdProp) -> Arc<ColCasilla> {
        match self.columna(ClaveColumna {
            prop: p.clone(),
            familia: Familia::Casilla,
        }) {
            Columna::Casilla(c) => c,
            _ => unreachable!(),
        }
    }

    /// **Relacion inversa** (`relInv`, §11.4): para la propiedad de relacion
    /// `p`, que filas (posiciones logicas, en orden) apuntan a cada fila
    /// destino. Se calcula la primera vez y se guarda.
    pub fn relacion_inversa(&self, p: &IdProp) -> Inversa {
        if let Some(r) = bloquear(&self.inversas).get(p) {
            return r.clone();
        }
        let mut m: HashMap<IdFila, Vec<usize>> = HashMap::new();
        for (i, f) in self.filas().enumerate() {
            if let Some(Valor::Relacion(v)) = f.valores.get(p) {
                for d in v {
                    m.entry(d.clone()).or_default().push(i);
                }
            }
        }
        let r = Arc::new(m);
        bloquear(&self.inversas).insert(p.clone(), r.clone());
        r
    }

    // ───────────── Cambios ─────────────

    /// Las filas que llegan sustituyen a las del mismo id (o se aniaden); las
    /// `quitadas` desaparecen. Esta no cambia; las columnas construidas se
    /// parchean (solo los trozos tocados).
    pub fn con(&self, cambiadas: &[Fila], quitadas: &BTreeSet<IdFila>) -> InstantaneaColumnar {
        self.con_compartidas(cambiadas.iter().cloned().map(Arc::new).collect(), quitadas)
    }

    /// Igual que [`InstantaneaColumnar::con`], con las filas ya compartidas.
    pub fn con_compartidas(
        &self,
        cambiadas: Vec<Arc<Fila>>,
        quitadas: &BTreeSet<IdFila>,
    ) -> InstantaneaColumnar {
        if cambiadas.is_empty() && quitadas.is_empty() {
            let mut r = self.clone();
            r.version += 1;
            return r;
        }
        let total = self.huecos.len();
        let mut nuevos: Vec<Arc<Fila>> = Vec::new();
        let mut reemplazos: Vec<(usize, Arc<Fila>)> = Vec::new();
        let mut vaciar: Vec<usize> = Vec::new();
        // La ultima de cada id, en orden de llegada.
        let mut ultima: Vec<Arc<Fila>> = Vec::new();
        let mut donde: HashMap<IdFila, usize> = HashMap::new();
        for f in cambiadas {
            if quitadas.contains(&f.id) {
                continue;
            }
            match donde.get(&f.id) {
                Some(&i) => ultima[i] = f,
                None => {
                    donde.insert(f.id.clone(), ultima.len());
                    ultima.push(f);
                }
            }
        }
        for id in quitadas {
            if let Some(h) = self.hueco_de(id) {
                vaciar.push(h);
            }
        }
        for f in ultima {
            match self.hueco_de(&f.id) {
                None => nuevos.push(f),
                Some(h) if self.hueco(h).meta.marca() == f.meta.marca() => {
                    reemplazos.push((h, f));
                }
                // Cambio la marca de creacion: se recoloca.
                Some(h) => {
                    vaciar.push(h);
                    nuevos.push(f);
                }
            }
        }
        let vacios = (total - self.orden.len()) + vaciar.len();
        if vacios + nuevos.len() > 0
            && vacios > COMPACTAR_DESDE
            && vacios * 4 > total + nuevos.len()
        {
            // Muchos huecos vacios: se reconstruye entera (las columnas se
            // volveran a construir al pedirlas).
            let fuera: HashSet<usize> = vaciar.iter().copied().collect();
            let mut puestas: HashMap<usize, Arc<Fila>> = reemplazos.into_iter().collect();
            let mut vivas: Vec<Arc<Fila>> = Vec::with_capacity(self.orden.len() + nuevos.len());
            for &h in self.orden.iter() {
                let h = h as usize;
                if fuera.contains(&h) {
                    continue;
                }
                vivas.push(
                    puestas
                        .remove(&h)
                        .unwrap_or_else(|| self.huecos[h].clone().expect("hueco ocupado")),
                );
            }
            vivas.extend(nuevos);
            return InstantaneaColumnar::de_compartidas(self.base.clone(), vivas, self.version + 1);
        }
        let mut h2: Huecos = Vec::with_capacity(total + nuevos.len());
        h2.extend(self.huecos.iter().cloned());
        let mut tocados: BTreeSet<usize> = BTreeSet::new();
        for &h in &vaciar {
            h2[h] = None;
            tocados.insert(h / TROZO);
        }
        for (h, f) in reemplazos {
            h2[h] = Some(f);
            tocados.insert(h / TROZO);
        }
        // Orden logico: se quitan los vaciados y se insertan los nuevos en su
        // sitio por antiguedad.
        let mut orden2: Arc<Vec<u32>> = self.orden.clone();
        let mut por_id2: Arc<Vec<u32>> = self.por_id.clone();
        if !vaciar.is_empty() {
            let mut fuera = vec![false; total];
            for &h in &vaciar {
                fuera[h] = true;
            }
            orden2 = Arc::new(
                self.orden
                    .iter()
                    .copied()
                    .filter(|&h| !fuera[h as usize])
                    .collect(),
            );
            por_id2 = Arc::new(
                self.por_id
                    .iter()
                    .copied()
                    .filter(|&h| !fuera[h as usize])
                    .collect(),
            );
        }
        if !nuevos.is_empty() {
            nuevos.sort_by(|a, b| Fila::por_antiguedad(a, b));
            let orden_m = Arc::make_mut(&mut orden2);
            let por_id_m = Arc::make_mut(&mut por_id2);
            for (k, f) in nuevos.into_iter().enumerate() {
                let h = total + k;
                tocados.insert(h / TROZO);
                let pos = match orden_m.last() {
                    // Lo normal es que la fila nueva sea la mas reciente: va
                    // al final sin buscar.
                    None => 0,
                    Some(&u)
                        if Fila::por_antiguedad(
                            h2[u as usize].as_deref().expect("ocupado"),
                            &f,
                        )
                        .is_lt() =>
                    {
                        orden_m.len()
                    }
                    _ => orden_m.partition_point(|&x| {
                        Fila::por_antiguedad(h2[x as usize].as_deref().expect("ocupado"), &f)
                            .is_lt()
                    }),
                };
                let i = match buscar(por_id_m, &h2, &f.id) {
                    Ok(i) | Err(i) => i,
                };
                h2.push(Some(f));
                orden_m.insert(pos, h as u32);
                por_id_m.insert(i, h as u32);
            }
        }
        let pos2 = if Arc::ptr_eq(&orden2, &self.orden) && h2.len() == total {
            self.pos_de_hueco.clone()
        } else {
            let mut p = vec![-1i32; h2.len()];
            for (i, &h) in orden2.iter().enumerate() {
                p[h as usize] = i as i32;
            }
            Arc::new(p)
        };
        let trozos: Vec<usize> = tocados.into_iter().collect();
        let viejas = bloquear(&self.columnas).clone();
        let columnas: HashMap<ClaveColumna, Columna> = viejas
            .into_iter()
            .map(|(k, c)| {
                let nueva = construir(&k, &h2, Some(&c), &trozos);
                (k, nueva)
            })
            .collect();
        InstantaneaColumnar {
            base: self.base.clone(),
            version: self.version + 1,
            huecos: Arc::new(h2),
            orden: orden2,
            pos_de_hueco: pos2,
            por_id: por_id2,
            columnas: Mutex::new(columnas),
            inversas: Mutex::new(HashMap::new()),
        }
    }
}

/// Busca `id` en `por_id` (huecos ordenados por el id de su fila).
fn buscar(por_id: &[u32], huecos: &Huecos, id: &IdFila) -> Result<usize, usize> {
    por_id.binary_search_by(|&h| {
        huecos[h as usize]
            .as_deref()
            .map_or(std::cmp::Ordering::Less, |f| f.id.cmp(id))
    })
}

/// Propiedad ficticia para la columna del texto del cuerpo (busqueda, §6.4).
fn cuerpo() -> IdProp {
    IdProp::new("\u{0}cuerpo")
}

fn n_trozos(huecos: &Huecos) -> usize {
    huecos.len().div_ceil(TROZO)
}

/// Las filas de un trozo (las que faltan al final, como vacias).
fn trozo_de(huecos: &Huecos, t: usize) -> impl Iterator<Item = Option<&Fila>> {
    let desde = t * TROZO;
    let hasta = (desde + TROZO).min(huecos.len());
    huecos[desde..hasta].iter().map(|x| x.as_deref())
}

/// Las tablas de trozos: nuevas (`vieja` = nada) o la vieja con los trozos
/// `tocados` (y los de mas al final) rehechos.
fn rehacer<T>(
    vieja: Option<&[Arc<T>]>,
    huecos: &Huecos,
    tocados: &[usize],
    crear: impl Fn(usize) -> T,
) -> Vec<Arc<T>> {
    let n = n_trozos(huecos);
    match vieja {
        None => (0..n).map(|t| Arc::new(crear(t))).collect(),
        Some(v) => {
            let mut r: Vec<Arc<T>> = Vec::with_capacity(n);
            for t in 0..n {
                if t < v.len() && tocados.binary_search(&t).is_err() {
                    r.push(v[t].clone());
                } else {
                    r.push(Arc::new(crear(t)));
                }
            }
            r
        }
    }
}

fn construir(
    k: &ClaveColumna,
    huecos: &Huecos,
    vieja: Option<&Columna>,
    tocados: &[usize],
) -> Columna {
    match k.familia {
        Familia::Texto | Familia::Telefono | Familia::Lugar | Familia::Cuerpo => {
            let v = match vieja {
                Some(Columna::Texto(c)) => Some(&c.trozos[..]),
                _ => None,
            };
            Columna::Texto(Arc::new(ColTexto {
                trozos: rehacer(v, huecos, tocados, |t| ColTexto::trozo(k, huecos, t)),
            }))
        }
        Familia::Numero => {
            let v = match vieja {
                Some(Columna::Numero(c)) => Some(&c.trozos[..]),
                _ => None,
            };
            Columna::Numero(Arc::new(ColNumero {
                trozos: rehacer(v, huecos, tocados, |t| ColNumero::trozo(k, huecos, t)),
            }))
        }
        Familia::Opcion => {
            let v = match vieja {
                Some(Columna::Opcion(c)) => Some(&c.trozos[..]),
                _ => None,
            };
            Columna::Opcion(Arc::new(ColOpcion {
                trozos: rehacer(v, huecos, tocados, |t| ColOpcion::trozo(k, huecos, t)),
            }))
        }
        Familia::Lista => {
            let v = match vieja {
                Some(Columna::Lista(c)) => Some(&c.trozos[..]),
                _ => None,
            };
            Columna::Lista(Arc::new(ColLista {
                trozos: rehacer(v, huecos, tocados, |t| ColLista::trozo(k, huecos, t)),
            }))
        }
        Familia::Fecha => {
            let v = match vieja {
                Some(Columna::Fecha(c)) => Some(&c.trozos[..]),
                _ => None,
            };
            Columna::Fecha(Arc::new(ColFecha {
                trozos: rehacer(v, huecos, tocados, |t| ColFecha::trozo(k, huecos, t)),
            }))
        }
        Familia::Casilla => {
            let v = match vieja {
                Some(Columna::Casilla(c)) => Some(&c.trozos[..]),
                _ => None,
            };
            Columna::Casilla(Arc::new(ColCasilla {
                trozos: rehacer(v, huecos, tocados, |t| ColCasilla::trozo(k, huecos, t)),
            }))
        }
    }
}

#[inline]
fn partir(h: usize) -> (usize, usize) {
    (h / TROZO, h % TROZO)
}

/// Texto: el normalizado (sin tildes; en TELEFONO, solo los digitos). Nada
/// = vacio. El original se lee de la fila cuando hace falta.
pub(crate) struct ColTexto {
    trozos: Vec<Arc<TrozoTexto>>,
}

pub(crate) struct TrozoTexto {
    norm: Vec<Option<Box<str>>>,
}

impl ColTexto {
    pub(crate) fn norm(&self, h: usize) -> Option<&str> {
        let (t, j) = partir(h);
        self.trozos[t].norm[j].as_deref()
    }

    fn trozo(k: &ClaveColumna, huecos: &Huecos, t: usize) -> TrozoTexto {
        let mut norm: Vec<Option<Box<str>>> = vec![None; TROZO];
        for (j, f) in trozo_de(huecos, t).enumerate() {
            let Some(f) = f else { continue };
            if k.familia == Familia::Cuerpo {
                let s = texto_del_cuerpo(&f.cuerpo);
                if !s.trim().is_empty() {
                    norm[j] = Some(normal::texto(&s).into());
                }
            } else if let Some(Valor::Texto(v)) = f.valores.get(&k.prop) {
                let n = match k.familia {
                    Familia::Telefono => normal::digitos(v),
                    Familia::Lugar => normal::texto(&LugarDeMapa::de(v).visible()),
                    _ => normal::texto(v),
                };
                if !n.is_empty() {
                    norm[j] = Some(n.into());
                }
            }
        }
        TrozoTexto { norm }
    }
}

/// El texto del cuerpo que cuenta para la busqueda: bloques de texto, pies
/// de medio y enlaces.
pub(crate) fn texto_del_cuerpo(cuerpo: &[Bloque]) -> String {
    let mut sb = String::new();
    for b in cuerpo {
        match &b.clase {
            ClaseBloque::Texto { md, .. } => {
                sb.push_str(md);
                sb.push('\n');
            }
            ClaseBloque::Medio { pie: Some(p), .. } => {
                sb.push_str(p);
                sb.push('\n');
            }
            ClaseBloque::Enlace { url } => {
                sb.push_str(url);
                sb.push('\n');
            }
            _ => {}
        }
    }
    sb
}

/// Numero (NUMERO e ID): `f64` para comparar deprisa y [`Decimal`] exacto
/// para los empates. NaN = vacio.
pub(crate) struct ColNumero {
    trozos: Vec<Arc<TrozoNumero>>,
}

pub(crate) struct TrozoNumero {
    dbl: Vec<f64>,
    num: Vec<Option<Decimal>>,
}

impl ColNumero {
    pub(crate) fn dbl(&self, h: usize) -> f64 {
        let (t, j) = partir(h);
        self.trozos[t].dbl[j]
    }

    pub(crate) fn num(&self, h: usize) -> Option<&Decimal> {
        let (t, j) = partir(h);
        self.trozos[t].num[j].as_ref()
    }

    fn trozo(k: &ClaveColumna, huecos: &Huecos, t: usize) -> TrozoNumero {
        let mut dbl = vec![f64::NAN; TROZO];
        let mut num = vec![None; TROZO];
        for (j, f) in trozo_de(huecos, t).enumerate() {
            let b = match f.and_then(|f| f.valores.get(&k.prop)) {
                Some(Valor::Numero(n)) => Some(*n),
                Some(Valor::Ident(n)) => Some(Decimal::de_entero(*n)),
                _ => None,
            };
            if let Some(b) = b {
                dbl[j] = super::semantica::a_doble(&b);
                num[j] = Some(b);
            }
        }
        TrozoNumero { dbl, num }
    }
}

/// Seleccion o estado: el id de la opcion como indice en el diccionario del
/// trozo (-1 = sin valor).
pub(crate) struct ColOpcion {
    pub(crate) trozos: Vec<Arc<TrozoOpcion>>,
}

pub(crate) struct TrozoOpcion {
    pub(crate) dic: Vec<String>,
    pub(crate) cod: Vec<i32>,
}

impl ColOpcion {
    /// El trozo y el codigo de un hueco.
    pub(crate) fn de(&self, h: usize) -> (usize, i32) {
        let (t, j) = partir(h);
        (t, self.trozos[t].cod[j])
    }

    fn trozo(k: &ClaveColumna, huecos: &Huecos, t: usize) -> TrozoOpcion {
        let mut cod = vec![-1i32; TROZO];
        let mut dic: Vec<String> = Vec::new();
        let mut indice: HashMap<&str, i32> = HashMap::new();
        for (j, f) in trozo_de(huecos, t).enumerate() {
            if let Some(Valor::Opcion(id)) = f.and_then(|f| f.valores.get(&k.prop)) {
                cod[j] = *indice.entry(id.as_str()).or_insert_with(|| {
                    dic.push(id.0.clone());
                    (dic.len() - 1) as i32
                });
            }
        }
        TrozoOpcion { dic, cod }
    }
}

/// Listas (MULTI, PERSONA, RELACION, ARCHIVOS): cada elemento como indice
/// en el diccionario del trozo. `dic`: id del elemento (opcion, persona,
/// fila, «m:uid»/«u:url»); `nombres`: el nombre de la persona (o el id).
pub(crate) struct ColLista {
    pub(crate) trozos: Vec<Arc<TrozoLista>>,
}

pub(crate) struct TrozoLista {
    pub(crate) dic: Vec<String>,
    pub(crate) nombres: Vec<String>,
    pub(crate) cods: Vec<Option<Vec<u32>>>,
}

impl ColLista {
    fn trozo(k: &ClaveColumna, huecos: &Huecos, t: usize) -> TrozoLista {
        let mut cods: Vec<Option<Vec<u32>>> = vec![None; TROZO];
        let mut dic: Vec<String> = Vec::new();
        let mut nombres: Vec<String> = Vec::new();
        let mut indice: HashMap<String, u32> = HashMap::new();
        let mut cod = |id: String, nombre: &str| -> u32 {
            *indice.entry(id.clone()).or_insert_with(|| {
                dic.push(id);
                nombres.push(nombre.to_string());
                (dic.len() - 1) as u32
            })
        };
        for (j, f) in trozo_de(huecos, t).enumerate() {
            let ks: Vec<u32> = match f.and_then(|f| f.valores.get(&k.prop)) {
                Some(Valor::Opciones(ids)) => ids.iter().map(|o| cod(o.0.clone(), &o.0)).collect(),
                Some(Valor::Personas(l)) => {
                    l.iter().map(|p| cod(p.id.clone(), &p.nombre)).collect()
                }
                Some(Valor::Relacion(l)) => l.iter().map(|r| cod(r.0.clone(), &r.0)).collect(),
                Some(Valor::Archivos(l)) => l
                    .iter()
                    .map(|r| {
                        let s = match r {
                            RefArchivo::Mensaje(m, _) => format!("m:{m}"),
                            RefArchivo::Enlace(u) => format!("u:{u}"),
                        };
                        cod(s.clone(), &s)
                    })
                    .collect(),
                _ => continue,
            };
            cods[j] = Some(ks);
        }
        TrozoLista { dic, nombres, cods }
    }
}

/// Fecha: inicio y fin en **dia local** (dias desde 1970) y segundo del dia
/// (-1 = todo el dia), con la zona si la trae. `i64::MIN` en el dia = vacio.
/// Al consultar se pasa a la zona del aparato lo que lleva otra zona.
pub(crate) struct ColFecha {
    pub(crate) trozos: Vec<Arc<TrozoFecha>>,
}

pub(crate) struct TrozoFecha {
    pub(crate) d_ini: Vec<i64>,
    pub(crate) s_ini: Vec<i64>,
    pub(crate) d_fin: Vec<i64>,
    pub(crate) s_fin: Vec<i64>,
    pub(crate) zona: Vec<Option<String>>,
    pub(crate) hay_zona: bool,
}

impl ColFecha {
    fn trozo(k: &ClaveColumna, huecos: &Huecos, t: usize) -> TrozoFecha {
        let mut r = TrozoFecha {
            d_ini: vec![i64::MIN; TROZO],
            s_ini: vec![-1; TROZO],
            d_fin: vec![i64::MIN; TROZO],
            s_fin: vec![-1; TROZO],
            zona: vec![None; TROZO],
            hay_zona: false,
        };
        let seg = |h: &crate::fecha::Hora| {
            i64::from(h.hora) * 3600 + i64::from(h.minuto) * 60 + i64::from(h.segundo)
        };
        for (j, f) in trozo_de(huecos, t).enumerate() {
            let Some(Valor::Fecha { inicio, fin }) = f.and_then(|f| f.valores.get(&k.prop)) else {
                continue;
            };
            let fin = fin.as_ref().unwrap_or(inicio);
            r.d_ini[j] = inicio.fecha.ordinal();
            r.s_ini[j] = inicio.hora.as_ref().map_or(-1, seg);
            r.d_fin[j] = fin.fecha.ordinal();
            r.s_fin[j] = fin.hora.as_ref().map_or(-1, seg);
            let zona = if inicio.hora.is_some() || fin.hora.is_some() {
                inicio.zona.clone().or_else(|| fin.zona.clone())
            } else {
                None
            };
            if zona.is_some() {
                r.zona[j] = zona;
                r.hay_zona = true;
            }
        }
        r
    }
}

/// Casilla: un bit por fila (marcada).
pub(crate) struct ColCasilla {
    trozos: Vec<Arc<u64>>,
}

impl ColCasilla {
    pub(crate) fn marcada(&self, h: usize) -> bool {
        let (t, j) = partir(h);
        (*self.trozos[t] >> j) & 1 == 1
    }

    fn trozo(k: &ClaveColumna, huecos: &Huecos, t: usize) -> u64 {
        let mut b = 0u64;
        for (j, f) in trozo_de(huecos, t).enumerate() {
            if let Some(Valor::Casilla(true)) = f.and_then(|f| f.valores.get(&k.prop)) {
                b |= 1 << j;
            }
        }
        b
    }
}
