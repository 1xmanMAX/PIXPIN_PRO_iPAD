//! **La geometria**: de cada producto (muro, losa, ventana…) sus mallas de
//! triangulos, listas para pintar.
//!
//! - Se entrega elemento a elemento ([`Modelo::geometria`]), planta por planta
//!   de abajo arriba, para que un visor muestre el edificio mientras se lee.
//! - Las formas repetidas (`IfcMappedItem`: cada ventana igual de una familia)
//!   se triangulan una vez y se entregan como instancias de la misma malla
//!   con su matriz ([`Instancia::compartida`]).
//! - Con la feature `hilos` se reparte entre varios hilos; el orden de
//!   entrega es el mismo que en un hilo.
//! - Lo que no se sabe dibujar se cuenta en [`Resumen::sin_soporte`] (por
//!   tipo) y se sigue con lo demas.

mod avanzado;
mod coser;
mod csg;
mod curvas;
pub(crate) mod dispersion;
mod huecos;
pub(crate) mod malla;
pub(crate) mod mat;
mod perfiles;
mod solidos;
mod triangular;

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use malla::Constructor;
pub use malla::Malla;
use mat::M4;

use crate::esquema;
use crate::modelo::Modelo;
use crate::step::Valor;

/// Como triangular.
#[derive(Debug, Clone)]
pub struct Opciones {
    /// Restar los huecos (`IfcRelVoidsElement`) a muros y losas.
    pub restar_huecos: bool,
    /// Entregar tambien los `IfcOpeningElement` como elementos.
    pub incluir_huecos: bool,
    /// Entregar los `IfcSpace` (volumenes de aire).
    pub incluir_espacios: bool,
    /// Segmentos de un circulo completo.
    pub segmentos_circulo: u32,
    /// Lados de la seccion de un tubo (`IfcSweptDiskSolid`: armaduras,
    /// barandas). Con 12 cada cara dobla justo 30°, que es el angulo con el
    /// que los visores deciden que hay arista: una armadura se llenaba de
    /// rayas a lo largo (10 509 aristas en la muestra de buildingSMART; con
    /// 14 lados, 1 100). Por eso 14; con menos de 13 vuelven las rayas.
    pub segmentos_tubo: u32,
    /// Hilos (0 = los que tenga la maquina). Sin la feature `hilos`, uno.
    pub hilos: usize,
    /// Tope de triangulos por elemento (lo que pase se corta).
    pub max_triangulos_elemento: usize,
    /// Un operando con mas triangulos que esto no se recorta (las booleanas
    /// crecen mucho con mallas grandes).
    pub max_triangulos_csg: usize,
    /// Profundidad maxima de items anidados (booleanas, formas mapeadas).
    pub profundidad: u32,
    /// Dar las coordenadas relativas a la colocacion del `IfcSite` (sin su
    /// giro ni su desplazamiento): util con modelos georreferenciados, cuyas
    /// coordenadas absolutas no caben bien en un f32.
    pub relativo_al_sitio: bool,
    /// Calcular ya, en los hilos que triangulan, las aristas de cada
    /// elemento con este angulo (ver [`GeometriaElemento::aristas`]): quien
    /// recibe los elementos las toma hechas con
    /// [`GeometriaElemento::tomar_aristas`]. Las de una forma compartida
    /// colocada sin deformar se calculan una vez y se colocan en cada
    /// elemento.
    pub aristas: Option<f32>,
    /// Entregar cada instancia ya puesta en el mundo, calculada en los
    /// hilos (ver [`Instancia::en_el_mundo`] y [`Instancia::tomar_mundo`]).
    pub en_el_mundo: bool,
}

impl Default for Opciones {
    fn default() -> Self {
        Opciones {
            restar_huecos: true,
            incluir_huecos: false,
            incluir_espacios: true,
            segmentos_circulo: 24,
            segmentos_tubo: 14,
            hilos: 0,
            max_triangulos_elemento: 2_000_000,
            max_triangulos_csg: 20_000,
            profundidad: 32,
            relativo_al_sitio: false,
            aristas: None,
            en_el_mundo: false,
        }
    }
}

/// Una malla colocada en el mundo.
#[derive(Debug, Clone)]
pub struct Instancia {
    /// El id de la malla: el mismo en todas las instancias de una forma
    /// compartida (unico en todo el modelo).
    pub malla_id: u32,
    pub malla: Arc<Malla>,
    /// La malla es de un `IfcRepresentationMap` y la usan otros elementos.
    pub compartida: bool,
    /// De las coordenadas de la malla al mundo, en metros, por columnas.
    pub matriz: [f64; 16],
    /// RGBA (0..1): el del estilo, el del material o uno por tipo.
    pub color: [f32; 4],
    /// La malla ya en el mundo, si se pidio con [`Opciones::en_el_mundo`].
    mundo: Option<MallaMundo>,
}

/// La geometria de un elemento.
#[derive(Debug, Clone)]
pub struct GeometriaElemento {
    pub id: u32,
    pub tipo: String,
    pub global_id: String,
    pub nombre: String,
    /// La planta (`IfcBuildingStorey`) donde esta.
    pub planta: Option<u32>,
    pub instancias: Vec<Instancia>,
    /// En el mundo, en metros: `[xmin, ymin, zmin, xmax, ymax, zmax]`.
    pub caja: Option<[f64; 6]>,
    pub triangulos: usize,
    /// Las aristas ya calculadas (con su angulo), si se pidio con
    /// [`Opciones::aristas`].
    aristas_hechas: Option<(f32, Vec<[[f64; 3]; 2]>)>,
}

/// Lo que paso al triangular todo el modelo.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Resumen {
    pub elementos: usize,
    pub con_geometria: usize,
    pub triangulos: usize,
    /// Mallas distintas entregadas (las compartidas cuentan una vez).
    pub mallas: usize,
    pub mallas_compartidas: usize,
    pub instancias: usize,
    pub huecos_restados: usize,
    pub huecos_sin_restar: usize,
    /// Triangulos repetidos o sin area que traia el archivo y se quitaron.
    pub triangulos_repetidos: usize,
    /// Lados de triangulo partidos para cerrar juntas en T y rajas entre
    /// caras que el archivo trae trianguladas por separado.
    pub lados_cosidos: usize,
    /// Tipos de geometria que no se saben dibujar, con cuantas veces aparecen.
    pub sin_soporte: BTreeMap<String, usize>,
    /// Otros avisos (recortes por tope, booleanas abandonadas…).
    pub avisos: BTreeMap<String, usize>,
}

/// Los avisos de un hilo.
#[derive(Debug, Default)]
pub(crate) struct Notas {
    pub sin_soporte: BTreeMap<String, usize>,
    pub avisos: BTreeMap<String, usize>,
    pub huecos_restados: usize,
    pub huecos_sin_restar: usize,
    pub repetidos: usize,
    pub cosidos: usize,
}

impl Notas {
    pub fn sin_soporte(&mut self, t: &str) {
        *self.sin_soporte.entry(t.to_owned()).or_default() += 1;
    }
    pub fn aviso(&mut self, t: &str) {
        *self.avisos.entry(t.to_owned()).or_default() += 1;
    }
    fn juntar(&mut self, o: Notas) {
        for (k, v) in o.sin_soporte {
            *self.sin_soporte.entry(k).or_default() += v;
        }
        for (k, v) in o.avisos {
            *self.avisos.entry(k).or_default() += v;
        }
        self.huecos_restados += o.huecos_restados;
        self.huecos_sin_restar += o.huecos_sin_restar;
        self.repetidos += o.repetidos;
        self.cosidos += o.cosidos;
    }
}

/// Una malla de una forma compartida, con su matriz dentro de la forma.
#[derive(Debug, Clone)]
struct Pieza {
    id: u32,
    malla: Arc<Malla>,
    m: M4,
}

/// Una forma compartida (`IfcRepresentationMap`), ya triangulada.
#[derive(Debug, Default)]
struct Forma {
    piezas: Vec<Pieza>,
}

/// Una arista: sus dos puntos.
type Arista = [[f64; 3]; 2];

/// Lo que comparten los hilos: las formas ya trianguladas y los ids.
#[derive(Default)]
struct Compartido {
    /// Lo que se aplica antes de la escala (la inversa del sitio, si se pidio).
    base: M4,
    formas: Mutex<HashMap<u32, Arc<Forma>>>,
    /// Las aristas de cada malla compartida, en sus coordenadas (ver
    /// [`rematar`]).
    aristas: Mutex<HashMap<u32, Arc<Vec<Arista>>>>,
    siguiente_malla: AtomicU32,
    notas: Mutex<Notas>,
}

impl Compartido {
    fn id_nuevo(&self) -> u32 {
        self.siguiente_malla.fetch_add(1, Ordering::Relaxed)
    }
}

/// Lo que un lector recuerda del modelo (las colocaciones ya encadenadas y
/// los colores de cada item), para pasarlo de un elemento al siguiente.
#[derive(Default)]
struct Cache {
    /// De que modelo es (la direccion de sus bytes).
    de: usize,
    colocaciones: dispersion::Mapa<u32, M4>,
    colores: dispersion::Mapa<u32, Option<[f32; 4]>>,
}

