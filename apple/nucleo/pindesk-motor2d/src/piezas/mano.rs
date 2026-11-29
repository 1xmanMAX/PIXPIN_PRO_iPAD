//! **La pieza que se lleva en la mano** y como se pone al tocar la capa
//! (`ManoDePiezas` del movil, la herramienta `Herramienta::Piezas`).
//!
//! El panel deja aqui la receta elegida ([`ManoDePiezas::coger`]) y la mano
//! del anfitrion llama a [`ManoDePiezas::tocar`] con cada clic:
//!
//! - casi todas se ponen **de un toque** y devuelven a elegir, con la pieza
//!   marcada para moverla;
//! - el **bocadillo** y la **flecha curva** piden dos: el punto senalado y
//!   el sitio de la caja; de donde sale y a donde llega;
//! - la **insignia** y el **visto bueno** se quedan en la mano: varias
//!   seguidas, numeradas solas;
//! - el **kit de revision** pone la cabecera y el acta con el primer toque y
//!   deja en la mano la insignia: cada punto nuevo entra en el acta.
//!
//! **La pieza cae en la zona visible** (Android 0.250): el panel le dice a
//! la mano que se ve del documento ([`ManoDePiezas::zona_visible`]), y lo
//! puesto con un toque junto al panel se corre lo justo para no quedar
//! debajo; «Poner» ([`ManoDePiezas::poner_a_la_vista`]) lo deja en su centro.

use super::construir::{self, Medidor};
use super::en_escena::{self, casillas};
use super::zona_visible::{self, Caja};
use super::{ColorDePieza, Receta, TipoDePieza};
use crate::Elemento;
use crate::escena::Escena;
use crate::vector::Punto2;

/// A cuantos pixeles de diseno de una casilla el visto se va a ella.
pub const RADIO_DE_CASILLA: f64 = 16.0;

/// Lo que se pone en vez de una pieza: la nube de revision, que no tiene
/// receta (es la `line` con `nubeRadio` de siempre).
#[derive(Debug, Clone, PartialEq)]
pub enum EnLaMano {
    Pieza(Receta),
    Nube,
}

/// Lo que paso con un toque.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Toque {
    /// No habia nada en la mano.
    #[default]
    Nada,
    /// Primer toque de una pieza de dos: se apunto, falta el segundo.
    Primero,
    /// Se puso algo (estos ids). Con `terminar`, la mano se vacio y el
    /// anfitrion vuelve a elegir con lo puesto marcado.
    Puesto { ids: Vec<u64>, terminar: bool },
}

#[derive(Debug, Clone, Default)]
pub struct ManoDePiezas {
    en_la_mano: Option<EnLaMano>,
    /// Con el kit en la mano, el acta que va con la cabecera.
    acta_del_kit: Option<Receta>,
    /// El primer toque de una pieza de dos.
    pub primer_toque: Option<Punto2>,
    /// El texto del punto que se va a poner (la insignia siguiente lo lleva
    /// al acta).
    pub texto_del_punto: String,
    /// Sube con cada cambio, para que la interfaz se entere.
    pub cambios: u32,
    /// **Lo que se ve de la capa**, en sus unidades, con el panel de piezas
    /// abierto: lo que el panel y la barra dejan libre. Lo pone el panel;
    /// `None` si no se sabe: entonces no se corre nada.
    pub zona_visible: Option<Caja>,
    /// Con [`ManoDePiezas::poner_a_la_vista`] en marcha: lo siguiente se
    /// pone centrado en la zona visible, no donde se toco.
    centrar: bool,
}

impl ManoDePiezas {
    pub fn en_la_mano(&self) -> Option<&EnLaMano> {
        self.en_la_mano.as_ref()
    }

    /// El tipo de lo cogido, si es una pieza.
    pub fn tipo(&self) -> Option<TipoDePieza> {
        match &self.en_la_mano {
            Some(EnLaMano::Pieza(r)) => Some(r.tipo),
            _ => None,
        }
    }

    /// Si lo cogido es el kit (cabecera con su acta).
    pub fn es_kit(&self) -> bool {
        self.acta_del_kit.is_some()
    }

    /// Coge `receta` para ponerla; con `acta`, es el kit de revision.
    pub fn coger(&mut self, receta: Receta, acta: Option<Receta>) {
        if self.en_la_mano == Some(EnLaMano::Pieza(receta.clone())) && self.acta_del_kit == acta {
            return;
        }
        self.en_la_mano = Some(EnLaMano::Pieza(receta));
        self.acta_del_kit = acta;
        self.primer_toque = None;
        self.cambios += 1;
    }

