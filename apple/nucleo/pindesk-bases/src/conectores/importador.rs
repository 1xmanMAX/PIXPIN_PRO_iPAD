//! **Importar** (`Importador.kt`, §8.4): de una [`TablaLeida`] y un
//! [`PlanDeImportacion`] a una coleccion, nueva o existente.
//!
//! - Todo se prepara **en memoria** y se escribe con **una sola**
//!   `Operacion::Lote` (atomica): cancelar mientras se prepara no deja nada,
//!   y la importacion entera es un solo paso de deshacer (§11.1).
//! - Cada celda se convierte con el lector de su columna
//!   ([`LectorDeCeldas::para_columna`]) y se valida antes de entrar en el
//!   lote: un valor malo no tumba la importacion; va al informe y su texto
//!   se guarda en una propiedad oculta «(antes) Nombre» (no se pierde nada).
//! - Con columna clave, las filas cuyo valor coincide (sin tildes ni
//!   mayusculas) se **actualizan** en vez de duplicarse.
//! - Las opciones de seleccion se crean en el orden en que aparecen, con los
//!   colores rotando.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::fecha::Instante;
use crate::modelo::*;
use crate::orden;
use crate::repositorio::{Azar, InstantaneaFilas, RepositorioDeBases};
use crate::servicios::{CambioEsquema, CodigoDeError, Operacion, PlantillaDeBase};
use crate::validacion::{self, ContextoDeValidacion, Validacion};

use super::detector_de_tipos::{self, clave, elementos_de};
use super::formato_json::Coleccion;
use super::lector_de_celdas::{LectorDeCeldas, OrdenFecha};
use super::texto_de_archivo::Codificacion;
use super::{TablaImportada, en_blanco, id_al_azar};

/// Una tabla leida de un archivo, con lo que el lector sabe del origen: el
/// decimal y el orden de fecha por defecto (un JSON o un XLSX escriben
/// `1.5`; un CSV en espanol, `1,5`), el separador y la codificacion de un
/// CSV, las hojas de un libro…
#[derive(Clone, Debug)]
pub struct TablaLeida {
    pub tabla: TablaImportada,
    pub origen: String,
    pub decimal: char,
    pub orden: OrdenFecha,
    pub separador: Option<char>,
    pub codificacion: Option<Codificacion>,
    pub hojas: Vec<String>,
    pub hoja: usize,
    /// La coleccion entera (JSON propio): se restaura tal cual.
    pub coleccion: Option<Coleccion>,
}

impl TablaLeida {
    pub fn nueva(tabla: TablaImportada, origen: &str) -> TablaLeida {
        TablaLeida {
            tabla,
            origen: origen.into(),
            decimal: ',',
            orden: OrdenFecha::DiaMes,
            separador: None,
            codificacion: None,
            hojas: Vec::new(),
            hoja: 0,
            coleccion: None,
        }
    }

    pub fn con_decimal(mut self, decimal: char) -> TablaLeida {
        self.decimal = decimal;
        self
    }
}

/// A donde va cada columna (§8.4, paso 2).
#[derive(Clone, Debug, PartialEq)]
pub enum Destino {
    Nueva { nombre: String, tipo: TipoProp },
    Existente(IdProp),
    Ignorar,
}

/// Una columna en la vista previa: lo sugerido y unos ejemplos.
#[derive(Clone, Debug, PartialEq)]
pub struct ColumnaPrevia {
    pub indice: usize,
    pub nombre: String,
    pub tipo_sugerido: TipoProp,
    pub ejemplos: Vec<String>,
    pub vacias: usize,
    pub destino: Destino,
}

/// Pasos 1 y 2 del asistente: 20 filas, las columnas con su tipo y destino.
#[derive(Clone, Debug, PartialEq)]
pub struct VistaPrevia {
    pub columnas: Vec<ColumnaPrevia>,
    pub filas: Vec<Vec<String>>,
    pub total: usize,
}

impl VistaPrevia {
    pub const FILAS: usize = 20;