/// El trabajo preparado: que productos, en que orden y en que planta.
pub struct Trabajo {
    productos: Vec<u32>,
    planta_de: HashMap<u32, u32>,
    compartido: Compartido,
    opciones: Opciones,
    /// Las caches de quienes llaman a [`Trabajo::procesar`]: una por hilo
    /// que este procesando a la vez (antes, un lector nuevo y vacio por
    /// elemento: cada muro volvia a subir por toda su cadena de
    /// colocaciones).
    caches: Mutex<Vec<Cache>>,
}

/// Lo que se va obteniendo de un elemento.
#[derive(Default)]
struct Salida {
    propias: Vec<(Constructor, Option<[f32; 4]>)>,
    compartidas: Vec<(Arc<Forma>, M4, Option<[f32; 4]>)>,
}

/// El que lee la geometria (uno por hilo, con sus caches).
pub(crate) struct Lector<'m, 'a> {
    pub m: &'m Modelo<'a>,
    pub op: &'m Opciones,
    pub notas: Notas,
    compartido: &'m Compartido,
    cache: Cache,
    /// Las formas que se estan triangulando en este hilo (contra ciclos).
    en_curso: Vec<u32>,
}

impl<'m, 'a> Lector<'m, 'a> {
    fn nuevo(m: &'m Modelo<'a>, op: &'m Opciones, compartido: &'m Compartido) -> Self {
        Lector {
            m,
            op,
            notas: Notas::default(),
            compartido,
            cache: Cache::default(),
            en_curso: Vec::new(),
        }
    }

    /// Como [`Lector::nuevo`], con lo que ya sabe un hilo de este modelo.
    fn con_cache(
        m: &'m Modelo<'a>,
        op: &'m Opciones,
        compartido: &'m Compartido,
        mut cache: Cache,
    ) -> Self {
        let de = m.datos().as_ptr() as usize;
        if cache.de != de {
            cache = Cache {
                de,
                ..Cache::default()
            };
        }
        Lector {
            cache,
            ..Lector::nuevo(m, op, compartido)
        }
    }

