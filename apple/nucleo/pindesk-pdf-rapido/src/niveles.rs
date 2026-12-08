//! **Los niveles de optimizacion del lector de PDF** (Android `2becaa6d`,
//! `pdf/NivelesDelPdf.kt`; el dueno: «como la libreria PDF es nuestra,
//! aplicarle lo de los CAD: unos diez niveles; el PDF se abre en maxima
//! calidad, si no va bien se sube un nivel, dos, tres... hasta que va bien y
//! se queda ahi; se guarda y se va prediciendo que nivel necesita cada PDF;
//! como ultimo nivel, el modo imagen. Todo automatico»).
//!
//! Es lo de los planos (`pindesk_geom::ritmo::ControlDeNiveles` y
//! `AprendizDeNiveles`, los mismos) con las piezas de este lector: la hoja
//! base (la pagina entera, siempre) y encima las teselas del motor propio
//! ([`crate::teselas`]), pedidas mientras se mueve y al parar.
//!
//! | nivel | planear al moverse | anillo | arriba | presupuesto | teselas al moverse | filtro al moverse | capas al moverse | al parar |
//! |-------|--------------------|--------|--------|-------------|--------------------|-------------------|------------------|----------|
//! | 0  | en cada fotograma | 0,5  | si | 100 % | exactas            | si | todas | exactas (el lector de siempre) |
//! | 1  | cada 50 ms        | 0,5  | no | 100 % | exactas            | si | todas | exactas |
//! | 2  | cada 80 ms        | 0,5  | no | 80 %  | exactas            | si | todas | exactas |
//! | 3  | cada 120 ms       | 0,25 | no | 60 %  | exactas            | si | 2     | exactas |
//! | 4  | cada 120 ms       | 0,25 | no | 50 %  | un escalon mas bastas (× 0,71) | si | 2 | exactas |
//! | 5  | cada 200 ms       | 0,15 | no | 40 %  | un escalon         | no | 2     | exactas |
//! | 6  | cada 250 ms       | 0    | no | 30 %  | dos escalones (× 0,5) | no | 1  | exactas |
//! | 7  | cada 400 ms       | 0    | no | 25 %  | dos escalones      | no | 1     | exactas |
//! | 8  | nada              | 0    | no | 25 %  | —                  | no | 1     | exactas |
//! | 9  | nada              | 0    | no | 20 %  | —                  | no | 1     | exactas, 200 ms despues |
//! | 10 | **modo imagen**: ni una tesela; lo que se ve, una sola imagen del motor propio, la misma al moverse y rehecha al parar | | | | | no | 0 | la imagen, 160 ms despues |
//!
//! - **El 0 es el lector de siempre**: en Windows el plan se hacia en cada
//!   fotograma que se pintaba (Android, cada 50 ms), y asi sigue.
//! - **Desde el 8 no se pide nada al moverse**: se ve lo que ya habia (la
//!   hoja base, nunca un hueco).
//! - **El 10, el modo imagen**: en Windows es el «trozo» del lector (lo que
//!   se ve de la hoja en un solo mapa, `renderizar_trozo` con el motor
//!   propio), que ya usaban las hojas que no pinta el motor: pedido solo
//!   quieto y movido con la hoja.
//!
//! Quien decide el nivel: lo medido moviendo el documento ([`RitmoDelPdf`],
//! el regulador de los planos con el hueco de 2 s y a saltos) y, para
//! empezar, lo aprendido ([`LoAprendidoDelPdf::partida`]). Puro, sin reloj:
//! se prueba aqui. Ver `docs/niveles-del-pdf.md` de Android.

use std::collections::{HashMap, VecDeque};

use pindesk_geom::ritmo::{AprendizDeNiveles, ControlDeNiveles, MarchaDelGesto};

use crate::teselas::Clave;

