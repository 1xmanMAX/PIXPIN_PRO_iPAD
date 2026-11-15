//! **La escena**: lo que se dibuja de un Revit, ya listo para un visor. Es
//! el camino directo de las mallas (sin pasar por un IFC de texto):
//!
//! - cada elemento de obra con su clase IFC como la escribe el esquema
//!   (`IfcWall`), su nombre («Familia:Tipo:Id», como exporta Revit), su
//!   familia, su tipo, su categoria, su nivel y una clave estable (el mismo
//!   GlobalId que le da [`crate::Revit::a_ifc`]);
//! - su geometria en **metros**, ya colocada, partida en piezas por
//!   material: el vidrio de una ventana va aparte de su marco, con su color
//!   y su transparencia;
//! - los niveles que son plantas, con su cota en metros.
//!
//! Lo que no es obra (el modelo analitico, las masas, las cajas de seccion,
//! los huecos, lo que es de una vista) no sale. De una familia (`.rfa`)
//! salen sus formas.
//!
//! ```no_run
//! let rvt = lector_rvt::Revit::abrir_archivo("obra.rvt".as_ref())?;
//! let escena = rvt.escena(lector_rvt::geometria::Detalle::Medio)?;
//! for e in &escena.elementos {
//!     for p in &e.piezas {
//!         // p.posiciones (metros), p.indices (triangulos), p.color (RGBA)
//!     }
//! }
//! # Ok::<(), lector_rvt::Error>(())
//! ```

use crate::geometria::{Detalle, GeometriaModelo};
use crate::modelo::Modelo;
use crate::{Resultado, Revit, TipoDocumento, ifc};
use std::collections::HashMap;

/// Un pie en metros (las coordenadas de Revit van en pies).
pub const PIE: f64 = 0.3048;

/// Una planta del edificio.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NivelEscena {
    /// El ElementId del nivel.
    pub id: u32,
    pub nombre: String,
    /// La cota, en metros.
    pub cota: f64,
    /// La clave estable (el GlobalId de su `IfcBuildingStorey` en el IFC).
    pub global_id: String,
}

/// Un trozo de la malla de un elemento con un solo color.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Pieza {
    /// El material de Revit (su ElementId), si las caras lo traen.
    pub material: Option<u32>,
    /// RGBA de 0 a 1: el del material (con su transparencia); sin
    /// material, el del primer material del elemento o el de su clase.
    pub color: [f32; 4],
    /// Los puntos, en metros (x, y en planta; z hacia arriba).
    pub posiciones: Vec<[f32; 3]>,
    /// Tres por triangulo, en sentido antihorario visto desde fuera.
    pub indices: Vec<u32>,
}

/// Un elemento de la escena.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ElementoEscena {
    /// El ElementId.
    pub id: u32,
    /// La clase IFC como la escribe el esquema (`IfcWall`, `IfcDoor`…).
    pub clase_ifc: &'static str,
    /// La categoria de Revit (`OST_Walls`…), si se conoce.
    pub categoria: Option<String>,
    /// «Familia:Tipo:Id» (una habitacion, su nombre).
    pub nombre: String,
    pub familia: String,
    pub tipo: String,
    /// La clave estable (el GlobalId del producto en el IFC).
    pub global_id: String,
    /// Su planta: el indice en [`Escena::niveles`].
    pub nivel: Option<usize>,
    pub piezas: Vec<Pieza>,
}

impl ElementoEscena {
    pub fn triangulos(&self) -> usize {
        self.piezas.iter().map(|p| p.indices.len() / 3).sum()
    }
}

/// Lo que se dibuja de un documento.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Escena {
    pub niveles: Vec<NivelEscena>,
    pub elementos: Vec<ElementoEscena>,
    pub triangulos: usize,
}

/// El color de una clase IFC cuando no hay material (la misma paleta que
/// usa lector-ifc para un IFC sin estilos).
pub fn color_de_clase(clase: &str) -> [f32; 4] {
    let t = clase
        .strip_prefix("Ifc")
        .or_else(|| clase.strip_prefix("IFC"))
        .unwrap_or(clase)
        .to_ascii_uppercase();
    geometria_comun::paleta::color_de_clase(&t)
}