    /// La matriz de una colocacion (`IfcLocalPlacement` encadenada).
    fn colocacion(&mut self, id: u32, prof: u32) -> M4 {
        if let Some(m) = self.cache.colocaciones.get(&id) {
            return *m;
        }
        if prof > 64 {
            self.notas
                .aviso("cadena de colocaciones demasiado larga o circular");
            return M4::IDENTIDAD;
        }
        let Some((tipo, a)) = self.m.atributos(id) else {
            return M4::IDENTIDAD;
        };
        let padre = |l: &mut Self, v: Option<&Valor<'_>>| {
            v.and_then(Valor::como_ref)
                .map(|p| l.colocacion(p, prof + 1))
                .unwrap_or(M4::IDENTIDAD)
        };
        let m = match tipo {
            "IFCLOCALPLACEMENT" => {
                let p = padre(self, a.first());
                p.por(&self.ejes_de(a.get(1)))
            }
            "IFCLINEARPLACEMENT" => {
                let p = padre(self, a.first());
                match a
                    .get(2)
                    .and_then(Valor::como_ref)
                    .and_then(|c| self.ejes(c))
                {
                    Some(e) => p.por(&e),
                    None => {
                        self.notas.sin_soporte("IFCLINEARPLACEMENT");
                        p
                    }
                }
            }
            "IFCGRIDPLACEMENT" => match self.en_rejilla(&a, prof) {
                Some(m) => m,
                None => {
                    self.notas.sin_soporte("IFCGRIDPLACEMENT");
                    M4::IDENTIDAD
                }
            },
            _ => M4::IDENTIDAD,
        };
        let m = if m.finita() { m } else { M4::IDENTIDAD };
        self.cache.colocaciones.insert(id, m);
        m
    }

    /// `IfcGridPlacement`: el cruce de dos ejes de una rejilla
    /// (`IfcVirtualGridIntersection`, con sus desplazamientos), en el
    /// sistema de la `IfcGrid` duena de los ejes. El eje x local sigue al
    /// primer eje, salvo que se de otra direccion.
    fn en_rejilla(&mut self, a: &[Valor<'_>], prof: u32) -> Option<M4> {
        // IFC 4.3 lleva delante `PlacementRelTo`.
        let (padre, k) = if a.len() >= 3 {
            (a.first().and_then(Valor::como_ref), 1)
        } else {
            (None, 0)
        };
        let cruce = a.get(k)?.como_ref()?;
        let (tc, ac) = self.m.atributos(cruce)?;
        if tc != "IFCVIRTUALGRIDINTERSECTION" {
            return None;
        }
        let ejes: Vec<u32> = ac
            .first()?
            .como_lista()
            .iter()
            .filter_map(Valor::como_ref)
            .collect();
        let (e1, e2) = (*ejes.first()?, *ejes.get(1)?);
        let desp: Vec<f64> = ac
            .get(1)
            .map(|l| l.como_lista().iter().filter_map(Valor::como_real).collect())
            .unwrap_or_default();
        // Cada eje como una recta en planta (un punto y su direccion),
        // corrida a su izquierda lo que diga su desplazamiento.
        let recta = |l: &mut Self, eje: u32, d: f64| -> Option<([f64; 2], [f64; 2])> {
            let (_, ae) = l.m.atributos(eje)?;
            let pts = l.curva(ae.get(1)?.como_ref()?, 0)?;
            let (p, q) = (*pts.first()?, *pts.last()?);
            let mut dir = [q[0] - p[0], q[1] - p[1]];
            if ae.get(2).and_then(Valor::como_logico) == Some(false) {
                dir = [-dir[0], -dir[1]];
            }
            let n = (dir[0] * dir[0] + dir[1] * dir[1]).sqrt();
            if n.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
                return None;
            }
            let dir = [dir[0] / n, dir[1] / n];
            Some(([p[0] - dir[1] * d, p[1] + dir[0] * d], dir))
        };
        let (p1, d1) = recta(self, e1, desp.first().copied().unwrap_or(0.0))?;
        let (p2, d2) = recta(self, e2, desp.get(1).copied().unwrap_or(0.0))?;
        let det = d1[0] * d2[1] - d1[1] * d2[0];
        if det.abs() < 1e-12 {
            return None;
        }
        let t = ((p2[0] - p1[0]) * d2[1] - (p2[1] - p1[1]) * d2[0]) / det;
        let o = [
            p1[0] + d1[0] * t,
            p1[1] + d1[1] * t,
            desp.get(2).copied().unwrap_or(0.0),
        ];
        // La direccion: la que se de (un `IfcDirection`) o la del primer eje.
        let x = a
            .get(k + 1)
            .and_then(Valor::como_ref)
            .filter(|d| self.m.tipo_de(*d) == Some("IFCDIRECTION"))
            .and_then(|d| self.direccion(d))
            .and_then(|v| mat::unitario([v[0], v[1], 0.0]))
            .unwrap_or([d1[0], d1[1], 0.0]);
        let local = M4::de_ejes(x, [-x[1], x[0], 0.0], [0.0, 0.0, 1.0], o);
        // La rejilla duena del primer eje, con su colocacion.
        let rejilla = self.m.ids_de_tipo("IFCGRID").find(|g| {
            self.m.atributos(*g).is_some_and(|(_, ag)| {
                (7..=9).any(|q| {
                    ag.get(q)
                        .is_some_and(|l| l.como_lista().iter().any(|v| v.como_ref() == Some(e1)))
                })
            })
        });
        let base = match padre {
            Some(p) => self.colocacion(p, prof + 1),
            None => rejilla
                .and_then(|g| self.m.entidad(g)?.atributo(5)?.como_ref())
                .map(|p| self.colocacion(p, prof + 1))
                .unwrap_or(M4::IDENTIDAD),
        };
        Some(base.por(&local))
    }

    /// El color del estilo de un item (memorizado).
    fn color_de_item(&mut self, id: u32) -> Option<[f32; 4]> {
        if let Some(c) = self.cache.colores.get(&id) {
            return *c;
        }
        let c = self
            .m
            .relaciones()
            .estilo
            .get(&id)
            .and_then(|&s| self.m.color_de_item_con_estilo(s));
        self.cache.colores.insert(id, c);
        c
    }

    /// Las representaciones de cuerpo de una `IfcProductDefinitionShape`.
    fn cuerpos(&self, forma: u32) -> Vec<u32> {
        let Some(reps) = self.m.entidad(forma).and_then(|e| e.atributo(2)) else {
            return Vec::new();
        };
        let reps: Vec<(u32, String, String)> = reps
            .como_lista()
            .iter()
            .filter_map(Valor::como_ref)
            .filter_map(|r| {
                let e = self.m.entidad(r)?;
                if e.tipo != "IFCSHAPEREPRESENTATION" {
                    return None;
                }
                let id = e
                    .atributo(1)
                    .and_then(|v| v.como_texto())
                    .unwrap_or_default();
                let ty = e
                    .atributo(2)
                    .and_then(|v| v.como_texto())
                    .unwrap_or_default();
                Some((r, id.to_ascii_lowercase(), ty.to_ascii_lowercase()))
            })
            .collect();
        for quiero in ["body", "facetation", "body-fallback", "mesh"] {
            let v: Vec<u32> = reps.iter().filter(|r| r.1 == quiero).map(|r| r.0).collect();
            if !v.is_empty() {
                return v;
            }
        }
        // Sin identificador: las de tipo solido.
        let solidas = [
            "sweptsolid",
            "advancedsweptsolid",
            "brep",
            "advancedbrep",
            "csg",
            "clipping",
            "surfacemodel",
            "tessellation",
            "mappedrepresentation",
            "solidmodel",
        ];
        reps.iter()
            .filter(|r| r.1.is_empty() && solidas.contains(&r.2.as_str()))
            .map(|r| r.0)
            .collect()
    }

    /// Un item de representacion.
    fn item(&mut self, id: u32, color_padre: Option<[f32; 4]>, prof: u32, sal: &mut Salida) {
        if prof > self.op.profundidad {
            self.notas.aviso("items anidados demasiado hondo");
            return;
        }
        let Some(tipo) = self.m.tipo_de(id) else {
            return;
        };
        let color = self.color_de_item(id).or(color_padre);
        // Los teselados, sin leer antes todos sus atributos (ver
        // `caras_indexadas`).
        if matches!(
            tipo,
            "IFCTRIANGULATEDFACESET" | "IFCPOLYGONALFACESET" | "IFCTRIANGULATEDIRREGULARNETWORK"
        ) {
            if let Some(partes) = self.caras_indexadas(id, tipo) {
                for (mut c, col) in partes {
                    self.coser(&mut c);
                    if !c.vacio() {
                        sal.propias.push((c, col.or(color)));
                    }
                }
            }
            return;
        }
        let Some((tipo, a)) = self.m.atributos(id) else {
            return;
        };
        match tipo {
            "IFCMAPPEDITEM" => {
                let Some(mapa) = a.first().and_then(Valor::como_ref) else {
                    return;
                };
                let Some(forma) = self.forma(mapa, prof + 1) else {
                    return;
                };
                let origen = self
                    .m
                    .entidad(mapa)
                    .and_then(|e| e.atributo(0))
                    .and_then(|v| v.como_ref())
                    .and_then(|o| self.ejes(o))
                    .unwrap_or(M4::IDENTIDAD);
                let destino = a
                    .get(1)
                    .and_then(Valor::como_ref)
                    .and_then(|o| self.operador(o))
                    .unwrap_or(M4::IDENTIDAD);
                sal.compartidas.push((forma, destino.por(&origen), color));
            }
            _ => {
                if let Some(c) = self.solido(id, prof) {
                    if !c.vacio() {
                        sal.propias.push((c, color));
                    }
                }
            }
        }
    }

    /// Cose una malla que viene del archivo (ver [`coser`]) y lo anota.
    fn coser(&mut self, c: &mut Constructor) {
        let h = coser::coser(c, self.m.unidades().longitud);
        self.notas.repetidos += h.repetidos;
        self.notas.cosidos += h.partidos;
    }

    /// Un item como una sola malla (para las booleanas o lo que no se comparte).
    fn solido(&mut self, id: u32, prof: u32) -> Option<Constructor> {
        if prof > self.op.profundidad {
            self.notas.aviso("items anidados demasiado hondo");
            return None;
        }
        let tipo = self.m.tipo_de(id)?;
        if matches!(
            tipo,
            "IFCTRIANGULATEDFACESET" | "IFCPOLYGONALFACESET" | "IFCTRIANGULATEDIRREGULARNETWORK"
        ) {
            let mut c = Constructor::default();
            for (p, _) in self.caras_indexadas(id, tipo)? {
                c.agregar(&p);
            }
            self.coser(&mut c);
            return Some(c);
        }
        let (tipo, a) = self.m.atributos(id)?;
        match tipo {
            "IFCEXTRUDEDAREASOLID" | "IFCEXTRUDEDAREASOLIDTAPERED" => self.extrusion(&a),
            "IFCREVOLVEDAREASOLID" | "IFCREVOLVEDAREASOLIDTAPERED" => self.revolucion(&a),
            "IFCSWEPTDISKSOLID" | "IFCSWEPTDISKSOLIDPOLYGONAL" => self.tubo(&a),
            "IFCSURFACECURVESWEPTAREASOLID"
            | "IFCFIXEDREFERENCESWEPTAREASOLID"
            | "IFCDIRECTRIXCURVESWEPTAREASOLID" => self.barrido(tipo, &a),
            "IFCFACETEDBREP" | "IFCFACETEDBREPWITHVOIDS" => {
                let mut c = Constructor::default();
                let mut puntos = HashMap::new();
                self.caparazon(a.first()?.como_ref()?, &mut c, &mut puntos)?;
                self.coser(&mut c);
                solidos::orientar(&mut c);
                if tipo == "IFCFACETEDBREPWITHVOIDS" {
                    for v in a
                        .get(1)
                        .map(|l| l.como_lista())
                        .unwrap_or(&[])
                        .iter()
                        .filter_map(Valor::como_ref)
                    {
                        self.caparazon(v, &mut c, &mut puntos);
                    }
                }
                Some(c)
            }
            "IFCADVANCEDBREP" | "IFCADVANCEDBREPWITHVOIDS" => {
                let mut c = Constructor::default();
                self.brep_avanzado(a.first()?.como_ref()?, &mut c)?;
                solidos::hacia_afuera(&mut c);
                if tipo == "IFCADVANCEDBREPWITHVOIDS" {
                    for v in a
                        .get(1)
                        .map(|l| l.como_lista())
                        .unwrap_or(&[])
                        .iter()
                        .filter_map(Valor::como_ref)
                    {
                        self.brep_avanzado(v, &mut c);
                    }
                }
                Some(c)
            }
            "IFCSHELLBASEDSURFACEMODEL" | "IFCFACEBASEDSURFACEMODEL" => {
                let mut c = Constructor::default();
                let mut puntos = HashMap::new();
                for s in a.first()?.como_lista().iter().filter_map(Valor::como_ref) {
                    self.caparazon(s, &mut c, &mut puntos);
                }
                // Revit escribe asi muchos solidos, con caras que no siempre
                // miran todas afuera y lados que no casan: se cosen y se
                // orientan (las piezas abiertas se quedan como venia la
                // mayoria).
                self.coser(&mut c);
                solidos::orientar(&mut c);
                Some(c)
            }
            "IFCCLOSEDSHELL" | "IFCOPENSHELL" | "IFCCONNECTEDFACESET" => {
                let mut c = Constructor::default();
                self.caparazon(id, &mut c, &mut HashMap::new())?;
                self.coser(&mut c);
                Some(c)
            }
            "IFCCSGSOLID" => self.solido(a.first()?.como_ref()?, prof + 1),
            "IFCBLOCK"
            | "IFCRECTANGULARPYRAMID"
            | "IFCRIGHTCIRCULARCYLINDER"
            | "IFCRIGHTCIRCULARCONE"
            | "IFCSPHERE" => self.primitiva(tipo, &a),
            "IFCBOOLEANRESULT" | "IFCBOOLEANCLIPPINGRESULT" => self.booleana(&a, prof),
            "IFCMAPPEDITEM" => {
                // Dentro de una booleana: se hornea.
                let mut sal = Salida::default();
                self.item(id, None, prof, &mut sal);
                Some(hornear(sal))
            }
            "IFCBOUNDINGBOX"
            | "IFCGEOMETRICSET"
            | "IFCGEOMETRICCURVESET"
            | "IFCTEXTLITERAL"
            | "IFCTEXTLITERALWITHEXTENT"
            | "IFCANNOTATIONFILLAREA"
            | "IFCCARTESIANPOINT"
            | "IFCPOLYLINE"
            | "IFCINDEXEDPOLYCURVE"
            | "IFCCOMPOSITECURVE"
            | "IFCTRIMMEDCURVE"
            | "IFCCIRCLE"
            | "IFCLINE" => {
                self.notas
                    .aviso("items sin volumen (curvas, textos, cajas) que no se dibujan");
                None
            }
            _ => {
                self.notas.sin_soporte(tipo);
                None
            }
        }
    }

    /// `IfcBooleanResult` / `IfcBooleanClippingResult`.
    fn booleana(&mut self, a: &[Valor<'_>], prof: u32) -> Option<Constructor> {
        let op = match a.first()?.como_enum()? {
            "DIFFERENCE" => csg::Operacion::Resta,
            "UNION" => csg::Operacion::Union,
            "INTERSECTION" => csg::Operacion::Interseccion,
            _ => return None,
        };
        let primero = self.solido(a.get(1)?.como_ref()?, prof + 1)?;
        let segundo_id = a.get(2)?.como_ref()?;
        let tipo2 = self.m.tipo_de(segundo_id)?.to_owned();
        let segundo = if tipo2.contains("HALFSPACE") {
            let caja = primero.caja()?;
            match self.semiespacio(segundo_id, &tipo2, caja) {
                Some(s) => s,
                None => return Some(primero),
            }
        } else {
            match self.solido(segundo_id, prof + 1) {
                Some(s) => s,
                None => return Some(primero),
            }
        };
        if primero.triangulos() > self.op.max_triangulos_csg
            || segundo.triangulos() > self.op.max_triangulos_csg
        {
            self.notas
                .aviso("booleana sin hacer: operandos demasiado grandes");
            return Some(primero);
        }
        match csg::operar(&primero, &segundo, op, self.op.max_triangulos_csg * 8) {
            Some(r) => Some(r),
            None => {
                self.notas.aviso("booleana abandonada: demasiados trozos");
                Some(primero)
            }
        }
    }

    /// Un semiespacio como solido cerrado, del tamano de `caja` (lo que se
    /// va a recortar) y algo mas.
    fn semiespacio(&mut self, id: u32, tipo: &str, caja: [f64; 6]) -> Option<Constructor> {
        let (_, a) = self.m.atributos(id)?;
        let (_, pa) = self.m.atributos(a.first()?.como_ref()?)?;
        let mp = self.ejes_de(pa.first());
        let o = mp.origen();
        let x = mat::unitario(mp.vector([1.0, 0.0, 0.0]))?;
        let y = mat::unitario(mp.vector([0.0, 1.0, 0.0]))?;
        let n = mat::unitario(mp.vector([0.0, 0.0, 1.0]))?;
        // AgreementFlag verdadero: la normal sale del material (el material
        // queda del lado -n).
        let lado = if a.get(1).and_then(Valor::como_logico).unwrap_or(true) {
            -1.0
        } else {
            1.0
        };
        let centro = [
            (caja[0] + caja[3]) / 2.0,
            (caja[1] + caja[4]) / 2.0,
            (caja[2] + caja[5]) / 2.0,
        ];
        let diag = mat::largo([caja[3] - caja[0], caja[4] - caja[1], caja[5] - caja[2]]);
        let l = 2.0 * (diag + mat::largo(mat::resta(centro, o))) + 1.0;
        if !l.is_finite() {
            return None;
        }
        let d = mat::punto(mat::resta(centro, o), n);
        let base = mat::resta(centro, mat::por(n, d));
        let c = mat::suma(base, mat::por(n, lado * l / 2.0));
        let caja_s = csg::caja_orientada(c, [x, y, n], [l, l, l / 2.0]);
        if tipo != "IFCPOLYGONALBOUNDEDHALFSPACE" {
            return Some(caja_s);
        }
        // El prisma del contorno (en los ejes de Position), largo, y su
        // interseccion con el semiespacio.
        let mb = self.ejes_de(a.get(2));
        let contorno = self.curva(a.get(3)?.como_ref()?, 0)?;
        let r = perfiles::Region {
            exterior: contorno.iter().map(|p| [p[0], p[1]]).collect(),
            huecos: vec![],
        };
        let lz = l * 2.0;
        let mut prisma = solidos::extruir(&[r], [0.0, 0.0, 2.0 * lz]);
        prisma.transformar(&mb.por(&M4::traslacion([0.0, 0.0, -lz])));
        match csg::operar(
            &prisma,
            &caja_s,
            csg::Operacion::Interseccion,
            self.op.max_triangulos_csg * 8,
        ) {
            Some(s) => Some(s),
            None => {
                self.notas.aviso("semiespacio acotado abandonado");
                None
            }
        }
    }

    /// Una forma compartida (`IfcRepresentationMap`), triangulada una vez.
    fn forma(&mut self, mapa: u32, prof: u32) -> Option<Arc<Forma>> {
        if let Ok(f) = self.compartido.formas.lock() {
            if let Some(x) = f.get(&mapa) {
                return Some(x.clone());
            }
        }
        if self.en_curso.contains(&mapa) || prof > self.op.profundidad {
            self.notas.aviso("forma mapeada circular");
            return None;
        }
        self.en_curso.push(mapa);
        let rep = self
            .m
            .entidad(mapa)
            .and_then(|e| e.atributo(1))
            .and_then(|v| v.como_ref());
        let mut sal = Salida::default();
        if let Some(rep) = rep {
            let items: Vec<u32> = self
                .m
                .entidad(rep)
                .and_then(|e| e.atributo(3))
                .map(|l| l.como_lista().iter().filter_map(Valor::como_ref).collect())
                .unwrap_or_default();
            for it in items {
                self.item(it, None, prof + 1, &mut sal);
            }
        }
        self.en_curso.pop();
        let mut piezas = Vec::new();
        for (c, color) in sal.propias {
            piezas.push(Pieza {
                id: self.compartido.id_nuevo(),
                malla: Arc::new(c.a_malla(color)),
                m: M4::IDENTIDAD,
            });
        }
        for (f, m, color) in sal.compartidas {
            for p in &f.piezas {
                let malla = if p.malla.color.is_none() && color.is_some() {
                    // Un color del item que la mapea: otra malla con ese color.
                    let mut x = (*p.malla).clone();
                    x.color = color;
                    Pieza {
                        id: self.compartido.id_nuevo(),
                        malla: Arc::new(x),
                        m: m.por(&p.m),
                    }
                } else {
                    Pieza {
                        id: p.id,
                        malla: p.malla.clone(),
                        m: m.por(&p.m),
                    }
                };
                piezas.push(malla);
            }
        }
        let forma = Arc::new(Forma { piezas });
        if let Ok(mut f) = self.compartido.formas.lock() {
            // Si otro hilo la hizo antes, vale la suya.
            return Some(f.entry(mapa).or_insert(forma).clone());
        }
        Some(forma)
    }

    /// La geometria de un producto.
    fn elemento(&mut self, id: u32, planta: Option<u32>) -> Option<GeometriaElemento> {
        let e = self.m.entidad(id)?;
        let a = e.atributos().ok()?;
        let tipo = e.tipo.to_owned();
        let txt = |k: usize| a.get(k).and_then(|v| v.como_texto()).unwrap_or_default();
        let mut g = GeometriaElemento {
            id,
            tipo: tipo.clone(),
            global_id: txt(0),
            nombre: txt(2),
            planta,
            instancias: Vec::new(),
            caja: None,
            triangulos: 0,
            aristas_hechas: None,
        };
        let Some(rep) = a.get(6).and_then(Valor::como_ref) else {
            return Some(g);
        };
        let m_el = a
            .get(5)
            .and_then(Valor::como_ref)
            .map(|p| self.colocacion(p, 0))
            .unwrap_or(M4::IDENTIDAD);
        let mut sal = Salida::default();
        for r in self.cuerpos(rep) {
            let items: Vec<u32> = self
                .m
                .entidad(r)
                .and_then(|e| e.atributo(3))
                .map(|l| l.como_lista().iter().filter_map(Valor::como_ref).collect())
                .unwrap_or_default();
            for it in items {
                self.item(it, None, 0, &mut sal);
            }
        }
        if sal.propias.is_empty() && sal.compartidas.is_empty() {
            return Some(g);
        }
        let color_el = self
            .m
            .color_de_material(id)
            .unwrap_or_else(|| color_por_tipo(&tipo));
        if self.op.restar_huecos {
            self.restar_huecos(id, &m_el, &mut sal);
        }
        let mundo = M4::escala(self.m.unidades().longitud)
            .por(&self.compartido.base)
            .por(&m_el);
        let mut caja: Option<[f64; 6]> = None;
        for (c, color) in sal.propias {
            let malla = Arc::new(c.en_malla(color));
            caja = unir_cajas(caja, caja_en(&malla, &mundo));
            g.triangulos += malla.triangulos();
            g.instancias.push(Instancia {
                malla_id: self.compartido.id_nuevo(),
                malla,
                compartida: false,
                matriz: mundo.columnas(),
                color: color.unwrap_or(color_el),
                mundo: None,
            });
        }
        for (f, m, color) in sal.compartidas {
            let mm = mundo.por(&m);
            for p in &f.piezas {
                let mp = mm.por(&p.m);
                caja = unir_cajas(caja, caja_en(&p.malla, &mp));
                g.triangulos += p.malla.triangulos();
                g.instancias.push(Instancia {
                    malla_id: p.id,
                    malla: p.malla.clone(),
                    compartida: true,
                    matriz: mp.columnas(),
                    color: p.malla.color.or(color).unwrap_or(color_el),
                    mundo: None,
                });
            }
        }
        g.caja = caja;
        Some(g)
    }

    /// Resta los huecos del elemento (en sus coordenadas).
    fn restar_huecos(&mut self, id: u32, m_el: &M4, sal: &mut Salida) {
        let Some(huecos) = self.m.relaciones().huecos.get(&id) else {
            return;
        };
        let Some(inv) = m_el.inversa() else {
            return;
        };
        let mut cortes: Vec<Constructor> = Vec::new();
        for &h in huecos {
            let Some((_, ha)) = self.m.atributos(h) else {
                continue;
            };
            let Some(rep) = ha.get(6).and_then(Valor::como_ref) else {
                continue;
            };
            let mh = ha
                .get(5)
                .and_then(Valor::como_ref)
                .map(|p| self.colocacion(p, 0))
                .unwrap_or(M4::IDENTIDAD);
            let mut s = Salida::default();
            for r in self.cuerpos(rep) {
                let items: Vec<u32> = self
                    .m
                    .entidad(r)
                    .and_then(|e| e.atributo(3))
                    .map(|l| l.como_lista().iter().filter_map(Valor::como_ref).collect())
                    .unwrap_or_default();
                for it in items {
                    self.item(it, None, 0, &mut s);
                }
            }
            // Cada solido del hueco por separado: varios solidos que se tocan
            // juntos en una malla no son un solido cerrado y la resta falla.
            let a_muro = inv.por(&mh);
            for mut c in partes(s) {
                if c.vacio() {
                    continue;
                }
                c.transformar(&a_muro);
                solidos::orientar(&mut c);
                cortes.push(c);
            }
        }
        if cortes.is_empty() {
            return;
        }
        let cajas: Vec<Option<[f64; 6]>> = cortes.iter().map(Constructor::caja).collect();
        let toca = |c: &Option<[f64; 6]>, d: &Option<[f64; 6]>| match (c, d) {
            (Some(a), Some(b)) => (0..3).all(|k| a[k] <= b[k + 3] && b[k] <= a[k + 3]),
            _ => false,
        };
        // Las piezas compartidas que tocan un hueco pasan a ser propias.
        let mut quedan = Vec::new();
        for (f, m, color) in std::mem::take(&mut sal.compartidas) {
            let mut horneada: Option<Constructor> = None;
            let mut piezas = Vec::new();
            for p in &f.piezas {
                let mut c = Constructor::de_malla(&p.malla);
                c.transformar(&m.por(&p.m));
                if cajas.iter().any(|k| toca(&c.caja(), k)) {
                    let col = p.malla.color.or(color);
                    sal.propias.push((c, col));
                    horneada = Some(Constructor::default());
                } else {
                    piezas.push(p.clone());
                }
            }
            if horneada.is_some() {
                if !piezas.is_empty() {
                    quedan.push((Arc::new(Forma { piezas }), m, color));
                }
            } else {
                quedan.push((f, m, color));
            }
        }
        sal.compartidas = quedan;
        let tope = self.op.max_triangulos_csg;
        let metros = self.m.unidades().longitud;
        for (c, _) in &mut sal.propias {
            // Los huecos que tocan esta pieza, todos de una vez: restarlos
            // de a uno rehace el arbol con los trozos del anterior y un muro
            // con veinte ventanas acababa en decenas de miles de triangulos
            // (y pasado el tope, los ultimos huecos quedaban sin restar).
            let caja_c = c.caja();
            let tocan: Vec<&Constructor> = cortes
                .iter()
                .zip(&cajas)
                .filter(|(_, k)| toca(&caja_c, k))
                .map(|(x, _)| x)
                .collect();
            if tocan.is_empty() {
                continue;
            }
            let n = tocan.len();
            // Una caja con huecos que son cajas y la atraviesan: en 2D, sin
            // booleanas (ver `huecos`). La malla sale cerrada y sin juntas.
            if let Some(r) = huecos::restar(c, &tocan) {
                *c = r;
                self.notas.huecos_restados += n;
                continue;
            }
            // Todos juntos; si alguna tanda no sale (demasiados trozos, o
            // huecos que no se dejan unir), de a uno como antes, que al
            // menos resta los que puede.
            // Lo mas que puede crecer la pieza: pasado esto (huecos rotos
            // que hacen astillas), no vale.
            let de_cortes: usize = tocan.iter().map(|x| x.triangulos()).sum();
            let maximo = 12 * (c.triangulos() + de_cortes) + 20_000;
            let juntos = juntar_cortes(&tocan, tope).and_then(|grupos| {
                let mut r = c.clone();
                for (corte, _) in &grupos {
                    r = restar_cerca(&r, corte, tope, csg::MAX_BORDES_HUECOS)?;
                }
                (r.triangulos() <= maximo).then_some(r)
            });
            let hecho = match juntos {
                Some(r) => {
                    *c = r;
                    n
                }
                None => {
                    let mut ok = 0;
                    for corte in &tocan {
                        if c.triangulos() > maximo {
                            break;
                        }
                        if let Some(r) = restar_cerca(c, corte, tope, csg::MAX_BORDES) {
                            *c = r;
                            ok += 1;
                        }
                    }
                    ok
                }
            };
            if hecho > 0 {
                // Las juntas en T que quedan (entre lo cortado y lo demas, o
                // las que el arreglo de la propia resta dejo por pasar de su
                // tope): una pasada al final.
                coser::coser(c, metros);
            }
            self.notas.huecos_restados += hecho;
            self.notas.huecos_sin_restar += n - hecho;
        }
    }
}

