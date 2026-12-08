//! **Cuanto se pinta mientras se mueve el plano** (como `CalidadDelPlano`
//! de PinDesk Android v0.186): quieto se pinta todo, nitido; mientras se
//! arrastra o se acerca, si los fotogramas no llegan a tiempo, se deja de
//! pintar lo que en pantalla es diminuto (rayas de un par de pixeles, tramas
//! finas, letras que no se leen). Al soltar, el fotograma siguiente vuelve a
//! tener todo.
//!
//! Los umbrales son los de `lector_cad::teselar::Detalle` (la libreria los
//! copia de Android): `Detalle::QUIETO` son exactamente los tamanos minimos
//! que el visor usaba siempre (0,75 px rayas y arcos, 1 px rellenos, 2 px
//! tramas, 3 px letras), asi que quieto el plano se ve igual que antes.
//!
//! **Cuanto se aligera lo decide lo medido** (13-nov-2026, Android bcd680f5:
//! «que no se decida por gama alta, media o baja; que haya niveles, del 0 sin
//! optimizar a lo maximo, y que se suba segun lo que se mida al mover»):
//! [`Calidad`] lleva un `pindesk_geom::ritmo::ControlDeNiveles` de los
//! niveles 0 a 3 de `Detalle::MOVIENDO`. Sube a mitad de un gesto si dos de
//! cada tres de los ultimos doce fotogramas pasan de 25 ms; prueba uno menos
//! en el gesto siguiente si va sobrado unos cuatro segundos. Con cual se
//! empieza lo dice lo aprendido en este equipo con planos de su peso (uno
//! menos de lo que predice; [`aprendido`] y [`apuntar`], tambien para el
//! visor 3D). Antes lo decidia la gama del equipo ([`Gama`], que sigue para
//! lo que no se mide, como el piso de las aristas del 3D).
//!
//! En el PC no hay el bufer a menos pixeles de Android (aqui se pinta siempre
//! a toda resolucion y con MSAA), asi que los niveles «suaves» de alli (todo,
//! a menos pixeles) no hacen falta.
//!
//! **El nivel 0 es el de Android 0.218** (9e47a450, «en el nivel 0 se pintan
//! los vectores en cada fotograma; las teselas, desde el 3»): aqui no hay
//! teselas, asi que todos los niveles son vectores con la camara de cada
//! fotograma, y el 0 es todo a toda resolucion (`Detalle::QUIETO`). De aquel
//! cambio vale aqui el regulador ([`HUECO_MS`] y a saltos, como el 3D): un
//! plano enorme que la tarjeta pinta a 300 ms por fotograma antes no contaba
//! nada (se tomaba por pausa) y el nivel no subia nunca. Las pausas del raton
//! las quita [`Calidad::pintado`] (como `MarchaDelGesto::intervalo`).

use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, Instant};

pub use lector_cad::teselar::Detalle;

/// Entre dos fotogramas mas separados que esto no se estaba moviendo de
/// seguido (se paro y volvio a arrastrar): no se mide.
const PAUSA: Duration = Duration::from_millis(250);

/// **Un hueco en los planos es de mas de dos segundos** (Android 0.218,
/// `NivelesDelPlano.HUECO_MS`): sabiendo cuando acabo el fotograma anterior
/// ([`Calidad::pintado`]) las pausas del raton ya no cuentan, y lo que queda
/// es lo que tarda de verdad.
pub const HUECO_MS: f32 = 2_000.0;

/// La gama del equipo para el visor de planos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gama {
    Alta,
    Media,
    Baja,
}

/// **La gama, de lo que se sabe del equipo al arrancar** (`pindesk_nivel`:
/// el nivel decidido, la memoria de video dedicada y los nucleos): el nivel
/// `Ligero` es gama baja; con grafica dedicada de 2 GB o mas y 4 nucleos o
/// mas, alta; lo demas (los graficos integrados), media.
pub fn gama_del_equipo(ligero: bool, vram_dedicada_bytes: u64, nucleos_fisicos: u32) -> Gama {
    const GIB: u64 = 1 << 30;
    if ligero {
        Gama::Baja
    } else if vram_dedicada_bytes >= 2 * GIB && nucleos_fisicos >= 4 {
        Gama::Alta
    } else {
        Gama::Media
    }
}

/// La gama de este proceso (la pone la app al arrancar, [`fijar_gama`]).
static GAMA: AtomicU8 = AtomicU8::new(1);

/// Apunta la gama del equipo; los visores que se abran despues la usan.
pub fn fijar_gama(g: Gama) {
    let v = match g {
        Gama::Alta => 0,
        Gama::Media => 1,
        Gama::Baja => 2,
    };
    GAMA.store(v, Ordering::Relaxed);
}