/// Lo que hace un nivel (ver la tabla del modulo).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NivelesDelPdf {
    pub n: usize,
    /// Cada cuanto se vuelve a planear mientras se mueve (ms); [`NUNCA`]:
    /// solo al parar; 0: en cada fotograma.
    pub planear_cada_ms: u64,
    /// El anillo que se precarga alrededor de lo que se ve, como mucho.
    pub margen: f64,
    /// Si se precarga el centro del nivel de arriba (para acercar).
    pub arriba: bool,
    /// La parte del presupuesto de teselas de un plan.
    pub presupuesto: f64,
    /// Cuantos escalones (de √2) mas bastas se piden las teselas mientras se
    /// mueve (0: las exactas).
    pub bajar_al_moverse: i32,
    /// Si las teselas y la hoja se dibujan con filtrado lineal moviendose.
    pub filtrar_al_moverse: bool,
    /// Cuantos niveles de teselas distintos se dibujan, uno encima de otro,
    /// mientras se mueve ([`TODAS`]: todos).
    pub capas_al_moverse: usize,
    /// Lo que se espera al parar antes de planear (ms).
    pub espera_al_parar: u64,
    /// **El modo imagen**: sin teselas; lo que se ve, una imagen rehecha al
    /// parar.
    pub modo_imagen: bool,
}

/// El nivel mas alto (el modo imagen).
pub const MAXIMO: usize = 10;
/// No se planea moviendose.
pub const NUNCA: u64 = u64::MAX;
/// Todas las capas.
pub const TODAS: usize = usize::MAX;
/// El anillo de siempre ([`crate::teselas::MARGEN`]).
pub const DEL_PERFIL: f64 = f64::INFINITY;
/// Lo que se espera al parar en el modo imagen antes de pintar lo que se ve.
pub const ESPERA_DE_LA_IMAGEN_MS: u64 = 160;
/// **Un hueco en el lector es de mas de dos segundos**, como en los planos:
/// las pausas del raton ya no cuentan ([`RitmoDelPdf::pintado`]).
pub const HUECO_MS: f32 = 2_000.0;

#[allow(clippy::too_many_arguments)]
const fn nivel(
    n: usize,
    planear_cada_ms: u64,
    margen: f64,
    arriba: bool,
    presupuesto: f64,
    bajar_al_moverse: i32,
    filtrar_al_moverse: bool,
    capas_al_moverse: usize,
    espera_al_parar: u64,
    modo_imagen: bool,
) -> NivelesDelPdf {
    NivelesDelPdf {
        n,
        planear_cada_ms,
        margen,
        arriba,
        presupuesto,
        bajar_al_moverse,
        filtrar_al_moverse,
        capas_al_moverse,
        espera_al_parar,
        modo_imagen,
    }
}

const TABLA: [NivelesDelPdf; MAXIMO + 1] = [
    nivel(0, 0, DEL_PERFIL, true, 1.0, 0, true, TODAS, 0, false),
    nivel(1, 50, DEL_PERFIL, false, 1.0, 0, true, TODAS, 0, false),
    nivel(2, 80, DEL_PERFIL, false, 0.8, 0, true, TODAS, 0, false),
    nivel(3, 120, 0.25, false, 0.6, 0, true, 2, 0, false),
    nivel(4, 120, 0.25, false, 0.5, 1, true, 2, 0, false),
    nivel(5, 200, 0.15, false, 0.4, 1, false, 2, 0, false),
    nivel(6, 250, 0.0, false, 0.3, 2, false, 1, 0, false),
    nivel(7, 400, 0.0, false, 0.25, 2, false, 1, 0, false),
    nivel(8, NUNCA, 0.0, false, 0.25, 0, false, 1, 0, false),
    nivel(9, NUNCA, 0.0, false, 0.2, 0, false, 1, 200, false),
    nivel(
        10,
        NUNCA,
        0.0,
        false,
        0.2,
        0,
        false,
        0,
        ESPERA_DE_LA_IMAGEN_MS,
        true,
    ),
];

impl NivelesDelPdf {
    /// El nivel `n` (acotado a 0..=[`MAXIMO`]).
    pub fn de(n: usize) -> NivelesDelPdf {
        TABLA[n.min(MAXIMO)]
    }

    /// Si se planea mientras se mueve.
    pub fn planea_al_moverse(&self) -> bool {
        !self.modo_imagen && self.planear_cada_ms != NUNCA
    }