/// Junta los solidos de los huecos en pocos solidos sin solape entre si:
/// los que se tocan (por sus cajas) se unen de verdad; los que no, van
/// juntos en la misma malla (varios solidos separados valen como uno solo
/// para la resta). Devuelve `(malla, cuantos huecos lleva)`; normalmente
/// una sola, o varias si junta pasaria del tope. `None` si no hay nada.
fn juntar_cortes(cortes: &[&Constructor], tope: usize) -> Option<Vec<(Constructor, usize)>> {
    type Grupo = (Constructor, Option<[f64; 6]>, usize);
    let toca = |a: &Option<[f64; 6]>, b: &Option<[f64; 6]>| match (a, b) {
        (Some(a), Some(b)) => (0..3).all(|k| a[k] <= b[k + 3] && b[k] <= a[k + 3]),
        _ => false,
    };
    let mut grupos: Vec<Grupo> = Vec::new();
    for c in cortes {
        let mut nuevo: Grupo = ((*c).clone(), c.caja(), 1);
        // Se une con cada grupo que toca (y el resultado puede tocar otros).
        let mut k = 0;
        while k < grupos.len() {
            if toca(&grupos[k].1, &nuevo.1) {
                let g = grupos.swap_remove(k);
                match csg::operar(&g.0, &nuevo.0, csg::Operacion::Union, tope * 8) {
                    Some(u) if u.triangulos() <= tope => {
                        let caja = u.caja();
                        nuevo = (u, caja, g.2 + nuevo.2);
                        k = 0;
                    }
                    _ => {
                        // No se pudo unir: va aparte, despues de los demas
                        // (se restara por separado).
                        grupos.push(g);
                        return Some(en_tandas(grupos, nuevo, tope));
                    }
                }
            } else {
                k += 1;
            }
        }
        grupos.push(nuevo);
    }
    if grupos.is_empty() {
        return None;
    }
    let ultimo = grupos.pop()?;
    Some(en_tandas(grupos, ultimo, tope))
}

