//! **El modo paseo de la ventana del modelo** (10-nov-2026, Android
//! v0.203): recorrerlo en primera persona, de fantasma (lo atraviesa todo) o
//! en creativo (anda con gravedad, sube peldanos, vuela con dos toques de
//! Espacio y no atraviesa nada). Las cuentas son de `pindesk_geom::paseo` y
//! `pindesk_geom::choques`; aqui, lo de la ventana: la rejilla hecha en otro
//! hilo, los mandos del teclado y el raton, y la camara que se pinta.
//!
//! Mandos del escritorio (como un juego de bloques, Android 0.210-0.216; las
//! teclas de Minecraft desde el 21-nov-2026, el usuario: «no hay modo
//! Minecraft, no hay vista en primera persona»):
//! - W A S D (Z Q S D en AZERTY) o las flechas: andar (o volar) hacia
//!   delante, atras y a los lados, arrancando y frenando con su curva
//!   (`juego::Empuje`, Android 878b8546).
//! - El raton: mirar, como en un juego (12-dic-2026, sin clic ni arrastrar):
//!   al entrar se captura y se esconde el cursor (`crate::raton_de_juego`),
//!   con la sensibilidad de los ajustes. Un clic elige lo que hay en la mira
//!   (sus datos, en el menu del derecho).
//! - Espacio: saltar (dos veces seguidas, volar o volver a andar); volando,
//!   subir.
//! - Mayus o C: agacharse (mas bajo, despacio y sin caerse de un borde);
//!   volando, bajar (al llegar al suelo se anda).
//! - Ctrl, o dos toques de W: correr hasta dejar de ir hacia delante
//!   (`juego::Carrera`; el campo se abre un poco).
//! - Tab: fantasma o creativo. Las teclas + y -: la altura de los ojos. O:
//!   el ojo de pez curvo. F1: esconder la mira, el letrero y las teclas
//!   (para una captura).
//! - Esc: soltar el raton (y un clic en la vista lo vuelve a capturar);
//!   suelto, otro Esc (o V siempre) sale del paseo, a la orbita de antes.
//!   Al perder el foco, abrir un menu o salir, el raton se suelta siempre.
//!
//! En pantalla: la mira en el centro y el letrero de arriba, con hacia donde
//! se mira (la brujula), la planta en que se esta y lo que hay en la mira.
//! Los ajustes del paseo (el menu del clic derecho): la sensibilidad, el
//! campo de vision (de 60 a 110 grados del lado corto), el balanceo al andar
//! y el ojo de pez curvo; se guardan en este equipo.

use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Instant;

use pindesk_geom::choques::{RejillaDeChoques, SopaEnArrays};
use pindesk_geom::paseo::juego::{
    self, Balanceo, CampoDeVision, Carrera, Curva, Empuje, OjoSuave, Patada,
};
use pindesk_geom::paseo::raton::{self, Accion};
use pindesk_geom::paseo::{self, CamaraDePaseo, Cuerpo, DobleToque, Mandos, Modo, Reglas};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState;
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use crate::gpu3d::Vista3d;
use crate::modelo3d::Modelo3d;
use crate::ventana::Ev;

type Rejilla = RejillaDeChoques<SopaEnArrays>;

/// Los textos del paseo. `{ojos}` se cambia por la altura de los ojos en
/// centimetros.
#[derive(Debug, Clone)]
pub struct TextosPaseo {
    /// En el menu, con su tecla.
    pub menu: String,
    pub preparando: String,
    pub sin_choques: String,
    pub fantasma: String,
    pub creativo: String,
    pub teclas_fantasma: String,
    pub teclas_creativo: String,
    /// Los ocho rumbos (N, NE, E, SE, S, SO, O, NO), separados por comas.
    pub rumbos: String,
    /// «Mirando al {rumbo}».
    pub brujula: String,
    pub corriendo: String,
    pub agachado: String,
    /// El submenu de los ajustes y lo de dentro.
    pub ajustes: String,
    pub sensibilidad: String,
    pub campo: String,
    pub balanceo: String,
    pub curvo: String,
    /// El aviso al capturar el raton: «Esc para soltar el raton».
    pub soltar_raton: String,
    /// Con el raton suelto: «Clic en la vista para mirar con el raton».
    pub capturar_raton: String,
}