    /// `base`: la coleccion a la que se importa (nula = una nueva). Las
    /// columnas con el nombre de una propiedad van a ella.
    pub fn de(leida: &TablaLeida, base: Option<&Base>) -> VistaPrevia {
        let t = &leida.tabla;
        let tipos = if t.tipos_sugeridos.len() == t.cabeceras.len() {
            t.tipos_sugeridos.clone()
        } else {
            detector_de_tipos::sugerir(&t.cabeceras, &t.filas, leida.decimal, leida.orden)
        };
        let vivas = base.map(|b| b.vivas()).unwrap_or_default();
        let mut usadas: HashSet<IdProp> = HashSet::new();
        let columnas = t
            .cabeceras
            .iter()
            .enumerate()
            .map(|(i, nombre)| {
                let celdas: Vec<&str> = t
                    .filas
                    .iter()
                    .map(|f| f.get(i).map(String::as_str).unwrap_or(""))
                    .collect();
                let existente = vivas
                    .iter()
                    .find(|p| {
                        !usadas.contains(&p.id)
                            && !p.tipo.es_de_solo_lectura()
                            && clave(&p.nombre) == clave(nombre)
                    })
                    .map(|p| p.id.clone())
                    .or_else(|| {
                        if i == 0 {
                            base.and_then(|b| b.titulo())
                                .filter(|p| !usadas.contains(&p.id))
                                .map(|p| p.id.clone())
                        } else {
                            None
                        }
                    });
                if let Some(e) = &existente {
                    usadas.insert(e.clone());
                }
                let destino = match existente {
                    Some(e) => Destino::Existente(e),
                    None => Destino::Nueva {
                        nombre: nombre.clone(),
                        tipo: if base.is_some() && tipos[i] == TipoProp::Titulo {
                            TipoProp::Texto
                        } else {
                            tipos[i]
                        },
                    },
                };
                ColumnaPrevia {
                    indice: i,
                    nombre: nombre.clone(),
                    tipo_sugerido: tipos[i],
                    ejemplos: celdas
                        .iter()
                        .filter(|s| !en_blanco(s))
                        .take(5)
                        .map(|s| s.to_string())
                        .collect(),
                    vacias: celdas.iter().filter(|s| en_blanco(s)).count(),
                    destino,
                }
            })
            .collect();
        VistaPrevia {
            columnas,
            filas: t.filas.iter().take(Self::FILAS).cloned().collect(),
            total: t.filas.len(),
        }
    }

    pub fn destinos(&self) -> Vec<Destino> {
        self.columnas.iter().map(|c| c.destino.clone()).collect()
    }
}