/// Los colores de los materiales del modelo (con su transparencia), por id.
pub fn colores_de_materiales(m: &Modelo) -> HashMap<u32, [f32; 4]> {
    m.materiales
        .iter()
        .filter_map(|mt| {
            let c = mt.color?;
            let alfa = (1.0 - mt.transparencia.clamp(0.0, 1.0)) as f32;
            Some((
                mt.id,
                [
                    f32::from(c.r) / 255.0,
                    f32::from(c.g) / 255.0,
                    f32::from(c.b) / 255.0,
                    alfa,
                ],
            ))
        })
        .collect()
}

/// **Cuantos triangulos va a entregar [`recorrer`], como mucho** (los que
/// tiene lo que se dibuja, antes de quitar las caras repetidas): para que
/// un visor aparte el sitio de una vez, sin ir mudando sus listas mientras
/// crecen (cada mudanza tiene a la vez la vieja y la nueva).
pub fn triangulos_previstos(
    m: &Modelo,
    g: &GeometriaModelo,
    categoria_familia: Option<&str>,
) -> usize {
    ifc::dibujables(m, g, categoria_familia.is_some())
        .iter()
        .filter(|e| ifc::clase_ifc(e) != "IFCSPACE")
        .fold(0usize, |n, e| {
            n.saturating_add(g.triangulos_del_mundo(e.id))
        })
}

/// Arma la escena de un modelo y su geometria ya leidos, entregando cada
/// elemento a `f` (para no tenerlos todos a la vez). `semilla` es la de los
/// GlobalId (el GUID del documento) y `categoria_familia` la categoria de
/// una familia (`PartAtom`), que da la clase de sus formas. Devuelve los
/// niveles.
pub fn recorrer(
    m: &Modelo,
    g: &GeometriaModelo,
    semilla: &str,
    categoria_familia: Option<&str>,
    mut f: impl FnMut(ElementoEscena),
) -> Vec<NivelEscena> {
    let familia = categoria_familia.is_some();
    let clase_familia = categoria_familia.and_then(ifc::clase_de_categoria);
    let plantas: Vec<&crate::modelo::NivelModelo> = m
        .niveles
        .iter()
        .filter(|n| n.planta != Some(false))
        .collect();
    let indice: HashMap<u32, usize> = plantas.iter().enumerate().map(|(k, n)| (n.id, k)).collect();
    let colores = colores_de_materiales(m);
    let dibujables = ifc::dibujables(m, g, familia);
    // Lo que una escalera o una barandilla repite de sus partes, fuera.
    let partes = ifc::triangulos_de_las_partes(&dibujables, g);
    // Y las caras calcadas sobre las de otro elemento.
    let dueños = ifc::dueños_de_las_caras(&dibujables, g, &partes);
    for (k, e) in dibujables.into_iter().enumerate() {
        if ifc::clase_ifc(e) == "IFCSPACE" {
            continue;
        }
        let mut malla = g.mundo(e.id);
        if !partes.is_empty() && ifc::es_conjunto(&e.clase) {
            malla.quitar_triangulos(|t| partes.contains(&ifc::huella_sin_sentido(t)));
        }
        let k = k as u32;
        malla.quitar_triangulos(|t| {
            dueños
                .get(&ifc::huella_con_sentido(t))
                .is_some_and(|d| *d != k)
        });
        if malla.vacia() {
            continue;
        }
        let clase = if ifc::exportable(e) {
            ifc::clase_ifc_canonica(e)
        } else {
            clase_familia.unwrap_or("IfcBuildingElementProxy")
        };
        let propio = e.materiales.first().and_then(|k| colores.get(k)).copied();
        let mut piezas = Vec::new();
        for (material, indices) in malla.agrupar(|t| ifc::material_de_tramo(m, t)) {
            let color = colores
                .get(&material)
                .copied()
                .or(propio)
                .unwrap_or_else(|| color_de_clase(clase));
            // Solo los vertices que usa la pieza, renumerados.
            let mut nuevo: HashMap<u32, u32> = HashMap::with_capacity(indices.len() / 2);
            let mut posiciones: Vec<[f32; 3]> = Vec::new();
            let indices: Vec<u32> = indices
                .iter()
                .map(|i| {
                    *nuevo.entry(*i).or_insert_with(|| {
                        let p = malla
                            .posiciones
                            .get(*i as usize)
                            .copied()
                            .unwrap_or([0.0; 3]);
                        posiciones.push([
                            (f64::from(p[0]) * PIE) as f32,
                            (f64::from(p[1]) * PIE) as f32,
                            (f64::from(p[2]) * PIE) as f32,
                        ]);
                        (posiciones.len() - 1) as u32
                    })
                })
                .collect();
            piezas.push(Pieza {
                material: (material != 0).then_some(material),
                color,
                posiciones,
                indices,
            });
        }
        let n = ifc::nombres(e, &|id| m.elemento(id));
        f(ElementoEscena {
            id: e.id,
            clase_ifc: clase,
            categoria: e.categoria_nombre.clone(),
            nombre: n.nombre,
            familia: n.familia,
            tipo: n.tipo,
            global_id: ifc::global_id(semilla, &format!("elemento-{}", e.id)),
            nivel: m
                .planta_de(e, || ifc::caja_dibujada(m, &malla))
                .and_then(|n| indice.get(&n))
                .copied(),
            piezas,
        });
    }
    plantas
        .iter()
        .map(|n| NivelEscena {
            id: n.id,
            nombre: n.nombre.clone(),
            cota: n.cota_pies * PIE,
            global_id: ifc::global_id(semilla, &format!("nivel-{}", n.id)),
        })
        .collect()
}