impl Default for TextosPaseo {
    fn default() -> Self {
        TextosPaseo {
            menu: "Modo paseo\tV".into(),
            preparando: "Preparando el paseo…".into(),
            sin_choques: "No se pudo preparar el suelo: paseo sin choques".into(),
            fantasma: "Fantasma: atraviesas todo · Ojos a {ojos} cm".into(),
            creativo: "Creativo: no atraviesas nada · Ojos a {ojos} cm".into(),
            teclas_fantasma: "WASD o flechas: moverte · Ratón: mirar · Clic: lo de la mira · Espacio/Mayús: subir/bajar · Ctrl o W dos veces: correr · Tab: creativo · +/−: ojos · O: ojo de pez · F1: esconder · Esc: soltar el ratón (dos veces: salir)".into(),
            teclas_creativo: "WASD o flechas: andar · Ratón: mirar · Clic: lo de la mira · Espacio: saltar (dos veces: volar) · Mayús o C: agacharse · Ctrl o W dos veces: correr · Tab: fantasma · +/−: ojos · O: ojo de pez · F1: esconder · Esc: soltar el ratón (dos veces: salir)".into(),
            rumbos: "N,NE,E,SE,S,SO,O,NO".into(),
            brujula: "Mirando al {rumbo}".into(),
            corriendo: "Corriendo".into(),
            agachado: "Agachado".into(),
            ajustes: "Ajustes del paseo".into(),
            sensibilidad: "Sensibilidad al mirar".into(),
            campo: "Campo de visión".into(),
            balanceo: "Balanceo al andar".into(),
            curvo: "Ojo de pez real (curvo)\tO".into(),
            soltar_raton: "Esc para soltar el ratón".into(),
            capturar_raton: "Clic en la vista para mirar con el ratón".into(),
        }
    }
}

/// Lo que se le dice a la ventana de un evento mientras se pasea.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Respuesta {
    /// No es del paseo: lo atiende la ventana como siempre.
    Sigue,
    /// Del paseo, ya hecho (y hay que repintar).
    Comido,
    /// Un clic sin arrastrar: elegir lo que hay en la mira.
    Elegir,
    /// Salir del paseo.
    Salir,
}

/// Donde se esta paseando.
struct Andando {
    cuerpo: Cuerpo,
    ultimo: Instant,
    doble: DobleToque,
    /// El izquierdo abajo en la vista: que hara al soltarlo (elegir lo de
    /// la mira, con el raton capturado; o nada, si el clic lo capturo).
    pulsado: Option<Accion>,
    /// Correr con Ctrl o dos toques de W, y arrancar y frenar con su curva.
    carrera: Carrera,
    empuje: Empuje,
    espacio_abajo: bool,
    /// El ojo sin saltos en una escalera, el balanceo y la patada al correr.
    ojo_suave: OjoSuave,
    balanceo: Balanceo,
    patada: Patada,
    /// Lo de este fotograma para la camara: el ojo ensenado y el campo.
    ojo_mostrado: Option<[f64; 3]>,
    k_campo: f64,
    corriendo: bool,
}

/// **Los ajustes del paseo** (Android 5eddc8ea), guardados en este equipo
/// (`<datos>/cache/paseo.txt`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Ajustes {
    pub sensibilidad: f64,
    /// Los grados del lado corto (60 a 110).
    pub campo: i32,
    pub balanceo: bool,
    pub curvo: bool,
}

impl Default for Ajustes {
    fn default() -> Self {
        Ajustes {
            sensibilidad: 1.0,
            campo: CampoDeVision::LIBRE_MIN,
            balanceo: true,
            curvo: false,
        }
    }
}

impl Ajustes {
    fn archivo() -> Option<std::path::PathBuf> {
        crate::calidad::archivo("paseo.txt")
    }

    fn leer() -> Ajustes {
        let mut a = Ajustes::default();
        let Some(t) = Ajustes::archivo().and_then(|r| std::fs::read_to_string(r).ok()) else {
            return a;
        };
        for l in t.lines() {
            let Some((k, v)) = l.split_once('=') else {
                continue;
            };
            match k.trim() {
                "sensibilidad" => {
                    a.sensibilidad = juego::sensibilidad(v.trim().parse().unwrap_or(1.0))
                }
                "campo" => a.campo = CampoDeVision::ajustar(v.trim().parse().unwrap_or(60)),
                "balanceo" => a.balanceo = v.trim() != "0",
                "curvo" => a.curvo = v.trim() == "1",
                _ => {}
            }
        }
        a
    }

    fn guardar(&self) {
        let Some(r) = Ajustes::archivo() else { return };
        let t = format!(
            "sensibilidad={}\ncampo={}\nbalanceo={}\ncurvo={}\n",
            self.sensibilidad,
            self.campo,
            u8::from(self.balanceo),
            u8::from(self.curvo)
        );
        if let Err(e) = r
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&r, t))
        {
            tracing::debug!(?e, "paseo: no se pudieron guardar los ajustes");
        }
    }
}

/// Los numeros de las ordenes del menu de los ajustes del paseo.
pub(super) const M_AJUSTES: u32 = 9_000;
const SENSIBILIDADES: [f64; 6] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0];
const CAMPOS: [i32; 6] = [60, 70, 80, 90, 100, 110];