/// Reparte los grupos en mallas de no mas de `tope` triangulos. Los que se
/// solapan entre si (una union que no se pudo hacer) no pueden ir en la
/// misma: cada uno abre tanda.
fn en_tandas(
    mut grupos: Vec<(Constructor, Option<[f64; 6]>, usize)>,
    ultimo: (Constructor, Option<[f64; 6]>, usize),
    tope: usize,
) -> Vec<(Constructor, usize)> {
    grupos.push(ultimo);
    let toca = |a: &Option<[f64; 6]>, b: &Option<[f64; 6]>| match (a, b) {
        (Some(a), Some(b)) => (0..3).all(|k| a[k] <= b[k + 3] && b[k] <= a[k + 3]),
        _ => false,
    };
    type Tanda = (Constructor, Vec<Option<[f64; 6]>>, usize);
    let mut tandas: Vec<Tanda> = Vec::new();
    for (c, caja, n) in grupos {
        let sitio = tandas.iter_mut().find(|t| {
            t.0.triangulos() + c.triangulos() <= tope && !t.1.iter().any(|k| toca(k, &caja))
        });
        match sitio {
            Some(t) => {
                t.0.agregar(&c);
                t.1.push(caja);
                t.2 += n;
            }
            None => tandas.push((c, vec![caja], n)),
        }
    }
    tandas.into_iter().map(|t| (t.0, t.2)).collect()
}

/// `c` menos `corte`. Si `c` es chico, entero. Si pasa del tope (una
/// fachada de decenas de miles de triangulos), solo se cortan los
/// triangulos que tocan la caja del corte y el resto se deja como esta: el
/// arbol de esa zona vale como el solido entero para lo que cae dentro de
/// ella. Las juntas en T entre lo cortado y lo demas las cose quien llama,
/// una vez, cuando termina con todos los huecos.
fn restar_cerca(
    c: &Constructor,
    corte: &Constructor,
    tope: usize,
    max_bordes: usize,
) -> Option<Constructor> {
    if c.triangulos() <= tope
        && let Some(r) = csg::operar_con(c, corte, csg::Operacion::Resta, tope * 8, max_bordes)
    {
        return Some(r);
    }
    let caja = corte.caja()?;
    let margen = 1e-6 * mat::largo([caja[3] - caja[0], caja[4] - caja[1], caja[5] - caja[2]]);
    let mut cerca = Constructor::default();
    let mut lejos = Constructor::default();
    for t in &c.t {
        let (Some(a), Some(b), Some(d)) = (
            c.p.get(t[0] as usize),
            c.p.get(t[1] as usize),
            c.p.get(t[2] as usize),
        ) else {
            continue;
        };
        let toca = (0..3).all(|k| {
            a[k].min(b[k]).min(d[k]) <= caja[k + 3] + margen
                && a[k].max(b[k]).max(d[k]) >= caja[k] - margen
        });
        let destino = if toca { &mut cerca } else { &mut lejos };
        let k = destino.p.len() as u32;
        destino.p.extend_from_slice(&[*a, *b, *d]);
        for i in t {
            destino
                .n
                .push(c.n.get(*i as usize).copied().unwrap_or([0.0, 0.0, 1.0]));
        }
        destino.t.push([k, k + 1, k + 2]);
    }
    if lejos.vacio() || cerca.vacio() || cerca.triangulos() > tope {
        return None;
    }
    let mut r = csg::operar_con(&cerca, corte, csg::Operacion::Resta, tope * 8, max_bordes)?;
    r.agregar(&lejos);
    Some(r)
}

/// Cada solido de una salida por separado (las compartidas, copiadas).
fn partes(s: Salida) -> Vec<Constructor> {
    let mut v: Vec<Constructor> = s.propias.into_iter().map(|(c, _)| c).collect();
    for (f, m, _) in &s.compartidas {
        for p in &f.piezas {
            let mut x = Constructor::de_malla(&p.malla);
            x.transformar(&m.por(&p.m));
            v.push(x);
        }
    }
    v
}

