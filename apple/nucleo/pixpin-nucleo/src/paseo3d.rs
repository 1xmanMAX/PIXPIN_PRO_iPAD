//! **El modo paseo del visor 3D del Mac** (Windows `ventana3d/paseo.rs`,
//! 10-nov-2026; Android v0.203): recorrer el modelo en primera persona, de
//! fantasma (lo atraviesa todo) o en creativo (anda con gravedad, sube
//! peldanos, vuela con dos toques de Espacio y no atraviesa nada). Las
//! cuentas son de `pindesk_geom::paseo` y `pindesk_geom::choques`, como en
//! Windows; aqui, lo que Windows hace en su ventana: la rejilla de choques,
//! el cuerpo, el ojo suave, el balanceo, la patada al correr y la camara que
//! se pinta. Swift le da los mandos del teclado y el raton en cada
//! fotograma y pinta la matriz que sale.
//!
//! La rejilla se hace al crear el paseo ([`Modelo3dApple::paseo`]): con un
//! millon de triangulos tarda un par de segundos, asi que Swift lo llama
//! fuera del hilo principal.

use std::sync::{Arc, Mutex};
use std::time::Instant;

use pindesk_geom::choques::{RejillaDeChoques, SopaEnArrays};
use pindesk_geom::paseo::juego::{self, Balanceo, CampoDeVision, Curva, OjoSuave, Patada};
use pindesk_geom::paseo::{self, Cuerpo, DobleToque, Mandos, Modo, Reglas};

use crate::modelos3d::{Caja3d, Modelo3dApple, Punto3d};

type Rejilla = RejillaDeChoques<SopaEnArrays>;

/// Los mandos de este fotograma (`avance` y `lado` de -1 a 1; lado +1, la
/// derecha).
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct MandosPaseo {
    pub avance: f64,
    pub lado: f64,
    /// Espacio: saltar o subir volando.
    pub subir: bool,
    /// Ctrl o C: agacharse andando; volando, bajar.
    pub bajar: bool,
    /// Mayus.
    pub correr: bool,
}

/// Los ajustes del paseo (Windows los guarda en el equipo; aqui, Swift en
/// los de este Mac).
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct AjustesPaseo {
    /// 0,5 a 2.
    pub sensibilidad: f64,
    /// Los grados del lado corto (60 a 110).
    pub campo: i32,
    pub balanceo: bool,
    /// El ojo de pez curvo (O): la vista recta mas abierta y una pasada que
    /// la curva en la pantalla (Windows `gpu3d.rs`, `SOMBREADOR_PEZ`).
    #[uniffi(default = false)]
    pub curvo: bool,
}

/// **Lo que se pinta** este fotograma y lo que se escribe encima.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct VistaPaseo {
    /// 16 `f32` por filas, como [`crate::modelos3d::camara_matriz`].
    pub matriz: Vec<f32>,
    pub ojo: Punto3d,
    pub luz: Punto3d,
    /// Algo se mueve aunque no se toque nada (cayendo, el ojo bajando un
    /// peldano...): seguir pintando.
    pub en_marcha: bool,
    /// `fantasma` o `creativo`.
    pub modo: String,
    /// La altura de los ojos, en centimetros.
    pub ojos_cm: u32,
    /// Sin rejilla: se pasea sin choques.
    pub sin_choques: bool,
    /// El rumbo (0 N, 1 NE ... 7 NO) para la brujula.
    pub rumbo: u32,
    /// La planta en que se esta, si el modelo tiene niveles.
    pub nivel: Option<String>,
    pub agachado: bool,
    pub corriendo: bool,
    /// Volando (el fantasma, siempre): subir y bajar en vez de saltar y
    /// agacharse.
    pub volando: bool,
    /// Hacia donde se mira (unitaria): el rayo de la mira, para saber que
    /// hay en ella.
    pub adelante: Punto3d,
    /// Con el ojo de pez, los 4 numeros del sombreador que curva
    /// (`Curva::uniformes`); vacio, recto.
    pub curva: Vec<f32>,
}