/// **El paseo de la ventana**: la rejilla de choques (se hace la primera vez
/// que se pasea, en otro hilo, y se queda), el modo y la altura de los ojos
/// (se recuerdan mientras la ventana esta abierta) y, si se pasea, donde.
#[derive(Default)]
pub(super) struct Recorrido {
    rejilla: Option<Rejilla>,
    haciendo: Option<Receiver<Option<Rejilla>>>,
    /// La rejilla no se pudo hacer: se pasea sin choques.
    pub(super) sin_choques: bool,
    /// Se pidio entrar y se espera a la rejilla.
    entrar: bool,
    andando: Option<Andando>,
    modo: Modo,
    ojos: Option<f64>,
    /// Lo que mira el filtro de la rejilla ahora (ver [`Recorrido::filtrar`]).
    filtro_de: Option<(Option<[u32; 6]>, u64)>,
    /// Lo que es suelo de verdad, por elemento (para empezar de pie).
    firmes: Vec<bool>,
    ajustes: Option<Ajustes>,
    /// Lo que hay en la mira (el rotulo), lo pone la ventana al parar.
    pub(super) mirado: Option<String>,
    /// Los niveles del modelo (nombre y cota en metros), para el letrero.
    niveles: Vec<(String, f64)>,
    /// F1: la mira, el letrero y las teclas, escondidos (para una captura).
    sin_rotulos: bool,
    /// La ventana (la de la ultima vuelta): la del raton de juego.
    hwnd: Option<HWND>,
    /// Cuando se capturo el raton (ms): el aviso de Esc se ve un rato.
    aviso_desde: Option<u64>,
    /// Lo que se ensenaba en la ultima vuelta (raton capturado, aviso a la
    /// vista): si cambia, se repinta.
    ensenado: (bool, bool),
}

/// Lo que hace falta para empezar: la orbita y lo cortado.
pub(super) struct Inicio {
    pub objetivo: [f64; 3],
    pub rumbo: f64,
    pub seccion: Option<[f32; 6]>,
}

impl Recorrido {
    pub(super) fn andando(&self) -> bool {
        self.andando.is_some()
    }

    /// Esperando a la rejilla para empezar.
    pub(super) fn preparando(&self) -> bool {
        self.entrar && self.andando.is_none()
    }

    /// Si se pulso el izquierdo en la vista paseando (su soltar es del
    /// paseo).
    pub(super) fn mirando(&self) -> bool {
        self.andando.as_ref().is_some_and(|a| a.pulsado.is_some())
    }

    /// Si el raton de juego esta capturado.
    fn capturado(&self) -> bool {
        self.hwnd.is_some_and(crate::raton_de_juego::capturado)
    }

    /// **Capturar el raton para mirar** (si la ventana esta delante), con su
    /// aviso de Esc.
    fn capturar(&mut self) -> bool {
        let Some(h) = self.hwnd else { return false };
        let ya = crate::raton_de_juego::capturado(h);
        let si = crate::raton_de_juego::capturar(h);
        if si && !ya {
            self.aviso_desde = Some(ahora_ms());
        }
        si
    }

    /// Si se ve el aviso de Esc (el bucle no duerme del todo: se quita a
    /// su hora).
    pub(super) fn con_aviso(&self) -> bool {
        self.andando.is_some() && raton::aviso_a_la_vista(self.aviso_desde, ahora_ms())
    }

    /// El modo en que se pasea (o se va a pasear).
    pub(super) fn modo(&self) -> Modo {
        self.modo
    }

    /// **Pasear en `modo`** (el boton del riel, 21-nov-2026): sin pasear,
    /// el modo con que se entrara; paseando, se cambia ya.
    pub(super) fn poner_modo(&mut self, modo: Modo) {
        self.modo = modo;
        if let Some(a) = &mut self.andando {
            a.cuerpo = paseo::con_modo(&a.cuerpo, modo);
        }
    }