/// Todo lo de una salida en una sola malla (las compartidas, copiadas).
fn hornear(s: Salida) -> Constructor {
    let mut c = Constructor::default();
    for (p, _) in &s.propias {
        c.agregar(p);
    }
    for (f, m, _) in &s.compartidas {
        for p in &f.piezas {
            let mut x = Constructor::de_malla(&p.malla);
            x.transformar(&m.por(&p.m));
            c.agregar(&x);
        }
    }
    c
}

fn caja_en(m: &Malla, t: &M4) -> Option<[f64; 6]> {
    malla::caja_de(
        m.posiciones
            .chunks_exact(3)
            .map(|p| t.punto([f64::from(p[0]), f64::from(p[1]), f64::from(p[2])])),
    )
}

fn unir_cajas(a: Option<[f64; 6]>, b: Option<[f64; 6]>) -> Option<[f64; 6]> {
    match (a, b) {
        (Some(a), Some(b)) => Some([
            a[0].min(b[0]),
            a[1].min(b[1]),
            a[2].min(b[2]),
            a[3].max(b[3]),
            a[4].max(b[4]),
            a[5].max(b[5]),
        ]),
        (x, None) | (None, x) => x,
    }
}

/// Un color por defecto segun el tipo (cuando no hay estilo ni material).
pub fn color_por_tipo(tipo: &str) -> [f32; 4] {
    geometria_comun::paleta::color_de_clase(tipo.trim_start_matches("IFC"))
}

impl Trabajo {
    /// Cuantos productos hay que triangular.
    pub fn len(&self) -> usize {
        self.productos.len()
    }

    pub fn is_empty(&self) -> bool {
        self.productos.is_empty()
    }

    /// Los ids de los productos, en el orden de entrega.
    pub fn productos(&self) -> &[u32] {
        &self.productos
    }

    /// Triangula el producto `k` (de [`Trabajo::productos`]). Se puede
    /// llamar desde varios hilos a la vez.
    pub fn procesar(&self, m: &Modelo<'_>, k: usize) -> Option<GeometriaElemento> {
        let id = *self.productos.get(k)?;
        let cache = self
            .caches
            .lock()
            .ok()
            .and_then(|mut c| c.pop())
            .unwrap_or_default();
        let mut l = Lector::con_cache(m, &self.opciones, &self.compartido, cache);
        let r = proteger(&mut l, id, self.planta_de.get(&id).copied());
        if let Ok(mut n) = self.compartido.notas.lock() {
            n.juntar(std::mem::take(&mut l.notas));
        }
        if let Ok(mut c) = self.caches.lock()
            && c.len() < 64
        {
            c.push(l.cache);
        }
        r
    }

    /// Los avisos y tipos sin soporte de lo procesado hasta ahora (los
    /// conteos de elementos los lleva quien entrega).
    pub fn avisos(&self) -> Resumen {
        let mut r = Resumen::default();
        if let Ok(n) = self.compartido.notas.lock() {
            r.sin_soporte = n.sin_soporte.clone();
            r.avisos = n.avisos.clone();
            r.huecos_restados = n.huecos_restados;
            r.huecos_sin_restar = n.huecos_sin_restar;
            r.triangulos_repetidos = n.repetidos;
            r.lados_cosidos = n.cosidos;
        }
        r
    }

    fn notas(&self) -> Notas {
        self.compartido
            .notas
            .lock()
            .map(|mut n| std::mem::take(&mut *n))
            .unwrap_or_default()
    }
}

/// Un elemento, sin dejar escapar un panico (no deberia haber: es la ultima
/// red ante un archivo hostil).
fn proteger(l: &mut Lector<'_, '_>, id: u32, planta: Option<u32>) -> Option<GeometriaElemento> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut g = l.elemento(id, planta)?;
        rematar(&mut g, l.op, l.compartido);
        Some(g)
    })) {
        Ok(r) => r,
        Err(_) => {
            l.notas.aviso("error interno en un elemento (se salto)");
            None
        }
    }
}

/// Acumula lo entregado para el resumen.
fn contar(r: &mut Resumen, g: &GeometriaElemento, vistas: &mut std::collections::HashSet<u32>) {
    r.elementos += 1;
    if !g.instancias.is_empty() {
        r.con_geometria += 1;
    }
    r.triangulos += g.triangulos;
    r.instancias += g.instancias.len();
    for i in &g.instancias {
        if vistas.insert(i.malla_id) {
            r.mallas += 1;
            if i.compartida {
                r.mallas_compartidas += 1;
            }
        }
    }
}

impl Modelo<'_> {
    /// Que productos se van a triangular y en que orden: planta por planta
    /// (de abajo arriba) y despues lo que no esta en ninguna.
    pub fn preparar_geometria(&self, op: &Opciones) -> Trabajo {
        let est = self.estructura();
        let orden: HashMap<u32, usize> = est
            .plantas
            .iter()
            .enumerate()
            .map(|(k, p)| (p.id, k))
            .collect();
        let mut productos: Vec<u32> = self.ids_donde(|t| {
            esquema::es_producto(t)
                && (op.incluir_huecos || !esquema::es_hueco(t))
                && (op.incluir_espacios || t != "IFCSPACE")
        });
        // Solo los que tienen forma (atributo 6), sin leer el resto.
        productos.retain(|&id| {
            self.entidad(id)
                .and_then(|e| e.atributo(6))
                .is_some_and(|v| v.como_ref().is_some())
        });
        productos.sort_by_key(|id| {
            let k = est
                .planta_de
                .get(id)
                .and_then(|p| orden.get(p))
                .copied()
                .unwrap_or(usize::MAX);
            (k, *id)
        });
        Trabajo {
            productos,
            planta_de: est.planta_de,
            compartido: Compartido {
                base: if op.relativo_al_sitio {
                    self.base_del_sitio(op)
                } else {
                    M4::IDENTIDAD
                },
                ..Compartido::default()
            },
            opciones: op.clone(),
            caches: Mutex::new(Vec::new()),
        }
    }

    /// La inversa de la colocacion del primer `IfcSite`.
    fn base_del_sitio(&self, op: &Opciones) -> M4 {
        let c = Compartido::default();
        let mut l = Lector::nuevo(self, op, &c);
        self.ids_de_tipo("IFCSITE")
            .find_map(|s| self.entidad(s)?.atributo(5)?.como_ref())
            .and_then(|p| l.colocacion(p, 0).inversa())
            .unwrap_or(M4::IDENTIDAD)
    }

    /// Triangula todo el modelo y entrega cada elemento a `f` en orden.
    pub fn geometria(&self, op: &Opciones, mut f: impl FnMut(GeometriaElemento)) -> Resumen {
        self.geometria_hasta(op, |g| {
            f(g);
            true
        })
    }

    /// Como [`Modelo::geometria`], pero se para en cuanto `f` devuelve `false`.
    pub fn geometria_hasta(
        &self,
        op: &Opciones,
        mut f: impl FnMut(GeometriaElemento) -> bool,
    ) -> Resumen {
        let t = self.preparar_geometria(op);
        let mut r = Resumen::default();
        let mut vistas = std::collections::HashSet::new();
        let hilos = hilos(op.hilos, t.len());
        if hilos <= 1 {
            let mut l = Lector::nuevo(self, &t.opciones, &t.compartido);
            for &id in &t.productos {
                if let Some(g) = proteger(&mut l, id, t.planta_de.get(&id).copied()) {
                    contar(&mut r, &g, &mut vistas);
                    if !f(g) {
                        break;
                    }
                }
            }
            if let Ok(mut n) = t.compartido.notas.lock() {
                n.juntar(l.notas);
            }
        } else {
            en_hilos(self, &t, hilos, |g| {
                contar(&mut r, &g, &mut vistas);
                f(g)
            });
        }
        let n = t.notas();
        r.sin_soporte = n.sin_soporte;
        r.avisos = n.avisos;
        r.huecos_restados = n.huecos_restados;
        r.huecos_sin_restar = n.huecos_sin_restar;
        r.triangulos_repetidos = n.repetidos;
        r.lados_cosidos = n.cosidos;
        r
    }

    /// Todo de una vez.
    pub fn geometria_completa(&self, op: &Opciones) -> (Vec<GeometriaElemento>, Resumen) {
        let mut v = Vec::new();
        let r = self.geometria(op, |g| v.push(g));
        (v, r)
    }
}

fn hilos(pedidos: usize, trabajos: usize) -> usize {
    #[cfg(all(feature = "hilos", not(target_family = "wasm")))]
    {
        let n = if pedidos == 0 {
            std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(1)
        } else {
            pedidos
        };
        n.clamp(1, 64).min(trabajos / 4 + 1)
    }
    #[cfg(not(all(feature = "hilos", not(target_family = "wasm"))))]
    {
        let _ = (pedidos, trabajos);
        1
    }
}