struct Estado {
    rejilla: Option<Rejilla>,
    firmes: Vec<bool>,
    niveles: Vec<(String, f64)>,
    origen_z: f64,
    upm: f64,
    suelo_minimo: f64,
    centro: [f64; 3],
    modo: Modo,
    ojos: f64,
    cuerpo: Cuerpo,
    ultimo: Option<Instant>,
    doble: DobleToque,
    espacio_abajo: bool,
    ojo_suave: OjoSuave,
    balanceo: Balanceo,
    patada: Patada,
    ojo_mostrado: Option<[f64; 3]>,
    k_campo: f64,
    corriendo: bool,
    ajustes: AjustesPaseo,
}

impl Estado {
    fn reglas(&self) -> Reglas {
        Reglas {
            unidades_por_metro: self.upm,
            ojos: self.ojos,
            modo: self.modo,
            suelo_minimo: self.suelo_minimo,
        }
    }
}

/// **Un paseo por un modelo** (uno por vez que se entra).
#[derive(uniffi::Object)]
pub struct Paseo3d {
    e: Mutex<Estado>,
}

fn p3(p: [f64; 3]) -> Punto3d {
    Punto3d {
        x: p[0],
        y: p[1],
        z: p[2],
    }
}

fn unit(v: [f64; 3]) -> [f64; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-20);
    [v[0] / l, v[1] / l, v[2] / l]
}

#[uniffi::export]
impl Modelo3dApple {
    /// **Entrar a pasear** desde la orbita (`objetivo`, `rumbo`), con lo
    /// cortado por la caja de seccion (`corte`) fuera. Hace la rejilla de
    /// choques: llamarlo fuera del hilo principal.
    pub fn paseo(&self, objetivo: Punto3d, rumbo: f64, corte: Option<Caja3d>) -> Arc<Paseo3d> {
        let m = self.modelo();
        let upm = paseo::unidades_por_metro(m.metros, m.caja);
        let atraviesa: Vec<bool> = m
            .elementos
            .iter()
            .map(|e| paseo::atraviesa(&e.tipo))
            .collect();
        let firmes: Vec<bool> = m
            .elementos
            .iter()
            .map(|e| paseo::es_suelo(&e.tipo))
            .collect();
        let tri: Vec<u32> = m.opacos.iter().chain(&m.transparentes).copied().collect();
        let elem: Vec<u32> = tri
            .chunks_exact(3)
            .map(|t| m.vertices.get(t[0] as usize).map_or(0, |v| v.elemento))
            .collect();
        let xyz: Vec<f32> = m.vertices.iter().flat_map(|v| v.pos).collect();
        let seccion = corte.map(|c| [c.x0, c.y0, c.z0, c.x1, c.y1, c.z1]);
        let mut rejilla = std::panic::catch_unwind(move || {
            RejillaDeChoques::construir_con(
                SopaEnArrays {
                    xyz,
                    tri,
                    elem: Some(elem),
                },
                upm,
                256,
                |e| !atraviesa.get(e as usize).copied().unwrap_or(false),
            )
        })
        .ok();
        // Lo cortado por la caja no se pisa ni se choca.
        if let (Some(r), Some(s)) = (&mut rejilla, seccion) {
            let s = s.map(f64::from);
            let h = 1e-4;
            r.filtro = Some(Box::new(move |_, _, x, y, z| {
                x >= s[0] - h
                    && y >= s[1] - h
                    && z >= s[2] - h
                    && x <= s[3] + h
                    && y <= s[4] + h
                    && z <= s[5] + h
            }));
        }
        let caja = m.caja_util();
        let centro = [
            (caja[0] + caja[3]) as f64 / 2.0,
            (caja[1] + caja[4]) as f64 / 2.0,
            (caja[2] + caja[5]) as f64 / 2.0,
        ];
        let mut e = Estado {
            rejilla,
            firmes,
            niveles: m
                .niveles
                .iter()
                .map(|n| (n.nombre.clone(), n.cota))
                .collect(),
            origen_z: m.origen[2],
            upm,
            suelo_minimo: caja[2] as f64,
            centro,
            modo: Modo::default(),
            ojos: paseo::altura_de_ojos::POR_DEFECTO,
            cuerpo: Cuerpo::default(),
            ultimo: None,
            doble: DobleToque::default(),
            espacio_abajo: false,
            ojo_suave: OjoSuave::default(),
            balanceo: Balanceo::default(),
            patada: Patada::default(),
            ojo_mostrado: None,
            k_campo: 1.0,
            corriendo: false,
            ajustes: AjustesPaseo {
                sensibilidad: 1.0,
                campo: CampoDeVision::LIBRE_MIN,
                balanceo: true,
                curvo: false,
            },
        };
        let reglas = e.reglas();
        let niveles: Vec<f64> = m
            .niveles
            .iter()
            .map(|n| n.cota * upm - m.origen[2])
            .collect();
        let firmes = &e.firmes;
        let firme = |i: u32| firmes.get(i as usize).copied().unwrap_or(true);
        let con_firmes = e.rejilla.as_ref().map(|r| paseo::ConFirmes {
            rejilla: r,
            firme: &firme,
        });
        let cuerpo = paseo::empezar(
            [objetivo.x, objetivo.y, objetivo.z],
            rumbo,
            caja,
            seccion,
            con_firmes.as_ref().map(|c| c as &dyn paseo::Mundo),
            &reglas,
            &niveles,
        );
        e.cuerpo = cuerpo;
        Arc::new(Paseo3d { e: Mutex::new(e) })
    }
}