impl Revit {
    /// La escena del documento (ver [`crate::escena`]): lee el modelo y la
    /// geometria y entrega cada elemento a `f`. Devuelve los niveles.
    pub fn dibujar(
        &self,
        detalle: Detalle,
        f: impl FnMut(ElementoEscena),
    ) -> Resultado<Vec<NivelEscena>> {
        let (m, g) = crate::modelo::construir_con_geometria(self, detalle)?;
        let semilla = self.info().guid.clone().unwrap_or_default();
        let categoria = (self.tipo() == TipoDocumento::Familia).then(|| {
            self.familia()
                .and_then(|f| f.categoria_revit.clone())
                .unwrap_or_default()
        });
        Ok(recorrer(&m, &g, &semilla, categoria.as_deref(), f))
    }

    /// La escena entera en memoria.
    pub fn escena(&self, detalle: Detalle) -> Resultado<Escena> {
        let mut e = Escena::default();
        e.niveles = self.dibujar(detalle, |x| {
            e.triangulos += x.triangulos();
            e.elementos.push(x);
        })?;
        Ok(e)
    }
}

impl ElementoEscena {
    /// **Las aristas que marcan la forma del elemento**, para dibujarlas
    /// encima de las caras: cada una son dos puntos (en metros). Salen las
    /// que doblan mas de `grados` (30 es lo usual), los bordes sueltos y el
    /// limite entre dos materiales; no salen las diagonales de una cara
    /// plana ni las generatrices de un cilindro.
    ///
    /// Se calculan sobre el elemento entero, con los vertices soldados por
    /// posicion: un visor que las calcule pieza a pieza dibuja dos veces la
    /// arista donde se tocan dos materiales, y como borde suelto la que
    /// queda entre el marco y el vidrio de una ventana.
    pub fn aristas(&self, grados: f32) -> Vec<[[f32; 3]; 2]> {
        use geometria_comun::aristas::{Lados, Soldados};
        // Los vertices de todas las piezas, soldados por posicion.
        let nv: usize = self.piezas.iter().map(|p| p.posiciones.len()).sum();
        let nt: usize = self.piezas.iter().map(|p| p.indices.len() / 3).sum();
        let mut sol: Soldados<[u32; 3], [f32; 3]> = Soldados::con_capacidad(nv);
        let mut lados: Lados<[f32; 3]> = Lados::con_capacidad(nt);
        for (k, pieza) in self.piezas.iter().enumerate() {
            let v: Vec<u32> = pieza
                .posiciones
                .iter()
                .map(|p| sol.id(p.map(|x| (x + 0.0).to_bits()), *p))
                .collect();
            for t in pieza.indices.chunks_exact(3) {
                let (Some(&a), Some(&b), Some(&c)) = (
                    v.get(t[0] as usize),
                    v.get(t[1] as usize),
                    v.get(t[2] as usize),
                ) else {
                    continue;
                };
                if a == b || b == c || a == c {
                    continue;
                }
                let pos = &sol.pos;
                let (pa, pb, pc) = (pos[a as usize], pos[b as usize], pos[c as usize]);
                let u = [pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]];
                let w = [pc[0] - pa[0], pc[1] - pa[1], pc[2] - pa[2]];
                let n = [
                    u[1] * w[2] - u[2] * w[1],
                    u[2] * w[0] - u[0] * w[2],
                    u[0] * w[1] - u[1] * w[0],
                ];
                let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                if l.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
                    continue;
                }
                let n = [n[0] / l, n[1] / l, n[2] / l];
                lados.triangulo(a, b, c, n, k as u32);
            }
        }
        let umbral = grados.to_radians().cos();
        let pos = &sol.pos;
        let mut out: Vec<[[f32; 3]; 2]> = lados
            .aristas(|n0, n1| n0[0] * n1[0] + n0[1] * n1[1] + n0[2] * n1[2] < umbral)
            .into_iter()
            .map(|(a, b)| [pos[a as usize], pos[b as usize]])
            .collect();
        // En un orden fijo (el del mapa cambia de una corrida a otra).
        out.sort_by(|x, y| {
            let k = |s: &[[f32; 3]; 2]| [s[0], s[1]].map(|p| p.map(f32::to_bits));
            k(x).cmp(&k(y))
        });
        out
    }
}