/// La gama apuntada (media si nadie la dijo).
pub fn gama() -> Gama {
    match GAMA.load(Ordering::Relaxed) {
        0 => Gama::Alta,
        2 => Gama::Baja,
        _ => Gama::Media,
    }
}

// ---------------------------------------------------------------- lo aprendido

/// **Lo aprendido de los niveles, guardado en este equipo** (Android
/// bcd680f5, `NivelesAprendidos.kt`): una curva
/// ([`pindesk_geom::ritmo::AprendizDeNiveles`]) por visor y por tamano de
/// pantalla, en `<datos>/cache/niveles-aprendidos.txt`, con la huella del
/// equipo (si el archivo viaja a otro, alli se empieza de cero). La app dice
/// donde y la huella al arrancar ([`poner_equipo`]).
static EQUIPO: std::sync::Mutex<Option<(std::path::PathBuf, String)>> = std::sync::Mutex::new(None);

/// Donde se guarda lo aprendido y la huella del equipo (procesador, grafica).
pub fn poner_equipo(carpeta: &std::path::Path, huella: &str) {
    if let Ok(mut g) = EQUIPO.lock() {
        *g = Some((carpeta.join("niveles-aprendidos.txt"), huella.to_string()));
    }
}

/// La clave de un visor: el visor y el tamano de la pantalla principal
/// (pintar 3840 × 2160 no cuesta lo que 1920 × 1080).
#[cfg(not(windows))]
fn clave(visor: &str) -> String {
    // En el Mac la medida de la pantalla la da Swift; aqui, la del visor.
    visor.to_string()
}

#[cfg(windows)]
fn clave(visor: &str) -> String {
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
    // SAFETY: solo lee una medida del sistema.
    let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    format!("{visor}@{}x{}", w.max(h), w.min(h))
}

/// Un archivo de la carpeta de lo aprendido (los ajustes del paseo), si la
/// app dijo cual es.
pub fn archivo(nombre: &str) -> Option<std::path::PathBuf> {
    equipo().and_then(|(a, _)| a.parent().map(|p| p.join(nombre)))
}

fn equipo() -> Option<(std::path::PathBuf, String)> {
    EQUIPO.lock().ok()?.clone()
}

/// Lo aprendido para `visor` en este equipo (vacio si nada).
pub fn aprendido(visor: &str, maximo: usize) -> pindesk_geom::ritmo::AprendizDeNiveles {
    let Some((archivo, huella)) = equipo() else {
        return pindesk_geom::ritmo::AprendizDeNiveles::nuevo(maximo);
    };
    let k = clave(visor);
    let texto = std::fs::read_to_string(archivo).unwrap_or_default();
    let suyo = texto
        .lines()
        .find_map(|l| l.strip_prefix(&k).and_then(|r| r.strip_prefix('=')));
    pindesk_geom::ritmo::AprendizDeNiveles::de_texto(maximo, suyo, &huella)
}

/// Apunta lo de esta sesion: con un modelo de `complejidad`, el `nivel` que
/// fue bien. Devuelve lo aprendido ya con ello.
pub fn apuntar(
    visor: &str,
    maximo: usize,
    complejidad: u64,
    nivel: usize,
) -> pindesk_geom::ritmo::AprendizDeNiveles {
    let mut a = aprendido(visor, maximo);
    a.apuntar(complejidad, nivel);
    if let Some((archivo, huella)) = equipo() {
        guardar_linea(&archivo, &clave(visor), &a.a_texto(&huella));
    }
    tracing::info!(visor, complejidad, nivel, aprendido = %a.texto(), "niveles: aprendido");
    a
}

/// Escribe `k=texto` en `archivo`, en lugar de la linea de `k` que hubiera.
fn guardar_linea(archivo: &std::path::Path, k: &str, texto: &str) {
    let antes = std::fs::read_to_string(archivo).unwrap_or_default();
    let mut lineas: Vec<String> = antes
        .lines()
        .filter(|l| !l.starts_with(&format!("{k}=")) && !l.trim().is_empty())
        .map(str::to_string)
        .collect();
    lineas.push(format!("{k}={texto}"));
    let t = archivo.with_extension("tmp");
    let hecho = archivo
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(&t, lineas.join("\n") + "\n"))
        .and_then(|()| std::fs::rename(&t, archivo));
    if let Err(e) = hecho {
        tracing::debug!(?e, "no se pudo guardar lo aprendido de los niveles");
    }
}