    /// Coge la nube de revision.
    pub fn coger_nube(&mut self) {
        if self.en_la_mano == Some(EnLaMano::Nube) {
            return;
        }
        self.en_la_mano = Some(EnLaMano::Nube);
        self.acta_del_kit = None;
        self.primer_toque = None;
        self.cambios += 1;
    }

    pub fn soltar(&mut self) {
        if self.en_la_mano.is_none() && self.primer_toque.is_none() {
            return;
        }
        self.en_la_mano = None;
        self.acta_del_kit = None;
        self.primer_toque = None;
        self.cambios += 1;
    }

    /// Si la pieza cogida pide dos toques (el bocadillo y la flecha curva):
    /// esas no se ponen con «Poner».
    pub fn de_dos_toques(&self) -> bool {
        matches!(
            self.tipo(),
            Some(TipoDePieza::Bocadillo | TipoDePieza::Flecha)
        )
    }

    /// La zona visible, si tiene algo dentro.
    fn zona(&self) -> Option<Caja> {
        self.zona_visible.filter(Caja::con_area)
    }

    /// **«Poner»** (Android 0.250): lo cogido, centrado en lo que se ve
    /// ([`ManoDePiezas::zona_visible`]). `None` si no se sabe la zona, no hay
    /// nada en la mano o la pieza pide dos toques: entonces se pone tocando,
    /// como siempre.
    pub fn poner_a_la_vista(
        &mut self,
        escena: &mut Escena,
        k: f64,
        medidor: &Medidor,
        ahora: i64,
    ) -> Option<Toque> {
        if self.en_la_mano.is_none() || self.de_dos_toques() {
            return None;
        }
        let zona = self.zona()?;
        let (x, y) = zona.centro();
        self.centrar = true;
        let t = self.tocar(
            escena,
            Punto2::nuevo(x as f32, y as f32),
            k,
            &[],
            medidor,
            ahora,
        );
        self.centrar = false;
        Some(t)
    }

    /// `elementos`, corridos para que se vean enteros en la zona visible (o
    /// a su centro, con «Poner»).
    fn a_la_vista(&self, elementos: Vec<Elemento>) -> Vec<Elemento> {
        a_la_vista(self.zona(), self.centrar, elementos)
    }

    /// Si la pieza cogida se queda en la mano despues de ponerla.
    pub fn se_queda(&self) -> bool {
        matches!(
            self.tipo(),
            Some(TipoDePieza::Insignia | TipoDePieza::Visto)
        )
    }