    /// **El regulador del lector**: la regla de los planos (hueco de
    /// [`HUECO_MS`], a saltos si va muy lento).
    pub fn ritmo(inicial: usize) -> ControlDeNiveles {
        ControlDeNiveles::con(MAXIMO, inicial, HUECO_MS, true)
    }

    /// Lo que hace el nivel `n` mientras se mueve, para el diagnostico.
    pub fn que_hace(n: usize) -> String {
        let it = Self::de(n);
        if it.modo_imagen {
            return "modo imagen: lo que se ve en una imagen, rehecha al parar".into();
        }
        if !it.planea_al_moverse() {
            let mut s = format!(
                "sin pedir teselas al moverse, {} capa(s)",
                it.capas_al_moverse
            );
            if it.espera_al_parar > 0 {
                s += &format!(", al parar tras {} ms", it.espera_al_parar);
            }
            return s;
        }
        let mut s = if it.planear_cada_ms == 0 {
            "teselas en cada fotograma".to_string()
        } else {
            format!("teselas cada {} ms", it.planear_cada_ms)
        };
        if it.margen.is_finite() {
            s += &format!(", anillo {}", it.margen);
        }
        s += &format!(", {} %", (it.presupuesto * 100.0).round() as i64);
        if it.arriba {
            s += ", con el nivel de arriba";
        }
        if it.bajar_al_moverse > 0 {
            s += &format!(
                ", {} escalon(es) mas bastas al moverse",
                it.bajar_al_moverse
            );
        }
        if !it.filtrar_al_moverse {
            s += ", sin filtro al moverse";
        }
        if it.capas_al_moverse != TODAS {
            s += &format!(", {} capas", it.capas_al_moverse);
        }
        s
    }
}

/// **El nivel de las teselas que se piden**: el exacto quieto; moviendose,
/// `bajar_al_moverse` escalones menos (si queda alguno de teselas: el 0 es
/// la hoja base, que ya esta). -1: no se pide nada (modo imagen, o se mueve
/// en un nivel que no planea moviendose).
pub fn nivel_de_teselas(nivel: i32, niveles: &NivelesDelPdf, en_marcha: bool) -> i32 {
    if niveles.modo_imagen {
        -1
    } else if !en_marcha {
        nivel
    } else if !niveles.planea_al_moverse() {
        -1
    } else {
        let n = nivel - niveles.bajar_al_moverse;
        if n >= 1 { n } else { -1 }
    }
}

/// El anillo de un plan: el de siempre (`del_perfil`) recortado por el nivel.
pub fn margen(niveles: &NivelesDelPdf, del_perfil: f64) -> f64 {
    del_perfil.min(niveles.margen)
}

/// La precarga de arriba: la de siempre recortada por el nivel.
pub fn arriba(niveles: &NivelesDelPdf, del_perfil: bool) -> bool {
    del_perfil && niveles.arriba
}

/// El presupuesto de teselas de un plan con el nivel (al menos una si habia).
pub fn presupuesto(niveles: &NivelesDelPdf, base: usize) -> usize {
    let p = (base as f64 * niveles.presupuesto) as usize;
    if base > 0 { p.max(1) } else { 0 }
}

/// **Lo que se dibuja de una hoja** (lo de `teselas::a_dibujar`, ya
/// ordenado de lo de debajo a lo de encima): quieto, todo; moviendose, solo
/// las `capas_al_moverse` capas (niveles) de encima; en el modo imagen,
/// ninguna.
pub fn a_dibujar<T>(
    teselas: Vec<(Clave, T)>,
    niveles: &NivelesDelPdf,
    en_marcha: bool,
) -> Vec<(Clave, T)> {
    if niveles.modo_imagen {
        return Vec::new();
    }
    if !en_marcha || niveles.capas_al_moverse == TODAS || teselas.is_empty() {
        return teselas;
    }
    if niveles.capas_al_moverse == 0 {
        return Vec::new();
    }
    // Van de lo de debajo a lo de encima: las capas que se quedan son las
    // ultimas en aparecer.
    let mut capas: Vec<i32> = Vec::new();
    for (k, _) in teselas.iter().rev() {
        if !capas.contains(&k.nivel) {
            capas.push(k.nivel);
            if capas.len() >= niveles.capas_al_moverse {
                break;
            }
        }
    }
    teselas
        .into_iter()
        .filter(|(k, _)| capas.contains(&k.nivel))
        .collect()
}