    /// **Entrar a pasear**: la rejilla, si aun no esta, se pide a otro hilo
    /// (con un millon de triangulos, un par de segundos); se empieza cuando
    /// llegue ([`Recorrido::vuelta`]).
    pub(super) fn pedir(&mut self, m: &Modelo3d) {
        self.entrar = true;
        if self.ajustes.is_none() {
            self.ajustes = Some(Ajustes::leer());
        }
        self.firmes = m
            .elementos
            .iter()
            .map(|e| paseo::es_suelo(&e.tipo))
            .collect();
        self.niveles = m
            .niveles
            .iter()
            .map(|n| (n.nombre.clone(), n.cota))
            .collect();
        if self.rejilla.is_some() || self.haciendo.is_some() || self.sin_choques {
            return;
        }
        // Lo que se atraviesa siempre (espacios, vanos, puertas), por su clase.
        let atraviesa: Vec<bool> = m
            .elementos
            .iter()
            .map(|e| paseo::atraviesa(&e.tipo))
            .collect();
        let tri: Vec<u32> = m.opacos.iter().chain(&m.transparentes).copied().collect();
        let elem: Vec<u32> = tri
            .chunks_exact(3)
            .map(|t| m.vertices.get(t[0] as usize).map_or(0, |v| v.elemento))
            .collect();
        let xyz: Vec<f32> = m.vertices.iter().flat_map(|v| v.pos).collect();
        let upm = paseo::unidades_por_metro(m.metros, m.caja);
        let (tx, rx) = std::sync::mpsc::channel();
        let lanzado = std::thread::Builder::new()
            .name("paseo-rejilla".into())
            .spawn(move || {
                let t0 = Instant::now();
                let sopa = SopaEnArrays {
                    xyz,
                    tri,
                    elem: Some(elem),
                };
                let r = std::panic::catch_unwind(move || {
                    RejillaDeChoques::construir_con(sopa, upm, 256, |e| {
                        !atraviesa.get(e as usize).copied().unwrap_or(false)
                    })
                })
                .ok();
                tracing::info!(
                    ms = t0.elapsed().as_millis() as u64,
                    hecha = r.is_some(),
                    triangulos = r.as_ref().map_or(0, |r| r.triangulos()),
                    "modelo: rejilla del paseo"
                );
                let _ = tx.send(r);
            });
        match lanzado {
            Ok(_) => self.haciendo = Some(rx),
            Err(e) => {
                tracing::warn!(error = %e, "modelo: sin hilo para la rejilla del paseo");
                self.sin_choques = true;
            }
        }
    }

    /// Salir del paseo: la orbita no se toco y se vuelve a ella.
    pub(super) fn salir(&mut self) {
        self.entrar = false;
        self.andando = None;
        self.aviso_desde = None;
        crate::raton_de_juego::soltar();
    }

    fn reglas(&self, m: &Modelo3d) -> Reglas {
        Reglas {
            unidades_por_metro: paseo::unidades_por_metro(m.metros, m.caja),
            ojos: self.ojos(),
            modo: self.modo,
            suelo_minimo: m.caja_util()[2] as f64,
        }
    }

    fn ojos(&self) -> f64 {
        self.ojos.unwrap_or(paseo::altura_de_ojos::POR_DEFECTO)
    }

    /// **Lo escondido y lo que corta la caja no se pisa ni se choca**: el
    /// filtro de la rejilla, rehecho cuando cambian (`visibles`, por
    /// elemento; `aislado`; la caja). `version` cambia cuando el panel
    /// cambia lo que se ve.
    pub(super) fn filtrar(
        &mut self,
        visibles: impl FnOnce() -> Vec<bool>,
        aislado: Option<u32>,
        seccion: Option<[f32; 6]>,
        version: u64,
    ) {
        let Some(r) = &mut self.rejilla else { return };
        let clave = (
            seccion.map(|s| s.map(f32::to_bits)),
            version ^ aislado.map_or(0, |a| (a as u64 + 1) << 40),
        );
        if self.filtro_de == Some(clave) {
            return;
        }
        self.filtro_de = Some(clave);
        let visibles = visibles();
        let holgura = 1e-4;
        r.filtro = Some(Box::new(move |_, el, x, y, z| {
            let visto = visibles.get(el as usize).copied().unwrap_or(true)
                && aislado.is_none_or(|a| a == el);
            let dentro = seccion.is_none_or(|s| {
                let s = s.map(|v| v as f64);
                x >= s[0] - holgura
                    && y >= s[1] - holgura
                    && z >= s[2] - holgura
                    && x <= s[3] + holgura
                    && y <= s[4] + holgura
                    && z <= s[5] + holgura
            });
            visto && dentro
        }));
    }

    /// **Una vuelta del bucle**: si ya esta la rejilla (o no se pudo hacer) y
    /// se queria entrar, se empieza; si se pasea, un paso con los mandos del teclado. Devuelve
    /// si hay que repintar.
    /// **Lo que llego del hilo de la rejilla**, antes del filtro y de la
    /// vuelta (que se empiece ya con lo escondido y lo cortado fuera).
    pub(super) fn recibir(&mut self) {
        if let Some(rx) = &self.haciendo {
            match rx.try_recv() {
                Ok(r) => {
                    self.sin_choques = r.is_none();
                    self.rejilla = r;
                    self.filtro_de = None;
                    self.haciendo = None;
                }
                Err(TryRecvError::Disconnected) => {
                    self.sin_choques = true;
                    self.haciendo = None;
                }
                Err(TryRecvError::Empty) => {}
            }
        }
    }