    /// **Un toque en `p`** (unidades de la capa) con lo cogido. `k` es la
    /// escala de la capa ([`super::escala`]); `casillas` las ☐ de lo de
    /// debajo, si el visor las sabe.
    #[allow(clippy::too_many_arguments)]
    pub fn tocar(
        &mut self,
        escena: &mut Escena,
        p: Punto2,
        k: f64,
        casillas_de_debajo: &[[f32; 4]],
        medidor: &Medidor,
        ahora: i64,
    ) -> Toque {
        let k = if k.is_finite() && k > 0.0 { k } else { 1.0 };
        let Some(cogido) = self.en_la_mano.clone() else {
            return Toque::Nada;
        };
        let receta = match cogido {
            EnLaMano::Nube => {
                let (w, h) = (220.0 * k as f32, 130.0 * k as f32);
                let e = crate::nube_revision::nube(
                    p.x - w / 2.0,
                    p.y - h / 2.0,
                    w,
                    h,
                    crate::nube_revision::RADIO_DE_FABRICA * k as f32,
                    crate::excalidraw::color_desde(Some(&serde_json::Value::from(
                        super::tintas::ROJO,
                    )))
                    .unwrap_or(crate::ColorRgba::opaco(0.88, 0.19, 0.19)),
                    2.0 * k as f32,
                );
                let v = self.a_la_vista(vec![e]);
                return self.acabar(escena, v);
            }
            EnLaMano::Pieza(r) => r.con_escala(k),
        };
        let (px, py) = (p.x as f64, p.y as f64);
        let grupo = construir::grupo_nuevo(ahora);
        let hacer =
            |r: &Receta, x: f64, y: f64| construir::construir_en(r, &grupo, x, y, medidor, ahora);
        // Lo de un toque, corrido para que se vea entero.
        let (zona, centrar) = (self.zona(), self.centrar);
        let hacer_a_la_vista =
            |r: &Receta, x: f64, y: f64| a_la_vista(zona, centrar, hacer(r, x, y));
        match receta.tipo {
            TipoDePieza::Bocadillo => {
                let Some(punta) = self.primer_toque else {
                    self.primer_toque = Some(p);
                    self.cambios += 1;
                    return Toque::Primero;
                };
                let r = receta
                    .con_n("dx", (punta.x - p.x) as f64)
                    .con_n("dy", (punta.y - p.y) as f64);
                self.acabar(escena, hacer(&r, px, py))
            }
            TipoDePieza::Flecha => {
                let Some(inicio) = self.primer_toque else {
                    self.primer_toque = Some(p);
                    self.cambios += 1;
                    return Toque::Primero;
                };
                // Del color de la pieza de la que sale.
                let color = en_escena::enganche_en(escena, inicio)
                    .and_then(|id| en_escena::pieza_de(escena, id))
                    .map_or(receta.color, |pu| pu.receta.color);
                let r = receta
                    .con_color(color)
                    .con_n("dx", (p.x - inicio.x) as f64)
                    .con_n("dy", (p.y - inicio.y) as f64);
                let puestos = hacer(&r, inicio.x as f64, inicio.y as f64);
                escena.abrir_paso();
                let t = self.acabar(escena, puestos);
                if let Toque::Puesto { ids, .. } = &t
                    && let Some(f) = ids.first()
                {
                    en_escena::enganchar(escena, *f, inicio, p);
                }
                escena.cerrar_paso();
                t
            }
            TipoDePieza::Insignia => {
                let n = en_escena::numero_siguiente(escena) as f64;
                let texto = std::mem::take(&mut self.texto_del_punto);
                let mut r = receta.con_n("numero", n);
                if !texto.trim().is_empty() {
                    r = r.con("texto", texto.trim());
                }
                let ids = poner(escena, hacer_a_la_vista(&r, px, py));
                self.cambios += 1;
                Toque::Puesto {
                    ids,
                    terminar: false,
                }
            }
            TipoDePieza::Visto => {
                let radio = (RADIO_DE_CASILLA * k) as f32;
                let ids = match casillas::mas_cercana(casillas_de_debajo, (p.x, p.y), radio) {
                    Some(c) => {
                        let lado = (c[2] - c[0]).max(c[3] - c[1]) as f64 * 1.2;
                        let r = receta.con_n("tamano", lado);
                        poner(
                            escena,
                            hacer(
                                &r,
                                ((c[0] + c[2]) / 2.0) as f64,
                                ((c[1] + c[3]) / 2.0) as f64,
                            ),
                        )
                    }
                    None => poner(escena, hacer_a_la_vista(&receta, px, py)),
                };
                self.cambios += 1;
                Toque::Puesto {
                    ids,
                    terminar: false,
                }
            }
            TipoDePieza::Circulo => {
                let (w, h) = (receta.n("w", 120.0 * k), receta.n("h", 60.0 * k));
                let e = hacer_a_la_vista(&receta, px - w / 2.0, py - h / 2.0);
                self.acabar(escena, e)
            }
            TipoDePieza::Marcador => {
                let (w, h) = (receta.n("w", 160.0 * k), receta.n("h", 24.0 * k));
                let e = hacer_a_la_vista(&receta, px - w / 2.0, py - h / 2.0);
                self.acabar(escena, e)
            }
            TipoDePieza::Subrayado => {
                let w = receta.n("ancho", 160.0 * k);
                let e = hacer_a_la_vista(&receta, px - w / 2.0, py);
                self.acabar(escena, e)
            }
            _ => match self.acta_del_kit.clone() {
                None => {
                    let e = hacer_a_la_vista(&receta, px, py);
                    self.acabar(escena, e)
                }
                Some(acta) => {
                    // El kit: la cabecera donde se toco y el acta debajo;
                    // despues, las insignias.
                    let cabecera = hacer(&receta, px, py);
                    let acta = acta
                        .con_escala(k)
                        .con("cuerpo", en_escena::cuerpo_del_acta(escena));
                    let grupo_acta = construir::grupo_nuevo(ahora + 1);
                    let mut suelta =
                        construir::construir_en(&acta, &grupo_acta, 0.0, 0.0, medidor, ahora);
                    let arriba = caja_de(&cabecera);
                    let suya = caja_de(&suelta);
                    let (dx, dy) = (
                        arriba.0 - suya.0 + 6.0 * k as f32,
                        arriba.3 - suya.1 + 26.0 * k as f32,
                    );
                    for e in &mut suelta {
                        e.mover(dx, dy);
                    }
                    let mut todo = cabecera;
                    todo.extend(suelta);
                    let ids = poner(escena, self.a_la_vista(todo));
                    self.en_la_mano = Some(EnLaMano::Pieza(Receta::nueva(
                        TipoDePieza::Insignia,
                        receta.color,
                    )));
                    self.acta_del_kit = None;
                    self.cambios += 1;
                    Toque::Puesto {
                        ids,
                        terminar: false,
                    }
                }
            },
        }
    }