/// **El plan, recortado por el nivel**: moviendose con teselas bastas, solo
/// las del nivel basto de cada hoja (`de_teselas`; el plan anade el de
/// debajo para alejar, que aqui seria pintar dos veces lo mismo, aun mas
/// basto). Quieto o sin bajar, el plan tal cual.
pub fn recortar_plan(
    plan: Vec<Clave>,
    de_teselas: impl Fn(usize) -> i32,
    niveles: &NivelesDelPdf,
    en_marcha: bool,
) -> Vec<Clave> {
    if en_marcha && niveles.bajar_al_moverse > 0 {
        plan.into_iter()
            .filter(|k| k.nivel == de_teselas(k.hoja))
            .collect()
    } else {
        plan
    }
}

/// Si se filtra al dibujar (lineal): quieto siempre; moviendose, segun el
/// nivel.
pub fn filtrar(niveles: &NivelesDelPdf, en_marcha: bool) -> bool {
    !en_marcha || niveles.filtrar_al_moverse
}

// ---------------------------------------------------------------- la huella

/// **La huella de un PDF** para aprender su nivel: lo que no cambia aunque
/// se mueva o se renombre el archivo y lo que pesa al verlo.
#[derive(Debug, Clone, PartialEq)]
pub struct HuellaDelPdf {
    pub bytes: u64,
    pub paginas: usize,
    /// El tamano de la primera pagina, en puntos.
    pub ancho_pt: f64,
    pub alto_pt: f64,
    /// Las ordenes de dibujo de la primera pagina; 0 sin saberlo.
    pub ordenes: usize,
}

/// La superficie de un A4, en puntos cuadrados.
pub const AREA_A4: f64 = 595.0 * 842.0;

impl HuellaDelPdf {
    /// Lo que identifica este PDF (sin la ruta: el mismo archivo en otra
    /// carpeta es el mismo).
    pub fn clave(&self) -> String {
        format!(
            "{}:{}:{}x{}:{}",
            self.bytes, self.paginas, self.ancho_pt as i64, self.alto_pt as i64, self.ordenes
        )
    }

    /// **Lo que pesa**: las ordenes de la pagina por la raiz de su superficie
    /// en A4, mas lo que pesa por pagina en el archivo (fotos, escaneados) a
    /// razon de una orden por cada 32 bytes.
    pub fn complejidad(&self) -> u64 {
        let area = self.ancho_pt * self.alto_pt;
        let area = if area > 0.0 && area.is_finite() {
            area
        } else {
            AREA_A4
        };
        let por_superficie = (area / AREA_A4).sqrt().max(1.0);
        let por_pagina = if self.paginas > 0 {
            self.bytes / self.paginas as u64
        } else {
            self.bytes
        };
        ((self.ordenes as f64 * por_superficie + por_pagina as f64 / 32.0) as u64).max(1)
    }
}

impl crate::Documento {
    /// **La huella de este PDF** de `bytes` (interpreta la primera pagina:
    /// lo mismo que hara falta para verla).
    pub fn huella_de_niveles(&self, bytes: u64) -> HuellaDelPdf {
        let (ancho_pt, alto_pt) = self.tamano_pt(0).unwrap_or((0.0, 0.0));
        HuellaDelPdf {
            bytes,
            paginas: self.paginas(),
            ancho_pt,
            alto_pt,
            ordenes: self.ordenes(0).unwrap_or(0),
        }
    }
}

// ---------------------------------------------------------------- lo aprendido

/// De donde salio el nivel de partida.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origen {
    EstePdf,
    Parecidos,
    NadaAprendido,
}

impl Origen {
    pub fn texto(self) -> &'static str {
        match self {
            Origen::EstePdf => "este PDF",
            Origen::Parecidos => "parecidos",
            Origen::NadaAprendido => "nada aprendido",
        }
    }
}