/// Las decisiones del asistente (§8.4, paso 3).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlanDeImportacion {
    pub destinos: Vec<Destino>,
    pub clave: Option<usize>,
    pub nombre_base: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CeldaSinConvertir {
    pub fila: usize,
    pub columna: usize,
    pub texto: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorDeImportacion {
    DemasiadasFilas,
    DemasiadasColumnas,
    Vacia,
    NoSePudoEscribir,
    SinPermiso,
    Cancelada,
}

/// El informe final (§8.4, paso 4).
#[derive(Clone, Debug, PartialEq)]
pub struct InformeDeImportacion {
    pub base: Option<IdBase>,
    pub creadas: usize,
    pub actualizadas: usize,
    pub sin_convertir: Vec<CeldaSinConvertir>,
    pub total_sin_convertir: usize,
    pub propiedades_nuevas: usize,
    pub error: Option<ErrorDeImportacion>,
    /// Las filas creadas, en el orden de la tabla.
    pub filas_creadas: Vec<IdFila>,
}

impl InformeDeImportacion {
    fn fallo(base: Option<IdBase>, e: ErrorDeImportacion) -> Self {
        InformeDeImportacion {
            base,
            creadas: 0,
            actualizadas: 0,
            sin_convertir: Vec::new(),
            total_sin_convertir: 0,
            propiedades_nuevas: 0,
            error: Some(e),
            filas_creadas: Vec::new(),
        }
    }

    pub fn ok(&self) -> bool {
        self.error.is_none()
    }
}

/// Lo preparado: el esquema de la base nueva (si lo es), el lote y el
/// informe sin escribir.
#[derive(Clone, Debug)]
pub struct Preparado {
    pub esquema_nuevo: Option<Base>,
    pub lote: Vec<Operacion>,
    pub informe: InformeDeImportacion,
}

pub const MAX_FILAS: usize = 50_000;
pub const MAX_COLUMNAS: usize = 200;
pub const MAX_INFORME: usize = 200;

fn colores() -> Vec<Color> {
    let mut v: Vec<Color> = Color::TODOS
        .iter()
        .copied()
        .filter(|c| *c != Color::Gris)
        .collect();
    v.push(Color::Gris);
    v
}

/// El importador. `nombre_antes`: «(antes) %s» traducido; `nombre_vista`:
/// el de la vista de tabla de una coleccion nueva.
pub struct Importador {
    azar: Azar,
    pub zona: String,
    pub nombre_antes: Box<dyn Fn(&str) -> String>,
    pub nombre_vista: String,
}

impl Default for Importador {
    fn default() -> Self {
        Importador::new(0x1d2c_3b4a)
    }
}

/// Lo que se va creando de opciones nuevas, por propiedad.
#[derive(Default)]
struct OpcionesNuevas {
    nuevas: BTreeMap<IdProp, Vec<Opcion>>,
    por_nombre: HashMap<IdProp, HashMap<String, IdOpcion>>,
    usadas: HashSet<String>,
}

impl OpcionesNuevas {
    fn opcion_de(&mut self, p: &Propiedad, nombre: &str, azar: &mut Azar) -> Option<IdOpcion> {
        let mapa = self.por_nombre.entry(p.id.clone()).or_insert_with(|| {
            let mut m = HashMap::new();
            if let Some(o) = p.opciones() {
                for x in o.vivas() {
                    m.entry(clave(&x.nombre)).or_insert_with(|| x.id.clone());
                }
            }
            m
        });
        let k = clave(nombre);
        if k.is_empty() {
            return None;
        }
        if let Some(id) = mapa.get(&k) {
            return Some(id.clone());
        }
        let lista = self.nuevas.entry(p.id.clone()).or_default();
        let previas = p.opciones().map(|o| o.opciones.as_slice()).unwrap_or(&[]);
        if previas.len() + lista.len() >= 500 {
            return None;
        }
        let ultima = previas
            .iter()
            .map(|o| &o.orden)
            .chain(lista.iter().map(|o| &o.orden))
            .max()
            .cloned();
        let id = loop {
            let s = id_al_azar(azar, 6);
            if self.usadas.insert(s.clone()) {
                break IdOpcion::new(s);
            }
        };
        let colores = colores();
        let mut o = Opcion::nueva(
            id.as_str(),
            nombre.trim(),
            colores[(previas.len() + lista.len()) % colores.len()],
            orden::despues(ultima.as_ref()).as_str(),
            (p.tipo == TipoProp::Estado).then_some(GrupoEstado::PorHacer),
        );
        o.id = id.clone();
        lista.push(o);
        mapa.insert(k, id.clone());
        Some(id)
    }
}

fn con_opciones(p: &Propiedad, nuevas: Option<&Vec<Opcion>>) -> Propiedad {
    let Some(nuevas) = nuevas.filter(|n| !n.is_empty()) else {
        return p.clone();
    };
    let ConfigProp::Opciones(cfg) = &p.config else {
        return p.clone();
    };
    let mut q = p.clone();
    let mut o = cfg.clone();
    o.opciones.extend(nuevas.iter().cloned());
    q.config = ConfigProp::Opciones(o);
    q
}

/// Las celdas no vacias de la columna `c`, repartidas (como mucho ~2.000).
fn muestra(filas: &[Vec<String>], c: usize) -> Vec<&str> {
    let paso = (filas.len() / detector_de_tipos::MUESTRA).max(1);
    filas
        .iter()
        .step_by(paso)
        .filter_map(|f| f.get(c).map(String::as_str).filter(|s| !en_blanco(s)))
        .collect()
}

impl Importador {
    pub fn new(semilla: u64) -> Importador {
        Importador {
            azar: Azar::new(semilla),
            zona: "UTC".into(),
            nombre_antes: Box::new(|n| format!("(antes) {n}")),
            nombre_vista: "Todos".into(),
        }
    }

    /// Prepara la importacion sin escribir. `base`/`filas`: la coleccion de
    /// destino y sus filas (nulas = una nueva). `progreso`: de 0 a 1;
    /// devuelve `false` para cancelar (se mira cada 500 filas).
    pub fn preparar(
        &mut self,
        leida: &TablaLeida,
        plan: &PlanDeImportacion,
        base: Option<&Base>,
        filas: Option<&InstantaneaFilas>,
        progreso: &mut dyn FnMut(f32) -> bool,
    ) -> Preparado {
        let t = &leida.tabla;
        let fallo = |e| Preparado {
            esquema_nuevo: None,
            lote: Vec::new(),
            informe: InformeDeImportacion::fallo(base.map(|b| b.id.clone()), e),
        };
        if t.filas.len() > MAX_FILAS {
            return fallo(ErrorDeImportacion::DemasiadasFilas);
        }
        if t.cabeceras.len() > MAX_COLUMNAS {
            return fallo(ErrorDeImportacion::DemasiadasColumnas);
        }
        if t.cabeceras.is_empty() {
            return fallo(ErrorDeImportacion::Vacia);
        }
        let id_base = base
            .map(|b| b.id.clone())
            .unwrap_or_else(|| IdBase::new("importacion"));
        let existentes: &[Propiedad] = base.map(|b| b.propiedades.as_slice()).unwrap_or(&[]);
        let mut ids_usados: HashSet<String> = existentes
            .iter()
            .map(|p| p.id.as_str().to_string())
            .collect();
        let azar = &mut self.azar;
        let mut nuevo_id = |azar: &mut Azar| loop {
            let s = id_al_azar(azar, 6);
            if ids_usados.insert(s.clone()) {
                break IdProp::new(s);
            }
        };
        let mut ops = OpcionesNuevas::default();
        for p in existentes {
            if let Some(o) = p.opciones() {
                for x in &o.opciones {
                    ops.usadas.insert(x.id.as_str().to_string());
                }
            }
        }

        // 1. Las propiedades de destino de cada columna.
        let n = t.cabeceras.len();
        let destinos: Vec<Destino> = (0..n)
            .map(|i| plan.destinos.get(i).cloned().unwrap_or(Destino::Ignorar))
            .collect();
        let lectores: Vec<LectorDeCeldas> = (0..n)
            .map(|c| {
                LectorDeCeldas::para_columna(&muestra(&t.filas, c), leida.decimal, leida.orden)
            })
            .collect();
        let mut orden_ultimo: Option<Orden> = existentes
            .iter()
            .filter(|p| p.borrada.is_none())
            .map(|p| p.orden.clone())
            .max();
        let mut nuevas: Vec<Propiedad> = Vec::new();
        let mut por_columna: Vec<Option<Propiedad>> = vec![None; n];
        let mut hay_titulo = existentes
            .iter()
            .any(|p| p.tipo == TipoProp::Titulo && p.borrada.is_none());
        for (c, d) in destinos.iter().enumerate() {
            match d {
                Destino::Ignorar => {}
                Destino::Existente(id) => {
                    por_columna[c] = existentes
                        .iter()
                        .find(|p| &p.id == id)
                        .filter(|p| !p.tipo.es_calculado())
                        .cloned();
                }
                Destino::Nueva { nombre, tipo } => {
                    let mut tipo = *tipo;
                    if tipo == TipoProp::Titulo && hay_titulo {
                        tipo = TipoProp::Texto;
                    }
                    if tipo.es_calculado() {
                        continue;
                    }
                    if tipo == TipoProp::Titulo {
                        hay_titulo = true;
                    }
                    let o = orden::despues(orden_ultimo.as_ref());
                    orden_ultimo = Some(o.clone());
                    let nombre = if en_blanco(nombre) {
                        t.cabeceras[c].clone()
                    } else {
                        nombre.clone()
                    };
                    let p = Propiedad::nueva(
                        nuevo_id(azar),
                        &nombre,
                        tipo,
                        config_para(tipo, &t.filas, c, &lectores[c]),
                        o,
                    );
                    nuevas.push(p.clone());
                    por_columna[c] = Some(p);
                }
            }
        }
        // Una coleccion nueva siempre tiene titulo: si ninguna columna lo
        // es, la primera que vaya a texto pasa a serlo.
        if base.is_none() && !hay_titulo {
            let i = por_columna
                .iter()
                .position(|p| p.as_ref().is_some_and(|p| p.tipo == TipoProp::Texto));
            if let Some(i) = i {
                let mut p = por_columna[i].clone().expect("columna");
                p.tipo = TipoProp::Titulo;
                p.config = ConfigProp::Ninguna;
                if let Some(x) = nuevas.iter_mut().find(|x| x.id == p.id) {
                    *x = p.clone();
                }
                por_columna[i] = Some(p);
            } else {
                let o = orden::antes(nuevas.iter().map(|p| &p.orden).min());
                orden_ultimo = Some(o.clone());
                nuevas.insert(
                    0,
                    Propiedad::nueva(
                        nuevo_id(azar),
                        t.cabeceras.first().map(String::as_str).unwrap_or(""),
                        TipoProp::Titulo,
                        ConfigProp::Ninguna,
                        o,
                    ),
                );
            }
        }

        // 3. Las filas.
        let mut ctx = ContextoDeValidacion::nuevo(id_base.clone());
        ctx.chat_de_la_base = base.map(|b| b.chat.clone());
        ctx.zona = self.zona.clone();
        ctx.permitir_id = true;
        let clave_col = plan
            .clave
            .filter(|&c| por_columna.get(c).is_some_and(Option::is_some));
        let mut existentes_por_clave: HashMap<String, IdFila> = HashMap::new();
        if let (Some(k), Some(filas)) = (clave_col, filas) {
            let p = por_columna[k].as_ref().expect("clave");
            for i in 0..filas.tamano() {
                let f = filas.fila_en(i);
                let tk = texto_clave(f.valores.get(&p.id), p);
                if !tk.is_empty() {
                    existentes_por_clave
                        .entry(tk)
                        .or_insert_with(|| f.id.clone());
                }
            }
        }
        let mut sin_convertir = Vec::new();
        let mut total_sin = 0;
        let mut fallidas_por_columna = vec![0usize; n];
        let mut crear: Vec<BTreeMap<IdProp, Valor>> = Vec::new();
        let mut actualizar: Vec<(IdFila, BTreeMap<IdProp, Valor>)> = Vec::new();
        let mut antes_por_fila: Vec<BTreeMap<usize, String>> = Vec::new();
        // ≥ 0: crear[i]; < 0: actualizar[-i-1].
        let mut destino_de_fila: Vec<i64> = Vec::new();
        let total = t.filas.len().max(1) as f32;
        for (r, fila) in t.filas.iter().enumerate() {
            if r % 500 == 0 && !progreso(r as f32 / total) {
                return fallo(ErrorDeImportacion::Cancelada);
            }
            let mut valores = BTreeMap::new();
            let mut fallidas = BTreeMap::new();
            for c in 0..n {
                let Some(p) = &por_columna[c] else { continue };
                let texto = fila.get(c).map(String::as_str).unwrap_or("");
                if en_blanco(texto) {
                    continue;
                }
                let v = convertir(texto, p, &lectores[c], &mut |nombre| {
                    ops.opcion_de(p, nombre, azar)
                });
                let ok = v.as_ref().and_then(|v| {
                    match validacion::validar(
                        &con_opciones(p, ops.nuevas.get(&p.id)),
                        Some(v),
                        &ctx,
                    ) {
                        Validacion::Ok { valor, .. } => valor,
                        Validacion::Rechazo(_) => None,
                    }
                });
                if let Some(ok) = ok {
                    valores.insert(p.id.clone(), ok);
                } else if !matches!(v, Some(Valor::Casilla(false))) {
                    total_sin += 1;
                    fallidas_por_columna[c] += 1;
                    fallidas.insert(c, texto.to_string());
                    if sin_convertir.len() < MAX_INFORME {
                        sin_convertir.push(CeldaSinConvertir {
                            fila: r,
                            columna: c,
                            texto: texto.to_string(),
                        });
                    }
                }
            }
            let existente = clave_col.and_then(|k| {
                let p = por_columna[k].as_ref().expect("clave");
                existentes_por_clave.get(&texto_clave(valores.get(&p.id), p))
            });
            if let Some(f) = existente {
                destino_de_fila.push(-(actualizar.len() as i64 + 1));
                actualizar.push((f.clone(), valores));
            } else {
                destino_de_fila.push(crear.len() as i64);
                crear.push(valores);
            }
            antes_por_fila.push(fallidas);
        }
        progreso(1.0);

        // 4. Lo que no se pudo convertir, en «(antes) Nombre» (oculta).
        let mut antes_de: HashMap<usize, Propiedad> = HashMap::new();
        for c in 0..n {
            if fallidas_por_columna[c] == 0 {
                continue;
            }
            let Some(p) = &por_columna[c] else { continue };
            let previo = orden_ultimo
                .clone()
                .or_else(|| nuevas.iter().map(|x| x.orden.clone()).max());
            let o = orden::despues(previo.as_ref());
            orden_ultimo = Some(o.clone());
            let mut a = Propiedad::nueva(
                nuevo_id(azar),
                &(self.nombre_antes)(&p.nombre),
                TipoProp::Texto,
                ConfigProp::texto(),
                o,
            );
            a.oculta = true;
            nuevas.push(a.clone());
            antes_de.insert(c, a);
        }
        for (i, d) in destino_de_fila.iter().enumerate() {
            let f = &antes_por_fila[i];
            if f.is_empty() {
                continue;
            }
            let destino = if *d >= 0 {
                &mut crear[*d as usize]
            } else {
                &mut actualizar[(-*d - 1) as usize].1
            };
            for (c, s) in f {
                if let Some(a) = antes_de.get(c) {
                    destino.insert(a.id.clone(), Valor::Texto(s.clone()));
                }
            }
        }

        // 5. El lote.
        let con_ops: Vec<Propiedad> = nuevas
            .iter()
            .map(|p| con_opciones(p, ops.nuevas.get(&p.id)))
            .collect();
        let mut lote = Vec::new();
        let esquema_nuevo = if base.is_none() {
            Some(self.esquema_de(&plan.nombre_base, &con_ops))
        } else {
            None
        };
        if let Some(b) = base {
            for p in &con_ops {
                lote.push(Operacion::EditarEsquema {
                    base: b.id.clone(),
                    cambio: CambioEsquema::PonerPropiedad(Box::new(p.clone())),
                });
            }
            for (pid, lista) in &ops.nuevas {
                if existentes.iter().any(|p| &p.id == pid) {
                    for o in lista {
                        lote.push(Operacion::EditarEsquema {
                            base: b.id.clone(),
                            cambio: CambioEsquema::PonerOpcion(pid.clone(), o.clone()),
                        });
                    }
                }
            }
        }
        let creadas = crear.len();
        for v in crear {
            lote.push(Operacion::crear_fila(id_base.clone(), v, Vec::new()));
        }
        let mut actualizadas = 0;
        for (f, v) in actualizar {
            let antes = filas.and_then(|x| x.fila(&f));
            let mut cambio = false;
            for (p, x) in v {
                if antes.and_then(|a| a.valores.get(&p)) != Some(&x) {
                    lote.push(Operacion::PonerValor {
                        base: id_base.clone(),
                        fila: f.clone(),
                        prop: p,
                        v: Some(x),
                    });
                    cambio = true;
                }
            }
            if cambio {
                actualizadas += 1;
            }
        }
        Preparado {
            esquema_nuevo,
            lote,
            informe: InformeDeImportacion {
                base: base.map(|b| b.id.clone()),
                creadas,
                actualizadas,
                sin_convertir,
                total_sin_convertir: total_sin,
                propiedades_nuevas: nuevas.len(),
                error: None,
                filas_creadas: Vec::new(),
            },
        }
    }

    /// Prepara y escribe. Coleccion nueva: `crear_base` con el esquema como
    /// plantilla y un lote con las filas; existente, un solo lote.
    /// `dentro_de`: la pagina donde vive la coleccion nueva.
    #[allow(clippy::too_many_arguments)]
    pub fn importar(
        &mut self,
        repo: &mut dyn RepositorioDeBases,
        leida: &TablaLeida,
        plan: &PlanDeImportacion,
        destino: Option<&IdBase>,
        dentro_de: Option<IdFila>,
        etiqueta: &str,
        progreso: &mut dyn FnMut(f32) -> bool,
    ) -> InformeDeImportacion {
        let base = destino.and_then(|d| repo.base(d));
        if destino.is_some() && base.is_none() {
            return InformeDeImportacion::fallo(
                destino.cloned(),
                ErrorDeImportacion::NoSePudoEscribir,
            );
        }
        let filas = destino.map(|d| repo.filas(d));
        let p = self.preparar(leida, plan, base.as_ref(), filas.as_ref(), &mut |x| {
            progreso(x * 0.6)
        });
        if !p.informe.ok() {
            return p.informe;
        }
        if !progreso(0.6) {
            return InformeDeImportacion::fallo(base.map(|b| b.id), ErrorDeImportacion::Cancelada);
        }
        let id = match &base {
            None => {
                let e = p.esquema_nuevo.clone().expect("esquema");
                repo.crear_base(
                    &e.nombre.clone(),
                    dentro_de,
                    Some(&PlantillaDeBase {
                        id: "importacion".into(),
                        nombre: e.nombre.clone(),
                        esquema: e,
                        filas_de_ejemplo: Vec::new(),
                    }),
                )
            }
            Some(b) => b.id.clone(),
        };
        let lote: Vec<Operacion> = p.lote.into_iter().map(|o| cambiar_base(o, &id)).collect();
        let mut informe = p.informe;
        informe.base = Some(id.clone());
        if !lote.is_empty() {
            match repo.aplicar(&Operacion::Lote {
                base: id,
                ops: lote,
                etiqueta: etiqueta.into(),
            }) {
                Ok(a) => informe.filas_creadas = a.creadas,
                Err(e) => {
                    informe.error = Some(if e.codigo == CodigoDeError::SinPermiso {
                        ErrorDeImportacion::SinPermiso
                    } else {
                        ErrorDeImportacion::NoSePudoEscribir
                    });
                    return informe;
                }
            }
        }
        progreso(1.0);
        informe
    }

    /// El esquema de una coleccion nueva: las propiedades y una vista de
    /// tabla con todas las que se ven.
    pub fn esquema_de(&mut self, nombre: &str, props: &[Propiedad]) -> Base {
        let mut visibles: Vec<&Propiedad> = props.iter().filter(|p| !p.oculta).collect();
        visibles.sort_by(|a, b| a.orden.cmp(&b.orden));
        let vista = Vista {
            id: IdVista::new(id_al_azar(&mut self.azar, 6)),
            nombre: self.nombre_vista.clone(),
            tipo: TipoVista::Tabla,
            orden: orden::primera(),
            filtro: None,
            ordenes: Vec::new(),
            agrupar: None,
            subagrupar: None,
            visibles: visibles
                .iter()
                .map(|p| ColumnaVisible::de(p.id.clone()))
                .collect(),
            calculos: BTreeMap::new(),
            opciones: OpcionesVista::tabla(),
            plantilla_por_defecto: None,
            manual: BTreeMap::new(),
            borrada: None,
            resto: None,
        };
        Base {
            id: IdBase::new("importacion"),
            nombre: nombre.into(),
            icono: None,
            chat: String::new(),
            propiedades: props.to_vec(),
            vistas: vec![vista],
            plantillas: Vec::new(),
            reglas: Vec::new(),
            dentro_de: None,
            permisos: Permisos::default(),
            fuente: None,
            resto: Vec::new(),
            resto_cabecera: None,
            formato: FORMATO_ACTUAL,
            descripcion: None,
            en_papelera: None,
        }
    }
}

fn cambiar_base(o: Operacion, id: &IdBase) -> Operacion {
    match o {
        Operacion::CrearFila {
            valores,
            cuerpo,
            plantilla,
            id: f,
            marca,
            padre,
            ..
        } => Operacion::CrearFila {
            base: id.clone(),
            valores,
            cuerpo,
            plantilla,
            id: f,
            marca,
            padre,
        },
        Operacion::PonerValor { fila, prop, v, .. } => Operacion::PonerValor {
            base: id.clone(),
            fila,
            prop,
            v,
        },
        Operacion::EditarEsquema { cambio, .. } => Operacion::EditarEsquema {
            base: id.clone(),
            cambio,
        },
        otra => otra,
    }
}

fn config_para(
    tipo: TipoProp,
    filas: &[Vec<String>],
    c: usize,
    lector: &LectorDeCeldas,
) -> ConfigProp {
    match tipo {
        TipoProp::Texto => ConfigProp::texto(),
        TipoProp::Numero => {
            let m = muestra(filas, c);
            let ns: Vec<_> = m.iter().filter_map(|s| lector.numero(s)).collect();
            let pct = m.iter().any(|s| s.trim().ends_with('%'));
            let dec = ns.iter().map(|n| n.escala().max(0)).max().unwrap_or(0);
            let (formato, decimales) = if pct {
                (FormatoNumero::Porcentaje, (dec - 2).clamp(0, 4))
            } else if dec == 0 {
                (FormatoNumero::Entero, 0)
            } else {
                (FormatoNumero::Decimal, dec.min(6))
            };
            let mut cfg = ConfigProp::numero(formato);
            if let ConfigProp::Numero { decimales: d, .. } = &mut cfg {
                *d = decimales;
            }
            cfg
        }
        TipoProp::Seleccion | TipoProp::Multi | TipoProp::Estado => {
            ConfigProp::Opciones(Opciones::de(Vec::new()))
        }
        TipoProp::Fecha => {
            let fs: Vec<_> = muestra(filas, c)
                .iter()
                .filter_map(|s| lector.fecha_o_rango(s))
                .collect();
            ConfigProp::fecha(
                fs.iter().any(|(a, _)| a.hora.is_some()),
                fs.iter().any(|(_, b)| b.is_some()),
            )
        }
        TipoProp::Persona => ConfigProp::Persona {
            varias: muestra(filas, c).iter().any(|s| elementos_de(s).len() > 1),
        },
        TipoProp::Archivos => ConfigProp::archivos(),
        TipoProp::Id => ConfigProp::id("", 3),
        _ => ConfigProp::Ninguna,
    }
}

/// El texto de una celda como valor de `p` (sin validar). `None` = no se
/// entiende. `opcion`: el id de la opcion de ese nombre (la crea si falta).
pub fn convertir(
    texto: &str,
    p: &Propiedad,
    lector: &LectorDeCeldas,
    opcion: &mut dyn FnMut(&str) -> Option<IdOpcion>,
) -> Option<Valor> {
    let s = texto.replace("\r\n", "\n").replace('\r', "\n");
    match p.tipo {
        TipoProp::Titulo => Some(Valor::Texto(s.replace('\n', " ").trim().to_string())),
        TipoProp::Texto | TipoProp::Telefono => {
            Some(Valor::Texto(s.trim_matches('\n').to_string()))
        }
        TipoProp::Url | TipoProp::Correo => Some(Valor::Texto(s.trim().to_string())),
        TipoProp::Lugar => Some(Valor::Texto(crate::lugar::LugarDeMapa::leer(&s).texto())),
        TipoProp::Numero => lector.numero(&s).map(Valor::Numero),
        TipoProp::Fecha => {
            let (a, b) = lector.fecha_o_rango(s.trim())?;
            let (sin_hora, rango) = match &p.config {
                ConfigProp::Fecha {
                    con_hora, rango, ..
                } => (!con_hora, *rango),
                _ => (false, true),
            };
            let aj = |i: Instante| if sin_hora { Instante::dia(i.fecha) } else { i };
            Some(Valor::Fecha {
                inicio: aj(a),
                fin: b.map(aj).filter(|_| rango),
            })
        }
        TipoProp::Casilla => lector.si_no(&s).map(Valor::Casilla),
        TipoProp::Seleccion | TipoProp::Estado => opcion(s.trim()).map(Valor::Opcion),
        TipoProp::Multi => {
            let mut ids = std::collections::BTreeSet::new();
            for e in elementos_de(&s) {
                ids.insert(opcion(&e)?);
            }
            (!ids.is_empty()).then_some(Valor::Opciones(ids))
        }
        TipoProp::Persona => {
            let nombres = elementos_de(&s);
            (!nombres.is_empty()).then(|| {
                Valor::Personas(
                    nombres
                        .iter()
                        .map(|n| RefPersona::nueva(&format!("nom:{n}"), n))
                        .collect(),
                )
            })
        }
        TipoProp::Archivos => {
            let urls: Vec<&str> = s
                .split(['\n', ',', ' '])
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .collect();
            if urls.is_empty() || urls.iter().any(|u| !lector.es_url(u)) {
                return None;
            }
            Some(Valor::Archivos(
                urls.iter()
                    .map(|u| {
                        RefArchivo::Enlace(if u.starts_with("www.") {
                            format!("https://{u}")
                        } else {
                            u.to_string()
                        })
                    })
                    .collect(),
            ))
        }
        TipoProp::Id => {
            let cifras: String = s.chars().filter(char::is_ascii_digit).collect();
            let n = lector.numero(&cifras)?;
            n.texto_plano().parse::<i64>().ok().map(Valor::Ident)
        }
        _ => None,
    }
}

fn texto_clave(v: Option<&Valor>, p: &Propiedad) -> String {
    match v {
        None => String::new(),
        Some(Valor::Texto(s)) => clave(s),
        Some(Valor::Numero(n)) => n.sin_ceros().texto_plano(),
        Some(Valor::Opcion(id)) => p
            .opciones()
            .and_then(|o| o.opcion(id))
            .map(|o| clave(&o.nombre))
            .unwrap_or_else(|| id.as_str().to_string()),
        Some(Valor::Fecha { inicio, .. }) => format!("{inicio:?}"),
        Some(Valor::Ident(n)) => n.to_string(),
        Some(otro) => format!("{otro:?}"),
    }
}