    /// Pone `elementos` en un solo paso y vacia la mano.
    fn acabar(&mut self, escena: &mut Escena, elementos: Vec<Elemento>) -> Toque {
        self.en_la_mano = None;
        self.acta_del_kit = None;
        self.primer_toque = None;
        self.cambios += 1;
        let ids = poner(escena, elementos);
        Toque::Puesto {
            ids,
            terminar: true,
        }
    }

    /// **Un circulo a mano alrededor de lo marcado** (`marcados`, ids de la
    /// escena). Vacio si no hay nada marcado.
    pub fn rodear(
        &mut self,
        escena: &mut Escena,
        marcados: &[u64],
        color: ColorDePieza,
        k: f64,
        medidor: &Medidor,
        ahora: i64,
    ) -> Vec<u64> {
        let cajas: Vec<(f32, f32, f32, f32)> = marcados
            .iter()
            .filter_map(|id| escena.buscar(*id))
            .filter(|e| !e.borrado)
            .map(Elemento::caja)
            .collect();
        if cajas.is_empty() {
            return Vec::new();
        }
        let caja = cajas.iter().fold(cajas[0], |a, b| {
            (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))
        });
        self.cambios += 1;
        poner(escena, circulo_en(caja, color, k, None, medidor, ahora))
    }
}

/// `elementos`, corridos para que se vean enteros en `zona` (o a su centro,
/// con `centrar`). Sin zona, tal cual.
fn a_la_vista(zona: Option<Caja>, centrar: bool, mut elementos: Vec<Elemento>) -> Vec<Elemento> {
    let (Some(zona), Some(caja)) = (zona, super::muestra::caja_de(&elementos)) else {
        return elementos;
    };
    let (dx, dy) = zona_visible::encajar(caja, zona, centrar);
    if dx != 0.0 || dy != 0.0 {
        for e in &mut elementos {
            e.mover(dx as f32, dy as f32);
        }
    }
    elementos
}

/// La caja de unos elementos.
fn caja_de(v: &[Elemento]) -> (f32, f32, f32, f32) {
    v.iter()
        .map(Elemento::caja)
        .fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |a, b| {
            (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))
        })
}

/// Mete los elementos en un paso de deshacer y devuelve sus ids.
pub fn poner(escena: &mut Escena, elementos: Vec<Elemento>) -> Vec<u64> {
    let abierto_aqui = !escena.paso_abierto();
    escena.abrir_paso();
    let ids = elementos.into_iter().map(|e| escena.anadir(e)).collect();
    if abierto_aqui {
        escena.cerrar_paso();
    }
    ids
}

/// **Un circulo a mano alrededor de `caja`** (`PiezasSobreTexto.circulo`).
/// `tinta`: otro color que el de la paleta (`#rrggbb`).
pub fn circulo_en(
    caja: (f32, f32, f32, f32),
    color: ColorDePieza,
    k: f64,
    tinta: Option<&str>,
    medidor: &Medidor,
    ahora: i64,
) -> Vec<Elemento> {
    let (x0, y0, x1, y1) = caja;
    let mut r = Receta::nueva(TipoDePieza::Circulo, color)
        .con_escala(k)
        .con_n("w", (x1 - x0) as f64)
        .con_n("h", (y1 - y0) as f64);
    if let Some(t) = tinta {
        r = r.con("tinta", t);
    }
    construir::construir_en(
        &r,
        &construir::grupo_nuevo(ahora),
        x0 as f64,
        y0 as f64,
        medidor,
        ahora,
    )
}

/// **Un subrayado ondulado bajo cada renglon de `cajas`**: una sola pieza.
pub fn subrayado_en(
    cajas: &[(f32, f32, f32, f32)],
    color: ColorDePieza,
    k: f64,
    tinta: Option<&str>,
    medidor: &Medidor,
    ahora: i64,
) -> Vec<Elemento> {
    let buenas: Vec<_> = cajas
        .iter()
        .copied()
        .filter(|c| c.2 > c.0 && c.3 > c.1)
        .collect();
    let Some(primera) = buenas.first().copied() else {
        return Vec::new();
    };
    let relativas: Vec<[f64; 4]> = buenas
        .iter()
        .map(|c| {
            [
                (c.0 - primera.0) as f64,
                (c.1 - primera.1) as f64,
                (c.2 - primera.0) as f64,
                (c.3 - primera.1) as f64,
            ]
        })
        .collect();
    let mut r = Receta::nueva(TipoDePieza::Subrayado, color)
        .con_escala(k)
        .con("cajas", super::geometria::cajas_a_texto(&relativas));
    if let Some(t) = tinta {
        r = r.con("tinta", t);
    }
    construir::construir_en(
        &r,
        &construir::grupo_nuevo(ahora),
        primera.0 as f64,
        primera.1 as f64,
        medidor,
        ahora,
    )
}