    pub(super) fn vuelta(&mut self, hwnd: HWND, m: &Modelo3d, inicio: Inicio) -> bool {
        let mut cambio = false;
        self.hwnd = Some(hwnd);
        if self.entrar && self.andando.is_none() && self.haciendo.is_none() {
            let reglas = self.reglas(m);
            let niveles: Vec<f64> = m
                .niveles
                .iter()
                .map(|n| n.cota * reglas.unidades_por_metro - m.origen[2])
                .collect();
            let firme = |e: u32| self.firmes.get(e as usize).copied().unwrap_or(true);
            let con_firmes = self.rejilla.as_ref().map(|r| paseo::ConFirmes {
                rejilla: r,
                firme: &firme,
            });
            let cuerpo = paseo::empezar(
                inicio.objetivo,
                inicio.rumbo,
                m.caja_util(),
                inicio.seccion,
                con_firmes.as_ref().map(|c| c as &dyn paseo::Mundo),
                &reglas,
                &niveles,
            );
            self.andando = Some(Andando {
                cuerpo,
                ultimo: Instant::now(),
                doble: DobleToque::default(),
                pulsado: None,
                carrera: Carrera::default(),
                empuje: Empuje::default(),
                espacio_abajo: false,
                ojo_suave: OjoSuave::default(),
                balanceo: Balanceo::default(),
                patada: Patada::default(),
                ojo_mostrado: None,
                k_campo: 1.0,
                corriendo: false,
            });
            self.mirado = None;
            self.sin_rotulos = false;
            // Al entrar, el raton ya mira (como en un juego).
            self.capturar();
            cambio = true;
        }
        // **El raton de juego**: si la ventana ya no esta delante, suelto
        // (por si se escapo algun mensaje); si no, lo movido gira la vista.
        // SAFETY: sin precondiciones; solo lee que ventana esta delante.
        if self.capturado() && unsafe { GetForegroundWindow() } != hwnd {
            crate::raton_de_juego::soltar();
        }
        let (dx, dy) = crate::raton_de_juego::tomar();
        if let Some(a) = &mut self.andando
            && (dx, dy) != (0, 0)
        {
            let (dr, dc) = raton::giro(dx, dy, self.ajustes.map_or(1.0, |a| a.sensibilidad));
            a.cuerpo = paseo::mirar(&a.cuerpo, dr, dc);
            cambio = true;
        }
        let ensenado = (self.capturado(), self.con_aviso());
        if ensenado != self.ensenado {
            self.ensenado = ensenado;
            cambio = true;
        }
        let reglas = self.reglas(m);
        let pulsado = mandos_del_teclado(hwnd);
        let mundo = self.rejilla.as_ref().map(|r| r as &dyn paseo::Mundo);
        let ajustes = self.ajustes.unwrap_or_default();
        if let Some(a) = &mut self.andando {
            let ahora = Instant::now();
            let dt = ahora.duration_since(a.ultimo).as_secs_f64();
            a.ultimo = ahora;
            // Lo pulsado, con su curva al arrancar y al frenar; y correr con
            // Ctrl o con dos toques de W, hasta dejar de ir hacia delante.
            // (Con el tope de tiempo del paso: tras un rato quieto no se salta.)
            a.empuje.paso(pulsado.avance, pulsado.lado, dt.min(0.1));
            let mandos = Mandos {
                avance: a.empuje.avance,
                lado: a.empuje.lado,
                correr: a.carrera.actualizar(
                    pulsado.avance,
                    pulsado.correr,
                    ahora_ms(),
                    pulsado.agachar || a.cuerpo.agachado,
                ),
                ..pulsado
            };
            let n = paseo::paso(&a.cuerpo, &mandos, dt, &reglas, mundo);
            // El ojo ensenado: sin saltos en una escalera (pisando antes y
            // despues, o al agacharse) y con el vaiven de andar.
            let e = reglas.unidades_por_metro;
            let ojo = paseo::ojo(&n, &reglas);
            let suave = (a.cuerpo.en_suelo && n.en_suelo) || a.cuerpo.agachado != n.agachado;
            let z = a.ojo_suave.seguir(ojo[2], suave, dt, 0.6 * e);
            let andado = (n.x - a.cuerpo.x).hypot(n.y - a.cuerpo.y) / e;
            a.corriendo = mandos.correr && !n.agachado && andado > 0.0;
            let pisando = n.en_suelo && !n.volando;
            let (lado, alto) = a
                .balanceo
                .paso(andado, pisando, a.corriendo, dt, ajustes.balanceo);
            let (rx, ry) = (n.rumbo.sin(), -n.rumbo.cos());
            let mostrado = [ojo[0] + rx * lado * e, ojo[1] + ry * lado * e, z + alto * e];
            let k = a.patada.paso(a.corriendo, dt);
            if n != a.cuerpo || Some(mostrado) != a.ojo_mostrado || k != a.k_campo {
                cambio = true;
            }
            a.cuerpo = n;
            a.ojo_mostrado = Some(mostrado);
            a.k_campo = k;
        }
        cambio
    }