/// **Lo guardado en otro archivo de lo aprendido** (`nombre`, junto a
/// `niveles-aprendidos.txt`) para `visor` en esta pantalla, y la huella del
/// equipo con que se guarda: lo de cada PDF del lector (Android `2becaa6d`,
/// `LoAprendidoDelPdf`). `None` si la app no dijo donde.
pub fn leer_de(nombre: &str, visor: &str) -> Option<(Option<String>, String)> {
    let (_, huella) = equipo()?;
    let archivo = archivo(nombre)?;
    let k = clave(visor);
    let texto = std::fs::read_to_string(archivo).unwrap_or_default();
    let suyo = texto
        .lines()
        .find_map(|l| l.strip_prefix(&k).and_then(|r| r.strip_prefix('=')))
        .map(str::to_string);
    Some((suyo, huella))
}

/// Guarda `texto` para `visor` en el archivo `nombre` (ver [`leer_de`]).
pub fn guardar_en(nombre: &str, visor: &str, texto: &str) {
    if let Some(archivo) = archivo(nombre) {
        guardar_linea(&archivo, &clave(visor), texto);
    }
}

/// Lo que se aprende de este equipo y este plano mientras se mueve: **el
/// nivel lo decide lo medido** (`pindesk_geom::ritmo::ControlDeNiveles`,
/// Android bcd680f5): sube a mitad de un gesto si va lento y prueba uno
/// menos entre gestos si va sobrado; con cual se empieza, lo aprendido en
/// este equipo con planos de su peso (uno menos de lo que predice). La gama
/// ya no decide; lo elegido en Ajustes («Menos detalle al mover»)
/// desactivado si: nunca se aligera.
#[derive(Debug, Clone)]
pub struct Calidad {
    control: pindesk_geom::ritmo::ControlDeNiveles,
    /// Cuando se pinto el ultimo fotograma moviendose.
    anterior: Option<Instant>,
    /// Cuando acabo de pintarse el anterior (lo apunta [`Calidad::pintado`]).
    fin_del_anterior: Option<Instant>,
    moviendo: bool,
    /// Lo que pesa el plano (para aprender), 0 si no se sabe.
    carga: u64,
}

impl Default for Calidad {
    fn default() -> Self {
        Calidad::nueva()
    }
}

/// El nivel mas ligero de los planos.
pub const MAXIMO: usize = Detalle::MOVIENDO.len() - 1;

impl Calidad {
    /// Sin saber aun el plano: en el 0.
    pub fn nueva() -> Calidad {
        Calidad::de_nivel(0, 0)
    }

    /// **Para un plano que pesa `carga`** ([`crate::modelo::Modelo::carga`]):
    /// empieza en lo aprendido para su peso, menos uno.
    pub fn para_plano(carga: u64) -> Calidad {
        let a = aprendido("plano", MAXIMO);
        let mut c = Calidad::de_nivel(a.nivel_inicial(carga), carga);
        c.control.predicho = a.nivel_predicho(carga);
        c
    }

    /// Como [`Calidad::para_plano`], solo con si el plano es pesado (los de
    /// antes del 13-nov-2026).
    pub fn nueva_para(pesado: bool) -> Calidad {
        Calidad::para_plano(if pesado { 3_000_000 } else { 0 })
    }

    pub fn de_gama(_g: Gama) -> Calidad {
        Calidad::nueva()
    }

    fn de_nivel(nivel: usize, carga: u64) -> Calidad {
        let maximo = match pindesk_ui::ahorro::eleccion(pindesk_ui::ahorro::Ahorro::DETALLE) {
            Some(false) => 0,
            _ => MAXIMO,
        };
        Calidad {
            control: pindesk_geom::ritmo::ControlDeNiveles::con(maximo, nivel, HUECO_MS, true),
            anterior: None,
            fin_del_anterior: None,
            moviendo: false,
            carga,
        }
    }

    /// El nivel de ahora (0 a 3): el puesto en este gesto.
    pub fn nivel(&self) -> usize {
        self.control.puesto()
    }

    /// Que se pinta: quieto, todo; moviendose, segun lo medido.
    pub fn detalle(&self, moviendose: bool) -> Detalle {
        Detalle::de(moviendose, self.control.puesto())
    }

    /// Apunta un fotograma pintado en `ahora`. Solo cuentan los seguidos
    /// mientras se mueve: quieto no hay prisa (y al parar, el gesto
    /// siguiente empieza con lo medido).
    pub fn fotograma(&mut self, ahora: Instant, moviendose: bool) {
        if !moviendose {
            if self.moviendo {
                self.control.al_parar();
            }
            self.moviendo = false;
            self.anterior = None;
            self.fin_del_anterior = None;
            return;
        }
        self.moviendo = true;
        let ms = self.anterior.replace(ahora).map_or(0.0, |a| {
            ahora.saturating_duration_since(a).as_secs_f32() * 1000.0
        });
        let ms = match self.fin_del_anterior.take() {
            // Se sabe cuando acabo el anterior: si desde entonces hasta que
            // se movio paso mas de `OCIOSO_MS`, era el raton parado (no la
            // tarjeta); si no, cuenta todo, hasta el hueco de dos segundos.
            Some(fin) => {
                let ocioso = ahora.saturating_duration_since(fin).as_millis() as i64;
                if ocioso > pindesk_geom::ritmo::MarchaDelGesto::OCIOSO_MS {
                    0.0
                } else {
                    ms
                }
            }
            // Sin saberlo, lo de antes: mas de `PAUSA` es una pausa.
            None if ms > PAUSA.as_secs_f32() * 1000.0 => 0.0,
            None => ms,
        };
        self.control.anotar(ms);
    }