/// **Lo aprendido de cada PDF en este equipo** (el nivel que fue bien con
/// el, por su [`HuellaDelPdf::clave`]): al volver a abrirlo se empieza ahi.
/// Acotado a [`LoAprendidoDelPdf::MAXIMO`] (se va el mas viejo) y guardado
/// como texto con la huella del equipo (en otro, de cero).
#[derive(Debug, Clone, Default)]
pub struct LoAprendidoDelPdf {
    mapa: HashMap<String, usize>,
    /// Del mas viejo al mas reciente.
    orden: VecDeque<String>,
}

impl LoAprendidoDelPdf {
    pub const MAXIMO: usize = 300;

    pub fn get(&self, clave: &str) -> Option<usize> {
        self.mapa.get(clave).copied()
    }

    pub fn apuntar(&mut self, clave: &str, nivel: usize) {
        if clave.trim().is_empty() {
            return;
        }
        if self
            .mapa
            .insert(clave.to_string(), nivel.min(MAXIMO))
            .is_some()
        {
            self.orden.retain(|k| k != clave);
        }
        self.orden.push_back(clave.to_string());
        while self.orden.len() > Self::MAXIMO {
            if let Some(k) = self.orden.pop_front() {
                self.mapa.remove(&k);
            }
        }
    }

    pub fn cuantos(&self) -> usize {
        self.mapa.len()
    }

    /// Como texto, con la huella del equipo.
    pub fn a_texto(&self, huella: &str) -> String {
        let cuerpo: Vec<String> = self
            .orden
            .iter()
            .filter_map(|k| self.mapa.get(k).map(|n| format!("{k}={n}")))
            .collect();
        format!("v1|{}|{}", huella.replace('|', "/"), cuerpo.join(";"))
    }

    /// Lo leido de `texto` si es de este equipo (`huella`); si no, vacio.
    pub fn de_texto(texto: Option<&str>, huella: &str) -> LoAprendidoDelPdf {
        let mut a = LoAprendidoDelPdf::default();
        let Some(texto) = texto.filter(|t| !t.is_empty()) else {
            return a;
        };
        let partes: Vec<&str> = texto.split('|').collect();
        if partes.len() != 3 || partes[0] != "v1" || partes[1] != huella.replace('|', "/") {
            return a;
        }
        for p in partes[2].split(';') {
            let Some((k, v)) = p.split_once('=') else {
                continue;
            };
            if let Ok(n) = v.parse::<usize>() {
                a.apuntar(k, n);
            }
        }
        a
    }

    /// **Con que nivel se empieza un PDF** y de donde sale: el que fue bien
    /// con **este** PDF, tal cual; si no, lo que pide la curva de los
    /// parecidos (uno menos de lo predicho); sin nada, el 0. Devuelve
    /// (inicial, predicho, origen).
    pub fn partida(
        h: &HuellaDelPdf,
        de_cada_pdf: &LoAprendidoDelPdf,
        parecidos: &AprendizDeNiveles,
    ) -> (usize, Option<usize>, Origen) {
        if let Some(n) = de_cada_pdf.get(&h.clave()) {
            return (n, Some(n), Origen::EstePdf);
        }
        let c = h.complejidad();
        match parecidos.nivel_predicho(c) {
            Some(p) => (parecidos.nivel_inicial(c), Some(p), Origen::Parecidos),
            None => (0, None, Origen::NadaAprendido),
        }
    }
}

// ---------------------------------------------------------------- el ritmo

/// **El ritmo del lector**: el regulador ([`ControlDeNiveles`]) y lo que se
/// apunta para el diagnostico. Lo alimenta el bucle de la ventana
/// ([`RitmoDelPdf::vuelta`] en cada fotograma, [`RitmoDelPdf::pintado`] al
/// acabarlo) y lo leen las hojas ([`RitmoDelPdf::niveles`],
/// [`RitmoDelPdf::en_marcha`]). Los tiempos van en ms.
#[derive(Debug, Clone)]
pub struct RitmoDelPdf {
    pub control: ControlDeNiveles,
    /// El nivel a mano (no lo cambia lo medido).
    pub forzado: Option<usize>,
    /// Lo de este PDF que se uso para empezar (para aprender).
    pub huella: Option<HuellaDelPdf>,
    pub origen: Origen,
    marcha: MarchaDelGesto,
    en_marcha: bool,
    anterior: i64,
    fin_del_anterior: i64,
    parado_en: i64,
    ultimo_plan: i64,
    plan_pendiente: bool,
    /// Hay que despertar al acabar la espera de al parar (una vez).
    despertar: bool,
    /// Los fotogramas en marcha medidos con cada nivel.
    pub fotogramas_por_nivel: [u32; MAXIMO + 1],
    pub gestos: u32,
    pub planes_en_marcha: u32,
    pub planes_al_parar: u32,
    pub teselas_en_marcha: u64,
    pub teselas_al_parar: u64,
}