    /// Si se mueve aunque nadie toque nada (cayendo, por ejemplo), o se
    /// pulsa algo: el bucle no se duerme.
    pub(super) fn en_marcha(&self, hwnd: HWND) -> bool {
        self.preparando()
            || self.andando.as_ref().is_some_and(|a| {
                !mandos_del_teclado(hwnd).quieto()
                    || a.empuje.en_marcha()
                    || a.cuerpo.vz != 0.0
                    || a.ojo_suave.falta != 0.0
                    || (a.patada.cuanto > 0.0 && a.patada.cuanto < 1.0)
                    || (self.modo == Modo::Creativo
                        && !a.cuerpo.volando
                        && !a.cuerpo.en_suelo
                        && self.rejilla.is_some())
            })
    }

    /// **La camara del paseo**, si se pasea, para una ventana de `w` × `h`:
    /// el campo de los ajustes (natural: 60 grados del lado corto), un poco
    /// mas abierto al correr; con el ojo de pez curvo, la vista recta que
    /// abarca lo que la curva ensena ([`Recorrido::curva`]).
    pub(super) fn camara(&self, m: &Modelo3d, radio: f64, w: u32, h: u32) -> Option<CamaraDePaseo> {
        let a = self.andando.as_ref()?;
        let c = m.caja_util();
        let centro = [
            (c[0] + c[3]) as f64 / 2.0,
            (c[1] + c[4]) as f64 / 2.0,
            (c[2] + c[5]) as f64 / 2.0,
        ];
        let ajustes = self.ajustes.unwrap_or_default();
        let campo = if ajustes.curvo {
            Curva::para(w, h).vertical_de_la_fuente()
        } else {
            juego::abierto(CampoDeVision::vertical(ajustes.campo, w, h), a.k_campo)
        };
        Some(paseo::camara_con(
            &a.cuerpo,
            &self.reglas(m),
            centro,
            radio,
            campo,
            a.ojo_mostrado,
        ))
    }

    /// Lo que va al sombreador del ojo de pez curvo, si se pasea con el.
    pub(super) fn curva(&self, w: u32, h: u32) -> Option<[f32; 4]> {
        self.andando.as_ref()?;
        self.ajustes
            .filter(|a| a.curvo)
            .map(|_| Curva::para(w, h).uniformes())
    }

    /// **El menu de los ajustes del paseo** (solo paseando).
    pub(super) fn menu(&self, t: &TextosPaseo) -> Vec<super::EntradaDeMenu> {
        use super::EntradaDeMenu::{Orden, Sub};
        if self.andando.is_none() {
            return Vec::new();
        }
        let a = self.ajustes.unwrap_or_default();
        let marca = |si: bool, texto: String| if si { format!("✓ {texto}") } else { texto };
        vec![Sub {
            texto: t.ajustes.clone(),
            dentro: vec![
                Sub {
                    texto: t.sensibilidad.clone(),
                    dentro: SENSIBILIDADES
                        .iter()
                        .enumerate()
                        .map(|(k, s)| Orden {
                            id: k as u32,
                            texto: marca((a.sensibilidad - s).abs() < 1e-9, format!("{s}×")),
                        })
                        .collect(),
                },
                Sub {
                    texto: t.campo.clone(),
                    dentro: CAMPOS
                        .iter()
                        .enumerate()
                        .map(|(k, g)| Orden {
                            id: 10 + k as u32,
                            texto: marca(a.campo == *g, format!("{g}°")),
                        })
                        .collect(),
                },
                Orden {
                    id: 20,
                    texto: marca(a.balanceo, t.balanceo.clone()),
                },
                Orden {
                    id: 21,
                    texto: marca(a.curvo, t.curvo.clone()),
                },
            ],
        }]
    }

    /// Una orden del menu de los ajustes (su numero, sin [`M_AJUSTES`]).
    pub(super) fn ajuste(&mut self, id: u32) {
        let mut a = self.ajustes.unwrap_or_default();
        match id {
            k @ 0..=5 => a.sensibilidad = SENSIBILIDADES[k as usize],
            k @ 10..=15 => a.campo = CAMPOS[(k - 10) as usize],
            20 => a.balanceo = !a.balanceo,
            21 => a.curvo = !a.curvo,
            _ => return,
        }
        a.guardar();
        self.ajustes = Some(a);
    }