#[cfg(all(feature = "hilos", not(target_family = "wasm")))]
fn en_hilos(
    m: &Modelo<'_>,
    t: &Trabajo,
    hilos: usize,
    mut f: impl FnMut(GeometriaElemento) -> bool,
) {
    let siguiente = AtomicUsize::new(0);
    // Cuantos se han entregado ya: los hilos no se adelantan mas de una
    // ventana. Sin esto, mientras un elemento lento (una booleana grande)
    // no termina, los demas hilos siguen y todo lo que triangulan espera en
    // memoria su turno: en un modelo grande, cientos de megas.
    let entregados = AtomicUsize::new(0);
    let ventana = hilos * 32;
    let parar = std::sync::atomic::AtomicBool::new(false);
    // Un hilo adelantado espera aqui a que se entregue mas (antes dormia
    // de a 200 µs y volvia a mirar). `entregados` y `parar` se cambian con
    // el cerrojo tomado: un hilo que acaba de ver que le toca esperar no se
    // pierde el aviso.
    let espera = (Mutex::new(()), std::sync::Condvar::new());
    let adelantado = |k: usize| k > entregados.load(Ordering::Relaxed) + ventana;
    std::thread::scope(|s| {
        let (tx, rx) =
            std::sync::mpsc::sync_channel::<(usize, Option<GeometriaElemento>)>(hilos * 16);
        for _ in 0..hilos {
            let tx = tx.clone();
            let (siguiente, parar, espera, adelantado) = (&siguiente, &parar, &espera, &adelantado);
            s.spawn(move || {
                let mut l = Lector::nuevo(m, &t.opciones, &t.compartido);
                while !parar.load(Ordering::Relaxed) {
                    if adelantado(siguiente.load(Ordering::Relaxed)) {
                        let mut g = espera.0.lock().unwrap_or_else(|e| e.into_inner());
                        while adelantado(siguiente.load(Ordering::Relaxed))
                            && !parar.load(Ordering::Relaxed)
                        {
                            g = espera.1.wait(g).unwrap_or_else(|e| e.into_inner());
                        }
                        continue;
                    }
                    let k = siguiente.fetch_add(1, Ordering::Relaxed);
                    let Some(&id) = t.productos.get(k) else {
                        break;
                    };
                    let g = proteger(&mut l, id, t.planta_de.get(&id).copied());
                    if tx.send((k, g)).is_err() {
                        break;
                    }
                }
                if let Ok(mut n) = t.compartido.notas.lock() {
                    n.juntar(std::mem::take(&mut l.notas));
                }
            });
        }
        drop(tx);
        // Se entrega en orden: lo que llega antes de tiempo espera.
        let mut pendientes: BTreeMap<usize, Option<GeometriaElemento>> = BTreeMap::new();
        let mut toca = 0usize;
        'fuera: for (k, g) in rx {
            pendientes.insert(k, g);
            while let Some(g) = pendientes.remove(&toca) {
                toca += 1;
                {
                    let _g = espera.0.lock().unwrap_or_else(|e| e.into_inner());
                    entregados.store(toca, Ordering::Relaxed);
                }
                espera.1.notify_all();
                if let Some(g) = g
                    && !f(g)
                {
                    {
                        let _g = espera.0.lock().unwrap_or_else(|e| e.into_inner());
                        parar.store(true, Ordering::Relaxed);
                    }
                    espera.1.notify_all();
                    break 'fuera;
                }
            }
        }
        if !parar.load(Ordering::Relaxed) {
            for (_, g) in pendientes {
                if let Some(g) = g
                    && !f(g)
                {
                    break;
                }
            }
        }
    });
}

#[cfg(not(all(feature = "hilos", not(target_family = "wasm"))))]
fn en_hilos(
    m: &Modelo<'_>,
    t: &Trabajo,
    _hilos: usize,
    mut f: impl FnMut(GeometriaElemento) -> bool,
) {
    let _ = AtomicUsize::new(0);
    for k in 0..t.len() {
        if let Some(g) = t.procesar(m, k)
            && !f(g)
        {
            break;
        }
    }
}

/// Una malla ya colocada en el mundo (ver [`Instancia::en_el_mundo`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MallaMundo {
    /// Los puntos, en metros.
    pub puntos: Vec<[f64; 3]>,
    /// Una normal unitaria por punto.
    pub normales: Vec<[f32; 3]>,
    /// Tres por triangulo, en sentido antihorario visto desde fuera.
    pub indices: Vec<u32>,
}

impl Instancia {
    /// La malla de la instancia puesta en el mundo, en metros: los puntos
    /// por su matriz, las normales por la inversa traspuesta de su parte
    /// 3x3 y, si la matriz es un espejo (una puerta de mano contraria), los
    /// triangulos dados la vuelta para que sigan mirando afuera. Es lo que
    /// necesita un visor que no dibuja instancias.
    pub fn en_el_mundo(&self) -> MallaMundo {
        match &self.mundo {
            Some(w) => w.clone(),
            None => self.calcular_mundo(),
        }
    }

    /// Como [`Instancia::en_el_mundo`], pero se lleva la que ya trae hecha
    /// (con [`Opciones::en_el_mundo`]) sin copiarla.
    pub fn tomar_mundo(&mut self) -> MallaMundo {
        match self.mundo.take() {
            Some(w) => w,
            None => self.calcular_mundo(),
        }
    }

    fn calcular_mundo(&self) -> MallaMundo {
        let m = &self.matriz;
        let malla = &self.malla;
        let puntos: Vec<[f64; 3]> = malla
            .posiciones
            .chunks_exact(3)
            .map(|p| {
                let (x, y, z) = (f64::from(p[0]), f64::from(p[1]), f64::from(p[2]));
                [
                    m[0] * x + m[4] * y + m[8] * z + m[12],
                    m[1] * x + m[5] * y + m[9] * z + m[13],
                    m[2] * x + m[6] * y + m[10] * z + m[14],
                ]
            })
            .collect();
        // La parte 3x3 por columnas (a, b, c) y sus cofactores: cof = det ·
        // (M⁻¹)ᵀ, que lleva las normales sin dividir.
        let (a, b, c) = ([m[0], m[1], m[2]], [m[4], m[5], m[6]], [m[8], m[9], m[10]]);
        let cof = [mat::cruz(b, c), mat::cruz(c, a), mat::cruz(a, b)];
        let det = mat::punto(a, cof[0]);
        let signo = if det < 0.0 { -1.0 } else { 1.0 };
        let normales: Vec<[f32; 3]> = malla
            .normales
            .chunks_exact(3)
            .map(|n| {
                let (x, y, z) = (f64::from(n[0]), f64::from(n[1]), f64::from(n[2]));
                let v = [
                    cof[0][0] * x + cof[1][0] * y + cof[2][0] * z,
                    cof[0][1] * x + cof[1][1] * y + cof[2][1] * z,
                    cof[0][2] * x + cof[1][2] * y + cof[2][2] * z,
                ];
                match mat::unitario(v) {
                    Some(u) if mat::finito(u) => [
                        (u[0] * signo) as f32,
                        (u[1] * signo) as f32,
                        (u[2] * signo) as f32,
                    ],
                    _ => [0.0, 0.0, 1.0],
                }
            })
            .collect();
        let n = puntos.len() as u32;
        let indices: Vec<u32> = malla
            .indices
            .chunks_exact(3)
            .filter(|t| t.iter().all(|i| *i < n))
            .flat_map(|t| {
                if det < 0.0 {
                    [t[0], t[2], t[1]]
                } else {
                    [t[0], t[1], t[2]]
                }
            })
            .collect();
        MallaMundo {
            puntos,
            normales,
            indices,
        }
    }
}

impl GeometriaElemento {
    /// El tipo como lo escribe el esquema (`IfcWallStandardCase`); [`tipo`]
    /// va como en el archivo, en mayusculas. Uno que no esta en la tabla del
    /// esquema sale con `Ifc` y el resto en minusculas.
    ///
    /// [`tipo`]: GeometriaElemento::tipo
    pub fn tipo_ifc(&self) -> String {
        esquema::nombre_legible(&self.tipo)
    }

    /// **Las aristas que marcan la forma del elemento**, para dibujarlas
    /// encima de las caras: cada una son dos puntos del mundo, en metros.
    /// Salen las que doblan mas de `grados` (30 es lo usual), los bordes
    /// sueltos y el limite entre dos mallas de distinto color; no salen las
    /// diagonales de una cara plana ni las generatrices de un cilindro.
    ///
    /// Se calculan sobre el elemento entero, con los vertices soldados por
    /// posicion: un visor que las calcule malla a malla dibuja dos veces la
    /// arista donde se tocan dos mallas del mismo elemento.
    pub fn aristas(&self, grados: f32) -> Vec<[[f64; 3]; 2]> {
        match &self.aristas_hechas {
            Some((g, a)) if g.to_bits() == grados.to_bits() => a.clone(),
            _ => aristas_de(&self.instancias, grados),
        }
    }

    /// Como [`GeometriaElemento::aristas`], pero se lleva las que ya trae
    /// hechas (con [`Opciones::aristas`] y el mismo angulo) sin copiarlas.
    pub fn tomar_aristas(&mut self, grados: f32) -> Vec<[[f64; 3]; 2]> {
        match self.aristas_hechas.take() {
            Some((g, a)) if g.to_bits() == grados.to_bits() => a,
            _ => aristas_de(&self.instancias, grados),
        }
    }
}