impl Default for RitmoDelPdf {
    fn default() -> Self {
        RitmoDelPdf::nuevo(0)
    }
}

impl RitmoDelPdf {
    pub fn nuevo(inicial: usize) -> Self {
        RitmoDelPdf {
            control: NivelesDelPdf::ritmo(inicial),
            forzado: None,
            huella: None,
            origen: Origen::NadaAprendido,
            marcha: MarchaDelGesto::default(),
            en_marcha: false,
            anterior: 0,
            fin_del_anterior: 0,
            parado_en: i64::MIN / 4,
            ultimo_plan: i64::MIN / 4,
            plan_pendiente: false,
            despertar: false,
            fotogramas_por_nivel: [0; MAXIMO + 1],
            gestos: 0,
            planes_en_marcha: 0,
            planes_al_parar: 0,
            teselas_en_marcha: 0,
            teselas_al_parar: 0,
        }
    }

    /// El nivel con que se pinta ahora.
    pub fn puesto(&self) -> usize {
        self.forzado.unwrap_or_else(|| self.control.puesto())
    }

    pub fn niveles(&self) -> NivelesDelPdf {
        NivelesDelPdf::de(self.puesto())
    }

    pub fn en_marcha(&self) -> bool {
        self.en_marcha
    }

    /// **Con que se empieza**, cuando se sabe (la huella se calcula al
    /// abrir, en otro hilo): si aun no se ha movido nada, el regulador
    /// empieza de nuevo en `inicial`; si ya se movio, lo medido manda.
    pub fn empezar_en(&mut self, inicial: usize, predicho: Option<usize>) {
        if self.control.medidos() > 0 {
            self.control.predicho = predicho;
            return;
        }
        self.control = NivelesDelPdf::ritmo(inicial);
        self.control.predicho = predicho;
    }

    pub fn al_empezar(&mut self) {
        self.en_marcha = true;
        self.anterior = 0;
        self.fin_del_anterior = 0;
        self.gestos += 1;
    }

    /// El gesto acabo a los `ahora` ms: el siguiente empieza con lo medido,
    /// y lo nitido se pide tras la espera del nivel.
    pub fn al_parar(&mut self, ahora: i64) {
        self.en_marcha = false;
        self.anterior = 0;
        self.fin_del_anterior = 0;
        self.parado_en = ahora;
        self.plan_pendiente = true;
        self.control.al_parar();
        self.despertar = self.niveles().espera_al_parar > 0;
    }

    /// **Un fotograma** a los `ahora` ms mientras se mueve; `cambio`: algo se
    /// movio en el (el desplazamiento o el aumento). Solo cuenta el intervalo
    /// entre dos fotogramas seguidos que movieron algo, y si se sabe cuando
    /// acabo el anterior ([`Self::pintado`]), nada si desde entonces paso
    /// mas de `MarchaDelGesto::OCIOSO_MS` (el raton parado, no la tarjeta).
    pub fn fotograma(&mut self, ahora: i64, cambio: bool) {
        if !cambio {
            self.anterior = 0;
            return;
        }
        let desde = if self.fin_del_anterior > 0 { ahora } else { 0 };
        let ms = MarchaDelGesto::intervalo(ahora, self.anterior, self.fin_del_anterior, desde);
        if ms > 0.0 {
            self.fotogramas_por_nivel[self.puesto().min(MAXIMO)] += 1;
            if self.forzado.is_none() {
                self.control.anotar(ms);
            }
        }
        self.anterior = ahora;
    }