    /// **Los textos de abajo**: el modo con la altura de los ojos y sus
    /// teclas (o que se prepara, o que va sin choques).
    pub(super) fn pista(&self, t: &TextosPaseo) -> Option<(String, String)> {
        if self.preparando() {
            return Some((t.preparando.clone(), String::new()));
        }
        self.andando.as_ref()?;
        if self.sin_rotulos {
            return None;
        }
        let cm = format!("{:.0}", self.ojos() * 100.0);
        let (modo, teclas) = match self.modo {
            Modo::Fantasma => (&t.fantasma, &t.teclas_fantasma),
            Modo::Creativo => (&t.creativo, &t.teclas_creativo),
        };
        let mut arriba = modo.replace("{ojos}", &cm);
        if self.sin_choques && self.modo == Modo::Creativo {
            arriba = format!("{arriba} · {}", t.sin_choques);
        }
        // El raton: recien capturado, como soltarlo; suelto, como volver a
        // mirar con el.
        if !self.capturado() {
            arriba = format!("{} · {arriba}", t.capturar_raton);
        } else if self.con_aviso() {
            arriba = format!("{} · {arriba}", t.soltar_raton);
        }
        Some((arriba, teclas.clone()))
    }

    /// **El letrero de arriba**: hacia donde se mira (la brujula), la planta
    /// en que se esta, si se corre o se esta agachado, y lo que hay en la
    /// mira.
    pub(super) fn letrero(&self, m: &Modelo3d, t: &TextosPaseo) -> Option<String> {
        let a = self.andando.as_ref()?;
        if self.sin_rotulos {
            return None;
        }
        let rumbos: Vec<&str> = t.rumbos.split(',').map(str::trim).collect();
        let rumbo = rumbos
            .get(juego::cardinal(a.cuerpo.rumbo))
            .copied()
            .unwrap_or("");
        let mut partes = vec![t.brujula.replace("{rumbo}", rumbo)];
        let e = self.reglas(m).unidades_por_metro;
        let pies_m = (a.cuerpo.pies + m.origen[2]) / e;
        if let Some(n) = juego::nivel(&self.niveles, pies_m) {
            partes.push(n);
        }
        if a.cuerpo.agachado {
            partes.push(t.agachado.clone());
        } else if a.corriendo {
            partes.push(t.corriendo.clone());
        }
        if let Some(x) = &self.mirado {
            partes.push(format!("⌖ {x}"));
        }
        Some(partes.join(" · "))
    }

    /// **Un evento mientras se pasea** (o se prepara): las teclas del paseo
    /// y el raton de juego.
    pub(super) fn evento(&mut self, ev: &Ev) -> Respuesta {
        if self.preparando() {
            return match ev {
                Ev::Tecla(0x1B | 0x56) => Respuesta::Salir,
                _ => Respuesta::Sigue,
            };
        }
        let modo = self.modo;
        let capturado = self.capturado();
        if self.andando.is_none() {
            return Respuesta::Sigue;
        }
        // Lo del raton de juego, que necesita `self` entero.
        match *ev {
            // Esc: capturado, suelta el raton; suelto, sale.
            Ev::Tecla(0x1B) => {
                return match raton::al_esc(capturado) {
                    Accion::Soltar => {
                        crate::raton_de_juego::soltar();
                        self.aviso_desde = None;
                        Respuesta::Comido
                    }
                    _ => Respuesta::Salir,
                };
            }
            // El izquierdo en la vista: capturado, elige lo de la mira al
            // soltar; suelto, vuelve a capturar el raton.
            Ev::Bajar(_, _, 0) | Ev::Doble(..) => {
                let accion = match raton::al_clic(capturado) {
                    Accion::Capturar if !self.capturar() => Accion::Soltar,
                    a => a,
                };
                if let Some(a) = &mut self.andando {
                    a.pulsado = Some(accion);
                }
                return Respuesta::Comido;
            }
            _ => {}
        }
        let Some(a) = &mut self.andando else {
            return Respuesta::Sigue;
        };
        match *ev {
            // V: salir.
            Ev::Tecla(0x56) => Respuesta::Salir,
            Ev::Tecla(0x20) => {
                // La repeticion de la tecla no es un segundo toque.
                if !std::mem::replace(&mut a.espacio_abajo, true)
                    && modo == Modo::Creativo
                    && a.doble.toca(ahora_ms())
                {
                    a.cuerpo = paseo::alternar_vuelo(&a.cuerpo);
                }
                Respuesta::Comido
            }
            Ev::TeclaSoltada(0x20) => {
                a.espacio_abajo = false;
                Respuesta::Comido
            }
            // Tab: fantasma o creativo.
            Ev::Tecla(0x09) => {
                self.modo = modo.otro();
                a.cuerpo = paseo::con_modo(&a.cuerpo, self.modo);
                Respuesta::Comido
            }
            // F1: esconder (o volver a ensenar) la mira, el letrero y las
            // teclas, como en los juegos de bloques.
            Ev::Tecla(0x70) => {
                self.sin_rotulos = !self.sin_rotulos;
                Respuesta::Comido
            }
            // O: el ojo de pez curvo.
            Ev::Tecla(0x4F) => {
                self.ajuste(21);
                Respuesta::Comido
            }
            // + y -: la altura de los ojos.
            Ev::Tecla(0xBB | 0x6B) => {
                self.ojos = Some(paseo::altura_de_ojos::mas(self.ojos()));
                Respuesta::Comido
            }
            Ev::Tecla(0xBD | 0x6D) => {
                self.ojos = Some(paseo::altura_de_ojos::menos(self.ojos()));
                Respuesta::Comido
            }
            // Las de andar (se leen del teclado en cada vuelta) y las de la
            // orbita y los marcos, que aqui no van.
            Ev::Tecla(vk) | Ev::TeclaSoltada(vk) => {
                if matches!(vk, 0x42 | 0x45 | 0x4C | 0x54 | 0x7A) {
                    // B tema, E aristas, L panel, T encima, F11 (la C es
                    // agacharse mientras se pasea).
                    Respuesta::Sigue
                } else {
                    Respuesta::Comido
                }
            }
            Ev::Caracter(_) => Respuesta::Comido,
            // Se mira con lo movido de la entrada cruda (ver `vuelta`), no
            // con el cursor (clavado en el centro).
            Ev::Mover(..) => Respuesta::Comido,
            // Soltar el izquierdo pulsado en la vista: con el raton capturado
            // (como el toque en la mira de Android), elegir lo que hay en la
            // mira; si lo capturo, nada. Si no se pulso aqui (se pulso en el
            // panel), es de la ventana.
            Ev::Subir(_, _, 0) => match a.pulsado.take() {
                None => Respuesta::Sigue,
                Some(Accion::Elegir) => Respuesta::Elegir,
                Some(_) => Respuesta::Comido,
            },
            // El derecho saca el menu (al soltarlo); el resto del raton no
            // mueve la orbita mientras se pasea.
            Ev::Subir(_, _, 2) => Respuesta::Sigue,
            Ev::Bajar(..) | Ev::Subir(..) | Ev::Doble(..) | Ev::Rueda(..) | Ev::Desplazar(..) => {
                Respuesta::Comido
            }
            _ => Respuesta::Sigue,
        }
    }
}