    /// El fotograma que se apunto con [`Calidad::fotograma`] acabo de
    /// pintarse en `fin`.
    pub fn pintado(&mut self, fin: Instant) {
        if self.moviendo {
            self.fin_del_anterior = Some(fin);
        }
    }

    /// Los fotogramas moviendose de mas de 250 ms (antes no contaban).
    pub fn muy_lentos(&self) -> u64 {
        self.control.muy_lentos()
    }

    /// Lo que tardo un fotograma moviendose.
    pub fn medir(&mut self, t: Duration) {
        self.control.anotar(t.as_secs_f32() * 1000.0);
    }

    /// Al cerrar el visor: se aprende el nivel que fue bien con este plano.
    pub fn aprender(&mut self) {
        if self.carga > 0
            && self.control.maximo > 0
            && let Some(n) = self.control.observacion()
        {
            apuntar("plano", MAXIMO, self.carga, n);
            self.control.olvidar_lo_medido();
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn quieto_se_pinta_lo_de_siempre() {
        let d = Calidad::nueva().detalle(false);
        assert_eq!(d, Detalle::QUIETO);
        assert_eq!(
            (
                d.min_lineas,
                d.min_arcos,
                d.min_rellenos,
                d.min_tramas,
                d.min_letras
            ),
            (0.75, 0.75, 1.0, 2.0, 3.0)
        );
    }

    #[test]
    fn si_va_lento_moviendose_pinta_menos_y_al_parar_todo() {
        let mut c = Calidad::de_nivel(0, 1000);
        let t0 = Instant::now();
        for i in 0..40 {
            c.fotograma(t0 + Duration::from_millis(40 * i), true);
        }
        assert!(c.nivel() >= 1);
        assert!(c.detalle(true).min_lineas > Detalle::QUIETO.min_lineas);
        assert_eq!(c.detalle(false), Detalle::QUIETO);
        // Caso negativo: una pausa de 2 s entre fotogramas no cuenta como lenta.
        let mut q = Calidad::de_nivel(0, 1000);
        for i in 0..40 {
            q.fotograma(t0 + Duration::from_secs(2 * i), true);
        }
        assert_eq!(q.nivel(), 0);
    }

    /// Android 0.218 (ControlDeNivelesTest): un plano enorme a 400 ms por
    /// fotograma llega enseguida a lo mas ligero, a saltos.
    #[test]
    fn un_plano_muy_lento_sube_a_saltos() {
        let mut c = Calidad::de_nivel(0, 1000);
        let mut t = Instant::now();
        let mut k = 0;
        while c.nivel() < MAXIMO && k < 100 {
            c.fotograma(t, true);
            // La tarjeta tarda 400 ms y el raton sigue moviendose.
            t += Duration::from_millis(400);
            c.pintado(t);
            t += Duration::from_millis(2);
            k += 1;
        }
        assert_eq!(c.nivel(), MAXIMO);
        assert!(k <= 6, "tardo {k}");
        assert!(c.muy_lentos() > 0);
    }

    /// Lo que no es la tarjeta: el raton parado un rato con el boton puesto
    /// (la tarjeta acabo enseguida y el cambio llego mucho despues).
    #[test]
    fn el_raton_parado_no_es_un_fotograma_lento() {
        let mut c = Calidad::de_nivel(0, 1000);
        let mut t = Instant::now();
        for _ in 0..100 {
            c.fotograma(t, true);
            c.pintado(t + Duration::from_millis(5));
            t += Duration::from_millis(400);
        }
        assert_eq!(c.nivel(), 0);
        assert_eq!(c.muy_lentos(), 0);
    }

    #[test]
    fn la_gama_sale_del_nivel_la_grafica_y_los_nucleos() {
        const GIB: u64 = 1 << 30;
        assert_eq!(gama_del_equipo(false, 4 * GIB, 8), Gama::Alta);
        assert_eq!(gama_del_equipo(false, 0, 8), Gama::Media);
        assert_eq!(gama_del_equipo(true, 8 * GIB, 16), Gama::Baja);
        fijar_gama(Gama::Baja);
        assert_eq!(gama(), Gama::Baja);
        fijar_gama(Gama::Media);
        assert_eq!(gama(), Gama::Media);
    }
}