    /// **Cada fotograma de la ventana**: si la vista cambio (`cambio`) y si
    /// hay un boton pulsado (arrastrando: una pausa es el mismo gesto). En
    /// marcha desde que cambia; quieto tras un rato sin cambios
    /// (`MarchaDelGesto`).
    pub fn vuelta(&mut self, ahora: i64, cambio: bool, boton: bool) {
        let en = self.marcha.fotograma(ahora, cambio, boton);
        if self.marcha.acaba_de_parar {
            self.al_parar(ahora);
        } else if self.marcha.empieza_otro {
            self.al_parar(ahora);
            self.al_empezar();
        } else if en && !self.en_marcha {
            self.al_empezar();
        }
        if self.en_marcha {
            self.fotograma(ahora, cambio);
        }
    }

    /// El fotograma acabo de pintarse a los `fin` ms.
    pub fn pintado(&mut self, fin: i64) {
        if self.en_marcha {
            self.fin_del_anterior = fin.max(1);
        }
    }

    /// **Si toca planear las teselas** ahora: moviendose, segun la cadencia
    /// del nivel; quieto, tras la espera del nivel al parar.
    pub fn toca_planear(&self, ahora: i64) -> bool {
        let n = self.niveles();
        if self.en_marcha {
            n.planea_al_moverse()
                && ahora.saturating_sub(self.ultimo_plan) >= n.planear_cada_ms as i64
        } else {
            ahora.saturating_sub(self.parado_en) >= n.espera_al_parar as i64
        }
    }

    /// Se planeo a los `ahora` ms (`teselas` pedidas).
    pub fn apuntar_plan(&mut self, ahora: i64, teselas: usize) {
        self.ultimo_plan = ahora;
        if self.en_marcha {
            self.planes_en_marcha += 1;
            self.teselas_en_marcha += teselas as u64;
        } else {
            if self.plan_pendiente {
                self.planes_al_parar += 1;
                self.teselas_al_parar += teselas as u64;
            }
            self.plan_pendiente = false;
            self.despertar = false;
        }
    }

    /// **Cuando despertar** (ms) para lo que va por el tiempo: el parar (con
    /// el boton o sin el) y el plan de al parar tras su espera.
    pub fn plazo(&self, boton: bool) -> Option<i64> {
        if self.en_marcha {
            let falta = self.marcha.falta_para_parar(0, boton);
            return Some(falta.max(0));
        }
        self.despertar.then(|| {
            self.parado_en
                .saturating_add(self.niveles().espera_al_parar as i64 + 1)
        })
    }

    /// Si a los `ahora` ms vence algo de [`Self::plazo`] y hay que pintar.
    /// El de la espera de al parar avisa una sola vez (aunque no se pueda
    /// planear aun: cambiando el aumento o pasando hojas deprisa, lo pide su
    /// propio plazo al acabar).
    pub fn vence(&mut self, ahora: i64, boton: bool) -> bool {
        let vence = self.plazo(boton).is_some_and(|t| ahora >= t);
        if vence && !self.en_marcha {
            self.despertar = false;
        }
        vence
    }

    /// Las lineas del diagnostico.
    pub fn corto(&self) -> String {
        let r = &self.control;
        let por_nivel: Vec<String> = self
            .fotogramas_por_nivel
            .iter()
            .enumerate()
            .filter(|(_, v)| **v > 0)
            .map(|(i, v)| format!("n{i}={v}"))
            .collect();
        let por_nivel = if por_nivel.is_empty() {
            "ninguno".to_string()
        } else {
            por_nivel.join(" ")
        };
        format!(
            "pdf, nivel {}/{} ({}; predicho {:?}, empezo {}, {}), en marcha {por_nivel}, {} gestos, teselas en marcha {} en {} planes, al parar {} en {}",
            self.puesto(),
            r.nivel(),
            NivelesDelPdf::que_hace(self.puesto()),
            r.predicho,
            r.inicial,
            self.origen.texto(),
            self.gestos,
            self.teselas_en_marcha,
            self.planes_en_marcha,
            self.teselas_al_parar,
            self.planes_al_parar,
        )
    }
}

#[cfg(test)]
mod pruebas;