#[uniffi::export]
impl Paseo3d {
    /// **Un fotograma**: un paso con los `mandos` y la camara para una vista
    /// de `ancho` × `alto` (`radio`: el del modelo, para el plano lejano).
    pub fn paso(&self, mandos: MandosPaseo, ancho: u32, alto: u32, radio: f64) -> VistaPaseo {
        let mut g = self.e.lock().unwrap_or_else(|p| p.into_inner());
        let a = &mut *g;
        let ahora = Instant::now();
        let dt = a
            .ultimo
            .map_or(0.0, |u| ahora.duration_since(u).as_secs_f64());
        a.ultimo = Some(ahora);
        let reglas = a.reglas();
        let m = Mandos {
            avance: mandos.avance,
            lado: mandos.lado,
            subir: mandos.subir,
            bajar: mandos.bajar,
            correr: mandos.correr,
            agachar: mandos.bajar,
        };
        let mundo = a.rejilla.as_ref().map(|r| r as &dyn paseo::Mundo);
        let n = paseo::paso(&a.cuerpo, &m, dt, &reglas, mundo);
        // El ojo ensenado: sin saltos en una escalera y con el vaiven de andar.
        let e = reglas.unidades_por_metro;
        let ojo = paseo::ojo(&n, &reglas);
        let suave = (a.cuerpo.en_suelo && n.en_suelo) || a.cuerpo.agachado != n.agachado;
        let z = a.ojo_suave.seguir(ojo[2], suave, dt, 0.6 * e);
        let andado = (n.x - a.cuerpo.x).hypot(n.y - a.cuerpo.y) / e;
        a.corriendo = m.correr && !n.agachado && andado > 0.0;
        let pisando = n.en_suelo && !n.volando;
        let (lado, alto_b) = a
            .balanceo
            .paso(andado, pisando, a.corriendo, dt, a.ajustes.balanceo);
        let (rx, ry) = (n.rumbo.sin(), -n.rumbo.cos());
        let mostrado = [
            ojo[0] + rx * lado * e,
            ojo[1] + ry * lado * e,
            z + alto_b * e,
        ];
        a.k_campo = a.patada.paso(a.corriendo, dt);
        a.cuerpo = n;
        a.ojo_mostrado = Some(mostrado);

        let campo = if a.ajustes.curvo {
            Curva::para(ancho, alto).vertical_de_la_fuente()
        } else {
            juego::abierto(
                CampoDeVision::vertical(a.ajustes.campo, ancho, alto),
                a.k_campo,
            )
        };
        let cam = paseo::camara_con(&a.cuerpo, &reglas, a.centro, radio, campo, a.ojo_mostrado);
        let matriz: Vec<f32> = cam.matriz(ancho, alto).iter().flatten().copied().collect();
        let (r, u, f) = cam.ejes();
        let luz = unit([
            -0.5 * f[0] + 0.75 * u[0] + 0.35 * r[0],
            -0.5 * f[1] + 0.75 * u[1] + 0.35 * r[1],
            -0.5 * f[2] + 0.75 * u[2] + 0.35 * r[2],
        ]);
        let en_marcha = !m.quieto()
            || a.cuerpo.vz != 0.0
            || a.ojo_suave.falta != 0.0
            || (a.patada.cuanto > 0.0 && a.patada.cuanto < 1.0)
            || (a.modo == Modo::Creativo
                && !a.cuerpo.volando
                && !a.cuerpo.en_suelo
                && a.rejilla.is_some());
        let pies_m = (a.cuerpo.pies + a.origen_z) / e;
        VistaPaseo {
            matriz,
            ojo: p3(cam.ojo),
            luz: p3(luz),
            en_marcha,
            modo: match a.modo {
                Modo::Fantasma => "fantasma".into(),
                Modo::Creativo => "creativo".into(),
            },
            ojos_cm: (a.ojos * 100.0).round() as u32,
            sin_choques: a.rejilla.is_none(),
            rumbo: juego::cardinal(a.cuerpo.rumbo) as u32,
            nivel: juego::nivel(&a.niveles, pies_m),
            agachado: a.cuerpo.agachado,
            corriendo: a.corriendo,
            volando: a.cuerpo.volando,
            adelante: p3(f),
            curva: if a.ajustes.curvo {
                Curva::para(ancho, alto).uniformes().to_vec()
            } else {
                Vec::new()
            },
        }
    }