/// Lo que se hace en el hilo que triangula, si se pidio: las mallas en el
/// mundo y las aristas.
///
/// Las aristas de un elemento que es una sola forma compartida colocada sin
/// deformarla (giro, espejo, traslacion y escala igual en los tres ejes) se
/// calculan una vez por malla, en sus coordenadas, y aqui solo se colocan:
/// los angulos entre caras son los mismos y los puntos salen con la misma
/// cuenta que [`Instancia::en_el_mundo`].
fn rematar(g: &mut GeometriaElemento, op: &Opciones, c: &Compartido) {
    if op.en_el_mundo {
        for i in &mut g.instancias {
            i.mundo = Some(i.calcular_mundo());
        }
    }
    let Some(grados) = op.aristas else {
        return;
    };
    let a = match g.instancias.as_slice() {
        [i] if i.compartida && sin_deformar(&i.matriz) => {
            let hecha = c
                .aristas
                .lock()
                .ok()
                .and_then(|m| m.get(&i.malla_id).cloned());
            let local = match hecha {
                Some(a) => a,
                None => {
                    let quieta = Instancia {
                        matriz: M4::IDENTIDAD.columnas(),
                        mundo: None,
                        ..i.clone()
                    };
                    let a = Arc::new(aristas_de(std::slice::from_ref(&quieta), grados));
                    if let Ok(mut m) = c.aristas.lock() {
                        m.insert(i.malla_id, a.clone());
                    }
                    a
                }
            };
            let m = &i.matriz;
            let poner = |p: [f64; 3]| {
                let (x, y, z) = (p[0], p[1], p[2]);
                [
                    m[0] * x + m[4] * y + m[8] * z + m[12],
                    m[1] * x + m[5] * y + m[9] * z + m[13],
                    m[2] * x + m[6] * y + m[10] * z + m[14],
                ]
            };
            let mut a: Vec<[[f64; 3]; 2]> =
                local.iter().map(|s| [poner(s[0]), poner(s[1])]).collect();
            ordenar_aristas(&mut a);
            a
        }
        _ => aristas_de(&g.instancias, grados),
    };
    g.aristas_hechas = Some((grados, a));
}

/// La parte 3x3 de `m` (por columnas) es un giro (o un espejo) por una
/// escala igual en los tres ejes.
fn sin_deformar(m: &[f64; 16]) -> bool {
    let (a, b, c) = ([m[0], m[1], m[2]], [m[4], m[5], m[6]], [m[8], m[9], m[10]]);
    let l = mat::punto(a, a);
    if !(l.is_finite() && l > 0.0) {
        return false;
    }
    let tol = l * 1e-12;
    (mat::punto(b, b) - l).abs() <= tol
        && (mat::punto(c, c) - l).abs() <= tol
        && mat::punto(a, b).abs() <= tol
        && mat::punto(a, c).abs() <= tol
        && mat::punto(b, c).abs() <= tol
}

/// En un orden fijo (el de los mapas cambia de una corrida a otra).
fn ordenar_aristas(out: &mut [[[f64; 3]; 2]]) {
    out.sort_by(|x, y| {
        let k = |s: &[[f64; 3]; 2]| [s[0], s[1]].map(|p| p.map(f64::to_bits));
        k(x).cmp(&k(y))
    });
}

/// Las aristas de unas instancias tomadas como un solo elemento (ver
/// [`GeometriaElemento::aristas`]).
fn aristas_de(instancias: &[Instancia], grados: f32) -> Vec<[[f64; 3]; 2]> {
    use geometria_comun::aristas::{Lados, Soldados};
    let nv: usize = instancias.iter().map(|i| i.malla.vertices()).sum();
    let nt: usize = instancias.iter().map(|i| i.malla.triangulos()).sum();
    let mut sol: Soldados<[u64; 3], [f64; 3]> = Soldados::con_capacidad(nv);
    let mut lados: Lados<[f64; 3]> = Lados::con_capacidad(nt);
    for (k, i) in instancias.iter().enumerate() {
        let calculada;
        let w = match &i.mundo {
            Some(w) => w,
            None => {
                calculada = i.calcular_mundo();
                &calculada
            }
        };
        // La clave: el punto como lo vera el visor (en f32 desde el
        // primer punto del elemento).
        let o = sol
            .pos
            .first()
            .copied()
            .or(w.puntos.first().copied())
            .unwrap_or([0.0; 3]);
        let v: Vec<u32> = w
            .puntos
            .iter()
            .map(|p| {
                let q = [0, 1, 2].map(|c| u64::from(((p[c] - o[c]) as f32 + 0.0).to_bits()));
                sol.id(q, *p)
            })
            .collect();
        for t in w.indices.chunks_exact(3) {
            let (a, b, c) = (v[t[0] as usize], v[t[1] as usize], v[t[2] as usize]);
            if a == b || b == c || a == c {
                continue;
            }
            let pos = &sol.pos;
            let (pa, pb, pc) = (pos[a as usize], pos[b as usize], pos[c as usize]);
            let Some(n) = mat::unitario(mat::cruz(mat::resta(pb, pa), mat::resta(pc, pa))) else {
                continue;
            };
            lados.triangulo(a, b, c, n, k as u32);
        }
    }
    let umbral = f64::from(grados).to_radians().cos();
    let pos = &sol.pos;
    let mut out: Vec<[[f64; 3]; 2]> = lados
        .aristas(|n0, n1| mat::punto(n0, n1) < umbral)
        .into_iter()
        .map(|(a, b)| [pos[a as usize], pos[b as usize]])
        .collect();
    ordenar_aristas(&mut out);
    out
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn caja(min: [f64; 3], max: [f64; 3]) -> Constructor {
        let c = [0, 1, 2].map(|k| (min[k] + max[k]) / 2.0);
        let m = [0, 1, 2].map(|k| (max[k] - min[k]) / 2.0);
        csg::caja_orientada(c, [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], m)
    }

    /// Un muro de 20 x 0,3 x 3 con veinte ventanas de 0,5 x 1.
    fn muro_y_ventanas() -> (Constructor, Vec<Constructor>) {
        let muro = caja([0.0, 0.0, 0.0], [20.0, 0.3, 3.0]);
        let ventanas = (0..20)
            .map(|k| {
                let x = 0.25 + k as f64;
                caja([x, -0.1, 1.0], [x + 0.5, 0.4, 2.0])
            })
            .collect();
        (muro, ventanas)
    }

    #[test]
    fn veinte_huecos_de_una_vez_y_pocos_triangulos() {
        let (muro, ventanas) = muro_y_ventanas();
        let refs: Vec<&Constructor> = ventanas.iter().collect();
        let grupos = juntar_cortes(&refs, 20_000).unwrap();
        assert_eq!(grupos.len(), 1);
        assert_eq!(grupos[0].1, 20);
        let r = restar_cerca(&muro, &grupos[0].0, 20_000, csg::MAX_BORDES_HUECOS).unwrap();
        let esperado = 20.0 * 0.3 * 3.0 - 20.0 * 0.5 * 0.3 * 1.0;
        assert!(
            (solidos::volumen(&r) - esperado).abs() < 1e-6,
            "{}",
            solidos::volumen(&r)
        );
        // De a uno, el arbol se rehacia con los trozos del anterior: miles.
        assert!(r.triangulos() < 1_500, "{} triangulos", r.triangulos());
    }

    #[test]
    fn dos_huecos_que_se_solapan_se_unen_antes() {
        let muro = caja([0.0, 0.0, 0.0], [4.0, 0.3, 3.0]);
        let a = caja([1.0, -0.1, 1.0], [2.0, 0.4, 2.0]);
        let b = caja([1.5, -0.1, 1.5], [2.5, 0.4, 2.5]);
        let grupos = juntar_cortes(&[&a, &b], 20_000).unwrap();
        assert_eq!(grupos.len(), 1);
        assert_eq!(grupos[0].1, 2);
        let r = restar_cerca(&muro, &grupos[0].0, 20_000, csg::MAX_BORDES_HUECOS).unwrap();
        // El area de la union en el alzado: 1 + 1 - 0,25.
        let esperado = 4.0 * 0.3 * 3.0 - 1.75 * 0.3;
        assert!(
            (solidos::volumen(&r) - esperado).abs() < 1e-6,
            "{}",
            solidos::volumen(&r)
        );
    }

    #[test]
    fn un_elemento_que_pasa_del_tope_se_corta_solo_cerca_del_hueco() {
        // Con un tope de 8 triangulos el muro (12) «es grande»: se cortan
        // solo los triangulos que tocan la caja del hueco.
        let muro = caja([0.0, 0.0, 0.0], [20.0, 0.3, 3.0]);
        let hueco = caja([9.0, -0.1, 1.0], [10.0, 0.4, 2.0]);
        let mut r = restar_cerca(&muro, &hueco, 8, csg::MAX_BORDES).unwrap();
        coser::coser(&mut r, 1.0);
        let esperado = 20.0 * 0.3 * 3.0 - 0.3;
        assert!(
            (solidos::volumen(&r) - esperado).abs() < 1e-6,
            "{}",
            solidos::volumen(&r)
        );
        // Y queda cerrado como lo ve un visor (en f32): lo cortado y lo
        // demas, cosidos.
        let m = r.a_malla(None);
        let clave = |i: u32| {
            let k = i as usize * 3;
            [0, 1, 2].map(|q| (m.posiciones[k + q] + 0.0).to_bits())
        };
        let mut lados: HashMap<([u32; 3], [u32; 3]), u32> = HashMap::new();
        for t in m.indices.chunks_exact(3) {
            for j in 0..3 {
                let (a, b) = (clave(t[j]), clave(t[(j + 1) % 3]));
                if a != b {
                    *lados.entry((a.min(b), a.max(b))).or_default() += 1;
                }
            }
        }
        let sueltos = lados.values().filter(|v| **v != 2).count();
        assert_eq!(sueltos, 0, "el resultado no es cerrado");
        // Si hasta lo de cerca pasa del tope, no se hace (y se cuenta).
        assert!(restar_cerca(&muro, &hueco, 2, csg::MAX_BORDES).is_none());
    }
}