fn ahora_ms() -> u64 {
    use std::sync::OnceLock;
    static INICIO: OnceLock<Instant> = OnceLock::new();
    INICIO.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// **Los mandos de ahora, del teclado**: solo con la ventana delante (las
/// teclas pulsadas en otra no andan).
fn mandos_del_teclado(hwnd: HWND) -> Mandos {
    // SAFETY: sin precondiciones; solo lee que ventana esta delante.
    if unsafe { GetForegroundWindow() } != hwnd {
        return Mandos::default();
    }
    // SAFETY: solo lee el estado de las teclas del hilo.
    let abajo = |vk: i32| unsafe { GetKeyState(vk) } < 0;
    let eje = |mas: bool, menos: bool| f64::from(u8::from(mas)) - f64::from(u8::from(menos));
    Mandos {
        // W o arriba, S o abajo; D o derecha, A o izquierda. Con un teclado
        // frances (AZERTY) las mismas teclas son Z, Q, S y D: tambien valen.
        avance: eje(
            abajo(0x57) || abajo(0x5A) || abajo(0x26),
            abajo(0x53) || abajo(0x28),
        ),
        lado: eje(
            abajo(0x44) || abajo(0x27),
            abajo(0x41) || abajo(0x51) || abajo(0x25),
        ),
        subir: abajo(0x20),
        // Mayus o C: agacharse andando; volando (y de fantasma), bajar.
        bajar: abajo(0x10) || abajo(0x43),
        agachar: abajo(0x10) || abajo(0x43),
        // Ctrl: correr (como en los juegos de bloques; tambien dos toques de W).
        correr: abajo(0x11),
    }
}

/// **La vista desde el paseo**: la de la orbita (`base`: el corte, lo
/// elegido, el tema...) con la camara, la luz y el ojo del paseo.
pub(super) fn vista_desde(cam: &CamaraDePaseo, base: Vista3d, w: u32, h: u32) -> Vista3d {
    let (r, u, f) = cam.ejes();
    let luz = super::unit(super::suma(
        super::suma(super::por(f, -0.5), super::por(u, 0.75)),
        super::por(r, 0.35),
    ));
    let mut v = base;
    v.mvp = cam.matriz(w, h);
    v.luz = [luz[0] as f32, luz[1] as f32, luz[2] as f32, 0.0];
    v.ojo = [cam.ojo[0] as f32, cam.ojo[1] as f32, cam.ojo[2] as f32, 1.0];
    v.arista[0] = crate::gpu3d::pixeles_a_distancia_uno(cam.campo, h);
    v
}