/// La marca del bufer de [`serializar`].
pub const MAGIA: &[u8; 4] = b"LRVE";
/// La version del bufer de [`serializar`].
pub const VERSION: u32 = 1;

/// La escena en un bufer binario compacto, para quien no la lee desde Rust
/// (la API en C lo da tal cual: `lrvt_scene_buffer`; ver `lector_rvt.h`).
/// Little-endian, sin relleno; un texto es su largo en bytes (`u32`) y su
/// UTF-8:
///
/// ```text
/// "LRVE"  4 bytes, version u32 (1)
/// n_niveles u32, y por nivel:      id u32, cota f64 (m), nombre, global_id
/// n_elementos u32, y por elemento: id u32, nivel i32 (indice, o -1),
///     clase_ifc, categoria, nombre, familia, tipo, global_id,
///     n_piezas u32, y por pieza:   material u32 (0: ninguno), color 4 f32
///         (RGBA), n_vert u32, n_ind u32, n_vert*3 f32 (x, y, z en metros),
///         n_ind u32 (triangulos)
/// ```
pub fn serializar(e: &Escena) -> Vec<u8> {
    fn u32le(v: &mut Vec<u8>, x: u32) {
        v.extend_from_slice(&x.to_le_bytes());
    }
    fn texto(v: &mut Vec<u8>, s: &str) {
        u32le(v, s.len() as u32);
        v.extend_from_slice(s.as_bytes());
    }
    let bytes: usize = e
        .elementos
        .iter()
        .flat_map(|x| &x.piezas)
        .map(|p| p.posiciones.len() * 12 + p.indices.len() * 4 + 32)
        .sum();
    let mut v = Vec::with_capacity(bytes + e.elementos.len() * 160 + 64);
    v.extend_from_slice(MAGIA);
    u32le(&mut v, VERSION);
    u32le(&mut v, e.niveles.len() as u32);
    for n in &e.niveles {
        u32le(&mut v, n.id);
        v.extend_from_slice(&n.cota.to_le_bytes());
        texto(&mut v, &n.nombre);
        texto(&mut v, &n.global_id);
    }
    u32le(&mut v, e.elementos.len() as u32);
    for x in &e.elementos {
        u32le(&mut v, x.id);
        let nivel = x.nivel.and_then(|k| i32::try_from(k).ok()).unwrap_or(-1);
        v.extend_from_slice(&nivel.to_le_bytes());
        texto(&mut v, x.clase_ifc);
        texto(&mut v, x.categoria.as_deref().unwrap_or(""));
        texto(&mut v, &x.nombre);
        texto(&mut v, &x.familia);
        texto(&mut v, &x.tipo);
        texto(&mut v, &x.global_id);
        u32le(&mut v, x.piezas.len() as u32);
        for p in &x.piezas {
            u32le(&mut v, p.material.unwrap_or(0));
            for c in p.color {
                v.extend_from_slice(&c.to_le_bytes());
            }
            u32le(&mut v, p.posiciones.len() as u32);
            u32le(&mut v, p.indices.len() as u32);
            for q in &p.posiciones {
                for c in q {
                    v.extend_from_slice(&c.to_le_bytes());
                }
            }
            for i in &p.indices {
                u32le(&mut v, *i);
            }
        }
    }
    v
}