    /// **Mirar** arrastrando `dx`, `dy` pixeles en una vista de `ancho` ×
    /// `alto`: media vuelta por el lado corto, por la sensibilidad.
    pub fn mirar(&self, dx: f64, dy: f64, ancho: u32, alto: u32) {
        let mut a = self.e.lock().unwrap_or_else(|p| p.into_inner());
        let s = juego::sensibilidad(a.ajustes.sensibilidad);
        let k = std::f64::consts::PI / ancho.min(alto).max(1) as f64 * s;
        a.cuerpo = paseo::mirar(&a.cuerpo, -dx * k, -dy * k);
    }

    /// Espacio pulsado (`abajo`) o soltado: dos toques seguidos, en
    /// creativo, vuelan o vuelven a andar. La repeticion de la tecla no es
    /// un segundo toque.
    pub fn espacio(&self, abajo: bool) {
        let mut g = self.e.lock().unwrap_or_else(|p| p.into_inner());
        let a = &mut *g;
        if !abajo {
            a.espacio_abajo = false;
            return;
        }
        let ms = a.doble_ms();
        if !std::mem::replace(&mut a.espacio_abajo, true)
            && a.modo == Modo::Creativo
            && a.doble.toca(ms)
        {
            a.cuerpo = paseo::alternar_vuelo(&a.cuerpo);
        }
    }

    /// Tab: fantasma o creativo.
    pub fn otro_modo(&self) {
        let mut a = self.e.lock().unwrap_or_else(|p| p.into_inner());
        a.modo = a.modo.otro();
        a.cuerpo = paseo::con_modo(&a.cuerpo, a.modo);
    }

    /// + y -: la altura de los ojos.
    pub fn ojos(&self, mas: bool) {
        let mut a = self.e.lock().unwrap_or_else(|p| p.into_inner());
        a.ojos = if mas {
            paseo::altura_de_ojos::mas(a.ojos)
        } else {
            paseo::altura_de_ojos::menos(a.ojos)
        };
    }

    pub fn poner_ajustes(&self, ajustes: AjustesPaseo) {
        let mut a = self.e.lock().unwrap_or_else(|p| p.into_inner());
        a.ajustes = AjustesPaseo {
            sensibilidad: juego::sensibilidad(ajustes.sensibilidad),
            campo: CampoDeVision::ajustar(ajustes.campo),
            balanceo: ajustes.balanceo,
            curvo: ajustes.curvo,
        };
    }
}

impl Estado {
    fn doble_ms(&self) -> u64 {
        use std::sync::OnceLock;
        static INICIO: OnceLock<Instant> = OnceLock::new();
        INICIO.get_or_init(Instant::now).elapsed().as_millis() as u64
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn quieto() -> MandosPaseo {
        MandosPaseo {
            avance: 0.0,
            lado: 0.0,
            subir: false,
            bajar: false,
            correr: false,
        }
    }

    /// Un suelo de 20 x 20 m en z = 0.
    fn suelo() -> Arc<Modelo3dApple> {
        use pindesk_cad::modelo3d::{Elemento, Modelo3d, V3};
        let v = |x: f32, y: f32| V3 {
            pos: [x, y, 0.0],
            normal: 0,
            color: 0,
            elemento: 0,
        };
        let m = Modelo3d {
            caja: [-10.0, -10.0, 0.0, 10.0, 10.0, 3.0],
            vertices: vec![
                v(-10.0, -10.0),
                v(10.0, -10.0),
                v(10.0, 10.0),
                v(-10.0, 10.0),
            ],
            opacos: vec![0, 1, 2, 0, 2, 3],
            elementos: vec![Elemento {
                tipo: "IfcSlab".into(),
                ..Default::default()
            }],
            metros: 1.0,
            ..Default::default()
        };
        Modelo3dApple::de_modelo(m)
    }

    #[test]
    fn se_anda_de_pie_sobre_el_suelo_y_el_fantasma_vuela() {
        let m = suelo();
        let p = m.paseo(
            Punto3d {
                x: 0.0,
                y: 0.0,
                z: 1.0,
            },
            0.0,
            None,
        );
        let v0 = p.paso(quieto(), 800, 600, 15.0);
        assert_eq!(v0.modo, "creativo");
        assert!(!v0.sin_choques);
        assert_eq!(v0.matriz.len(), 16);
        assert_eq!(v0.ojos_cm, 170);
        // Los ojos a 1,7 m del suelo.
        assert!((v0.ojo.z - 1.7).abs() < 0.2, "{}", v0.ojo.z);
        std::thread::sleep(std::time::Duration::from_millis(40));
        let v1 = p.paso(
            MandosPaseo {
                avance: 1.0,
                ..quieto()
            },
            800,
            600,
            15.0,
        );
        assert!((v1.ojo.x - v0.ojo.x).abs() + (v1.ojo.y - v0.ojo.y).abs() > 0.0);
        p.ojos(true);
        assert!(p.paso(quieto(), 800, 600, 15.0).ojos_cm > 170);
        p.otro_modo();
        assert_eq!(p.paso(quieto(), 800, 600, 15.0).modo, "fantasma");
    }

    /// Como en los juegos de bloques: arrastrar hacia abajo mira abajo y a la
    /// derecha, a la derecha; y dos toques de saltar vuelan o aterrizan.
    #[test]
    fn se_mira_hacia_donde_va_el_dedo_y_dos_saltos_vuelan() {
        let o = Punto3d {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        };
        let p = suelo().paseo(o, 0.0, None);
        assert!(!p.paso(quieto(), 800, 600, 15.0).volando);
        p.mirar(0.0, 50.0, 800, 600);
        assert!(p.paso(quieto(), 800, 600, 15.0).adelante.z < -0.1);
        p.mirar(0.0, -100.0, 800, 600);
        assert!(p.paso(quieto(), 800, 600, 15.0).adelante.z > 0.1);
        // A la derecha, visto desde arriba, es girar con el reloj.
        let a = p.paso(quieto(), 800, 600, 15.0).adelante;
        p.mirar(50.0, 0.0, 800, 600);
        let b = p.paso(quieto(), 800, 600, 15.0).adelante;
        assert!(a.x * b.y - a.y * b.x < -0.1);
        for _ in 0..2 {
            p.espacio(true);
            p.espacio(false);
        }
        assert!(p.paso(quieto(), 800, 600, 15.0).volando);
    }
}
