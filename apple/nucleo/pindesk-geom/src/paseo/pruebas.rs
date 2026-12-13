//! El modo paseo (las de `PaseoTest.kt` de Android): la rejilla, el suelo,
//! los choques, los peldanos y que nada se atraviese en creativo.

use super::*;
use crate::choques::{RejillaDeChoques, SopaEnArrays};
use std::f64::consts::PI;

/// Una sopa de triangulos hecha a mano: cajas y cuadros.
#[derive(Default)]
struct Sopa {
    xyz: Vec<f32>,
    tri: Vec<u32>,
}

type P = [f64; 3];

impl Sopa {
    fn v(&mut self, p: P) -> u32 {
        self.xyz.extend([p[0] as f32, p[1] as f32, p[2] as f32]);
        (self.xyz.len() / 3 - 1) as u32
    }
    fn cuadro(&mut self, a: P, b: P, c: P, d: P) {
        let (i, j, k, l) = (self.v(a), self.v(b), self.v(c), self.v(d));
        self.tri.extend([i, j, k, i, k, l]);
    }
    fn suelo(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, z: f64) -> &mut Self {
        self.cuadro([x0, y0, z], [x1, y0, z], [x1, y1, z], [x0, y1, z]);
        self
    }
    /// Una pared sin grosor en x = `x`, de y0 a y1 y de z0 a z1.
    fn pared_x(&mut self, x: f64, y0: f64, y1: f64, z0: f64, z1: f64) -> &mut Self {
        self.cuadro([x, y0, z0], [x, y1, z0], [x, y1, z1], [x, y0, z1]);
        self
    }
    fn caja(&mut self, x0: f64, y0: f64, z0: f64, x1: f64, y1: f64, z1: f64) -> &mut Self {
        self.suelo(x0, y0, x1, y1, z0);
        self.suelo(x0, y0, x1, y1, z1);
        self.pared_x(x0, y0, y1, z0, z1);
        self.pared_x(x1, y0, y1, z0, z1);
        self.cuadro([x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]);
        self.cuadro([x0, y1, z0], [x1, y1, z0], [x1, y1, z1], [x0, y1, z1]);
        self
    }
    fn sopa(&self) -> SopaEnArrays {
        SopaEnArrays {
            xyz: self.xyz.clone(),
            tri: self.tri.clone(),
            elem: None,
        }
    }
    fn rejilla(&self) -> RejillaDeChoques<SopaEnArrays> {
        RejillaDeChoques::construir(self.sopa(), 1.0)
    }
}

fn reglas() -> Reglas {
    Reglas {
        unidades_por_metro: 1.0,
        ojos: 1.8,
        modo: Modo::Creativo,
        suelo_minimo: f64::NEG_INFINITY,
    }
}

/// `segundos` con los mismos mandos, a 60 fotogramas por segundo (o al `dt`
/// dado).
fn andar_con(
    c: Cuerpo,
    m: Mandos,
    segundos: f64,
    mundo: &dyn Mundo,
    r: &Reglas,
    dt: f64,
) -> Cuerpo {
    let mut x = c;
    let mut t = 0.0;
    while t < segundos - 1e-9 {
        x = paso(&x, &m, dt, r, Some(mundo));
        t += dt;
    }
    x
}

fn andar(c: Cuerpo, m: Mandos, segundos: f64, mundo: &dyn Mundo) -> Cuerpo {
    andar_con(c, m, segundos, mundo, &reglas(), 1.0 / 60.0)
}

fn delante() -> Mandos {
    Mandos {
        avance: 1.0,
        ..Default::default()
    }
}

fn quieto_en(x: f64, y: f64, pies: f64) -> Cuerpo {
    Cuerpo {
        x,
        y,
        pies,
        en_suelo: true,
        ..Default::default()
    }
}

fn quieto() -> Cuerpo {
    quieto_en(0.0, 0.0, 0.0)
}

fn cerca(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn en_llano_se_anda_a_3_m_por_segundo_y_corriendo_a_4_5() {
    let r = Sopa::default()
        .suelo(-50.0, -50.0, 50.0, 50.0, 0.0)
        .rejilla();
    let a = andar(quieto(), delante(), 1.0, &r);
    assert!(
        cerca(a.x, ANDAR, 0.05) && cerca(a.pies, 0.0, 1e-6) && a.en_suelo,
        "{a:?}"
    );
    let c = andar(
        quieto(),
        Mandos {
            correr: true,
            ..delante()
        },
        1.0,
        &r,
    );
    assert!(cerca(c.x, ANDAR * CORRER, 0.08), "{c:?}");
    // De lado: a la derecha (mirando a +X, la derecha es -Y).
    let l = andar(
        quieto(),
        Mandos {
            lado: 1.0,
            ..Default::default()
        },
        1.0,
        &r,
    );
    assert!(cerca(l.y, -ANDAR, 0.05), "{l:?}");
}

#[test]
fn en_milimetros_se_anda_lo_mismo() {
    let r = Sopa::default()
        .suelo(-50000.0, -50000.0, 50000.0, 50000.0, 0.0)
        .rejilla();
    let reg = Reglas {
        unidades_por_metro: 1000.0,
        ..reglas()
    };
    let a = andar_con(quieto(), delante(), 1.0, &r, &reg, 1.0 / 60.0);
    assert!(cerca(a.x, ANDAR * 1000.0, 50.0), "{a:?}");
    assert!(cerca(ojo(&a, &reg)[2], 1800.0, 1e-6));
}

#[test]
fn se_cae_hasta_el_suelo_y_no_lo_atraviesa() {
    let r = Sopa::default()
        .suelo(-50.0, -50.0, 50.0, 50.0, 0.0)
        .suelo(-50.0, -50.0, 50.0, 50.0, -3.0)
        .rejilla();
    let arriba = Cuerpo {
        en_suelo: false,
        ..quieto_en(0.0, 0.0, 10.0)
    };
    let c = andar(arriba, Mandos::default(), 3.0, &r);
    assert!(cerca(c.pies, 0.0, 1e-6) && c.en_suelo, "{c:?}");
    // Aunque cada paso de tiempo sea largo (un equipo que se atasca).
    let mas_arriba = Cuerpo {
        en_suelo: false,
        ..quieto_en(0.0, 0.0, 40.0)
    };
    let d = andar_con(mas_arriba, Mandos::default(), 5.0, &r, &reglas(), 0.1);
    assert!(cerca(d.pies, 0.0, 1e-6), "{d:?}");
}

#[test]
fn sin_nada_debajo_se_queda_en_el_terreno_del_modelo() {
    let r = Sopa::default().suelo(0.0, 0.0, 1.0, 1.0, 5.0).rejilla();
    let reg = Reglas {
        suelo_minimo: -1.0,
        ..reglas()
    };
    let c0 = Cuerpo {
        en_suelo: false,
        ..quieto_en(20.0, 0.0, 3.0)
    };
    let c = andar_con(c0, Mandos::default(), 3.0, &r, &reg, 1.0 / 60.0);
    assert!(cerca(c.pies, -1.0, 1e-6), "{c:?}");
}

#[test]
fn sube_una_escalera_de_peldanos_de_18_cm() {
    let mut s = Sopa::default();
    s.suelo(-50.0, -50.0, 50.0, 50.0, 0.0);
    for i in 0..10 {
        let i = i as f64;
        s.caja(
            2.0 + i * 0.28,
            -1.0,
            0.0,
            2.0 + (i + 1.0) * 0.28,
            1.0,
            0.18 * (i + 1.0),
        );
    }
    s.suelo(4.8, -1.0, 10.0, 1.0, 1.8);
    let c = andar(quieto(), delante(), 2.0, &s.rejilla());
    assert!(cerca(c.pies, 1.8, 1e-6) && c.x > 5.0, "{c:?}");
}

#[test]
fn un_escalon_de_30_cm_se_sube_y_uno_de_50_no() {
    let bajo = Sopa::default()
        .suelo(-50.0, -50.0, 50.0, 50.0, 0.0)
        .caja(2.0, -5.0, 0.0, 6.0, 5.0, 0.3)
        .rejilla();
    let a = andar(quieto(), delante(), 1.3, &bajo);
    assert!(cerca(a.pies, 0.3, 1e-6) && a.x > 3.0, "{a:?}");
    let alto = Sopa::default()
        .suelo(-50.0, -50.0, 50.0, 50.0, 0.0)
        .caja(2.0, -5.0, 0.0, 6.0, 5.0, 0.5)
        .rejilla();
    let b = andar(quieto(), delante(), 3.0, &alto);
    assert!(cerca(b.pies, 0.0, 1e-6), "{b:?}");
    // Se para delante: el borde del escalon toca la esfera de mas abajo.
    assert!(b.x < 2.0 - RADIO * 0.8, "x={}", b.x);
}

#[test]
fn una_pared_fina_no_se_atraviesa_ni_corriendo_ni_volando_rapido() {
    let r = Sopa::default()
        .suelo(-50.0, -50.0, 50.0, 50.0, 0.0)
        .pared_x(2.0, -10.0, 10.0, 0.0, 3.0)
        .rejilla();
    let corriendo = Mandos {
        correr: true,
        ..delante()
    };
    let a = andar(quieto(), corriendo, 5.0, &r);
    assert!(
        a.x < 2.0 - RADIO * 0.95 && a.x > 2.0 - RADIO * 1.1,
        "x={}",
        a.x
    );
    // Volando deprisa, con pasos de tiempo largos.
    let v0 = Cuerpo {
        volando: true,
        en_suelo: false,
        ..quieto_en(0.0, 0.0, 0.5)
    };
    let v = andar_con(v0, corriendo, 5.0, &r, &reglas(), 0.1);
    assert!(v.x < 2.0, "x={}", v.x);
    // Desde el otro lado, tampoco.
    let o0 = Cuerpo {
        rumbo: PI,
        ..quieto_en(4.0, 0.0, 0.0)
    };
    let o = andar(o0, corriendo, 5.0, &r);
    assert!(o.x > 2.0 + RADIO * 0.95, "x={}", o.x);
}

#[test]
fn contra_una_pared_en_diagonal_se_resbala_por_ella() {
    let r = Sopa::default()
        .suelo(-50.0, -50.0, 50.0, 50.0, 0.0)
        .pared_x(1.0, -20.0, 20.0, 0.0, 3.0)
        .rejilla();
    let c0 = Cuerpo {
        rumbo: PI / 4.0,
        ..quieto()
    };
    let c = andar(c0, delante(), 3.0, &r);
    assert!(c.x < 1.0 - RADIO * 0.95, "{c:?}");
    assert!(c.y > 2.0, "sigue de lado: y={}", c.y);
}

#[test]
fn una_columna_fina_para_aunque_se_vaya_justo_al_lado_de_su_eje() {
    let r = Sopa::default()
        .suelo(-50.0, -50.0, 50.0, 50.0, 0.0)
        .caja(2.0, 0.15, 0.0, 2.1, 0.25, 3.0)
        .rejilla();
    let c = andar(quieto(), delante(), 4.0, &r);
    // O la rodea (resbalando) o se para; nunca acaba con la columna dentro.
    let dx = (2.0 - c.x).max(0.0).max(c.x - 2.1);
    let dy = (0.15 - c.y).max(0.0).max(c.y - 0.25);
    assert!(dx.hypot(dy) >= RADIO * 0.95, "dentro de la columna: {c:?}");
}

#[test]
fn volando_no_se_sube_por_una_losa_ni_se_baja_por_otra_y_al_llegar_abajo_se_anda() {
    let r = Sopa::default()
        .suelo(-50.0, -50.0, 50.0, 50.0, 0.0)
        .suelo(-50.0, -50.0, 50.0, 50.0, 3.0)
        .rejilla();
    let v0 = Cuerpo {
        volando: true,
        ..quieto_en(0.0, 0.0, 0.5)
    };
    let sube = Mandos {
        subir: true,
        correr: true,
        ..Default::default()
    };
    let arriba = andar_con(v0, sube, 3.0, &r, &reglas(), 0.1);
    assert!(
        arriba.pies + reglas().alto() <= 3.0 + 1e-6,
        "la cabeza bajo el techo: {arriba:?}"
    );
    assert!(arriba.pies > 1.0);
    let baja = Mandos {
        bajar: true,
        ..Default::default()
    };
    let abajo = andar(arriba, baja, 3.0, &r);
    assert!(cerca(abajo.pies, 0.0, 1e-6), "{abajo:?}");
    assert!(!abajo.volando, "aterriza");
}

#[test]
fn no_se_sube_a_un_peldano_si_no_cabe_la_cabeza() {
    let r = Sopa::default()
        .suelo(-50.0, -50.0, 50.0, 50.0, 0.0)
        .caja(2.0, -5.0, 0.0, 6.0, 5.0, 0.3)
        .suelo(1.5, -5.0, 6.0, 5.0, 2.1)
        .rejilla();
    let c = andar(quieto(), delante(), 3.0, &r);
    assert!(cerca(c.pies, 0.0, 1e-6) && c.x < 2.0, "{c:?}");
}

#[test]
fn se_salta_y_se_vuelve_al_suelo() {
    let r = Sopa::default()
        .suelo(-50.0, -50.0, 50.0, 50.0, 0.0)
        .rejilla();
    let salta = Mandos {
        subir: true,
        ..Default::default()
    };
    let c = paso(&quieto(), &salta, 1.0 / 60.0, &reglas(), Some(&r));
    assert!(c.vz > 0.0 && c.pies > 0.0, "{c:?}");
    let d = andar(c, Mandos::default(), 2.0, &r);
    assert!(cerca(d.pies, 0.0, 1e-6), "{d:?}");
}

#[test]
fn el_fantasma_lo_atraviesa_todo_y_va_hacia_donde_mira() {
    let r = Sopa::default()
        .suelo(-50.0, -50.0, 50.0, 50.0, 0.0)
        .pared_x(2.0, -10.0, 10.0, 0.0, 3.0)
        .rejilla();
    let reg = Reglas {
        modo: Modo::Fantasma,
        ..reglas()
    };
    let a = andar_con(
        quieto_en(0.0, 0.0, 1.0),
        delante(),
        2.0,
        &r,
        &reg,
        1.0 / 60.0,
    );
    assert!(
        cerca(a.x, 2.0 * VOLAR, 0.2) && cerca(a.pies, 1.0, 1e-9),
        "{a:?}"
    );
    // Mirando abajo, baja (y atraviesa el suelo).
    let b0 = Cuerpo {
        cabeceo: -PI / 2.0 * 0.9,
        ..quieto_en(0.0, 0.0, 1.0)
    };
    let b = andar_con(b0, delante(), 2.0, &r, &reg, 1.0 / 60.0);
    assert!(b.pies < -2.0, "{b:?}");
}

#[test]
fn al_pasar_de_fantasma_a_creativo_dentro_de_una_pared_sale_de_ella() {
    let r = Sopa::default()
        .suelo(-50.0, -50.0, 50.0, 50.0, 0.0)
        .caja(2.0, -5.0, 0.0, 2.3, 5.0, 3.0)
        .rejilla();
    let c0 = con_modo(&quieto_en(2.05, 0.0, 0.0), Modo::Creativo);
    let poco = Mandos {
        avance: 0.01,
        ..Default::default()
    };
    let c = paso(&c0, &poco, 1.0 / 60.0, &reglas(), Some(&r));
    // Por un lado o por el otro, pero fuera y a un radio.
    assert!(
        c.x <= 2.0 - RADIO * 0.95 || c.x >= 2.3 + RADIO * 0.95,
        "x={}",
        c.x
    );
}

/// Un modelo de muchas piezas al azar (en vez del Revit de las pruebas de
/// Android): plantas, muros y pilares.
fn modelo_al_azar() -> Sopa {
    let mut s = Sopa::default();
    let mut semilla: u64 = 7;
    let mut azar = move || {
        semilla ^= semilla << 13;
        semilla ^= semilla >> 7;
        semilla ^= semilla << 17;
        (semilla % 1_000_000) as f64 / 1_000_000.0
    };
    for planta in 0..4 {
        let z = planta as f64 * 3.0;
        s.suelo(0.0, 0.0, 40.0, 30.0, z);
        for _ in 0..60 {
            let (x, y) = (azar() * 38.0, azar() * 28.0);
            let (w, d) = (0.2 + azar() * 3.0, 0.2 + azar() * 3.0);
            s.caja(x, y, z, x + w, y + d, z + 0.5 + azar() * 2.5);
        }
    }
    s
}

#[test]
fn la_rejilla_da_lo_mismo_que_mirarlo_todo() {
    let s = modelo_al_azar();
    let fina = RejillaDeChoques::construir(s.sopa(), 0.5);
    let todo = RejillaDeChoques::construir_con(s.sopa(), 1e9, 1, |_| true);
    let mut semilla: u64 = 99;
    let mut azar = move || {
        semilla ^= semilla << 13;
        semilla ^= semilla >> 7;
        semilla ^= semilla << 17;
        (semilla % 1_000_000) as f64 / 1_000_000.0
    };
    let mut tocados = 0;
    for _ in 0..400 {
        let (x, y, z) = (azar() * 40.0, azar() * 30.0, azar() * 12.0);
        let (a, b) = (fina.suelo(x, y, z), todo.suelo(x, y, z));
        assert_eq!(a.is_none(), b.is_none());
        if let (Some(a), Some(b)) = (a, b) {
            assert!(cerca(a, b, 1e-9));
            tocados += 1;
        }
        let (t1, t2) = (fina.techo(x, y, z), todo.techo(x, y, z));
        assert_eq!(t1.is_none(), t2.is_none());
        if let (Some(a), Some(b)) = (t1, t2) {
            assert!(cerca(a, b, 1e-9));
        }
    }
    assert!(tocados > 20, "el modelo tiene suelos: {tocados}");
    assert!(fina.celda() < todo.celda());
}

#[test]
fn el_filtro_deja_fuera_lo_escondido_y_lo_cortado() {
    let mut r = Sopa::default()
        .suelo(-5.0, -5.0, 5.0, 5.0, 0.0)
        .suelo(-5.0, -5.0, 5.0, 5.0, 3.0)
        .rejilla();
    assert_eq!(r.suelo(0.0, 0.0, 10.0), Some(3.0));
    // La caja de seccion corta a 2 m: la losa de arriba no se pisa.
    r.filtro = Some(Box::new(|_, _, _, _, z| z <= 2.0));
    assert_eq!(r.suelo(0.0, 0.0, 10.0), Some(0.0));
    assert_eq!(r.techo(0.0, 0.0, 1.0), None);
    r.filtro = None;
    assert!(r.techo(0.0, 0.0, 1.0).is_some());
}

#[test]
fn los_elementos_que_se_atraviesan_no_entran_en_la_rejilla() {
    let s = Sopa::default()
        .suelo(-5.0, -5.0, 5.0, 5.0, 0.0)
        .suelo(-5.0, -5.0, 5.0, 5.0, 3.0)
        .sopa();
    // Los dos triangulos de la losa de arriba son de la puerta (elemento 1).
    let sopa = SopaEnArrays {
        elem: Some(vec![0, 0, 1, 1]),
        ..s
    };
    let r = RejillaDeChoques::construir_con(sopa, 1.0, 256, |e| e != 1);
    assert_eq!(r.triangulos(), 2);
    assert_eq!(r.suelo(0.0, 0.0, 10.0), Some(0.0));
}

#[test]
fn empieza_bajo_el_centro_de_la_vista_en_su_suelo_y_mirando_como_la_orbita() {
    let r = Sopa::default()
        .suelo(-10.0, -10.0, 10.0, 10.0, 0.0)
        .suelo(-10.0, -10.0, 10.0, 10.0, 3.0)
        .suelo(-10.0, -10.0, 10.0, 10.0, 6.0)
        .rejilla();
    let caja = [-10.0, -10.0, 0.0, 10.0, 10.0, 6.0];
    // La orbita con rumbo 0 mira hacia -X.
    let c = empezar([1.0, 2.0, 3.5], 0.0, caja, None, Some(&r), &reglas(), &[]);
    assert!(cerca(c.pies, 3.0, 1e-9) && cerca(c.x, 1.0, 1e-9));
    assert!(cerca(c.rumbo.cos(), -1.0, 1e-9));
    // Con corte a 2 m, en la planta baja.
    let corte = [-10.0, -10.0, 0.0, 10.0, 10.0, 2.0];
    let d = empezar(
        [1.0, 2.0, 3.5],
        0.0,
        caja,
        Some(corte),
        Some(&r),
        &reglas(),
        &[],
    );
    assert!(cerca(d.pies, 0.0, 1e-9));
    // Sin rejilla, el nivel por debajo o lo mas bajo.
    let e = empezar(
        [0.0, 0.0, 4.0],
        0.0,
        caja,
        None,
        None,
        &reglas(),
        &[0.0, 3.0, 6.0],
    );
    assert!(cerca(e.pies, 3.0, 1e-9));
    let f = empezar([0.0, 0.0, 4.0], 0.0, caja, None, None, &reglas(), &[]);
    assert!(cerca(f.pies, 0.0, 1e-9));
}

#[test]
fn mirar_no_pasa_de_89_grados_arriba_ni_abajo() {
    let c = mirar(&quieto(), 0.3, 10.0);
    assert!(cerca(c.cabeceo, CABECEO_MAX, 1e-12) && cerca(c.rumbo, 0.3, 1e-12));
    assert!(cerca(mirar(&c, 0.0, -20.0).cabeceo, -CABECEO_MAX, 1e-12));
}

#[test]
fn la_altura_de_los_ojos_va_de_1_5_a_2_m_de_5_en_5_cm() {
    use altura_de_ojos::*;
    assert_eq!(POR_DEFECTO, 1.7);
    assert!(cerca(ajustar(1.2), 1.5, 1e-12));
    assert!(cerca(ajustar(2.4), 2.0, 1e-12));
    assert!(cerca(ajustar(1.79), 1.8, 1e-12));
    assert!(cerca(mas(1.8), 1.85, 1e-12));
    assert!(cerca(mas(2.0), 2.0, 1e-12));
    assert!(cerca(menos(1.5), 1.5, 1e-12));
    assert_eq!(ajustar(f64::NAN), 1.7);
    assert!(RAPIDAS.contains(&DESTACADA));
}

#[test]
fn dos_toques_seguidos_y_no_tres() {
    let mut d = DobleToque::nuevo(300);
    assert!(!d.toca(1000));
    assert!(d.toca(1200));
    assert!(!d.toca(1300));
    assert!(!d.toca(2000));
}

#[test]
fn las_unidades_del_modelo() {
    let caja = [0.0, 0.0, 0.0, 30.0, 20.0, 12.0];
    assert_eq!(unidades_por_metro(1.0, caja), 1.0);
    assert!(cerca(unidades_por_metro(0.3048, caja), 1.0 / 0.3048, 1e-5));
    assert_eq!(unidades_por_metro(0.0, caja), 1.0);
    assert_eq!(
        unidades_por_metro(0.0, [0.0, 0.0, 0.0, 30000.0, 20000.0, 12000.0]),
        1000.0
    );
    assert!(atraviesa("IfcSpace"));
    assert!(atraviesa("IfcDoorStandardCase"));
    assert!(!atraviesa("IfcWall"));
    assert_eq!(Modo::Fantasma.otro(), Modo::Creativo);
}

#[test]
fn la_camara_del_paseo_pone_lo_de_delante_en_el_centro_y_recorta_cerca() {
    let cam = CamaraDePaseo {
        ojo: [0.0, 0.0, 1.8],
        rumbo: 0.0,
        cabeceo: 0.0,
        cerca: 0.05,
        lejos: 500.0,
        campo: CamaraDePaseo::FOV,
    };
    let m = cam.matriz(1080, 2000);
    // Por filas, como la orbita del visor: p * M.
    let clip = |p: [f64; 3]| {
        let v = [p[0], p[1], p[2], 1.0];
        let r: Vec<f64> = (0..4)
            .map(|j| (0..4).map(|i| v[i] * m[i][j] as f64).sum())
            .collect();
        [r[0] / r[3], r[1] / r[3], r[2] / r[3], r[3]]
    };
    let a = clip([10.0, 0.0, 1.8]);
    assert!(cerca(a[0], 0.0, 1e-6) && cerca(a[1], 0.0, 1e-6));
    assert!((0.0..=1.0).contains(&a[2]), "{a:?}");
    // A 10 cm de una pared aun se ve.
    assert!((0.0..=1.0).contains(&clip([0.1, 0.0, 1.8])[2]));
    // Mas cerca que el plano cercano, no.
    assert!(clip([0.01, 0.0, 1.8])[2] < 0.0);
    // Lo de la derecha (-Y mirando a +X), a la derecha; lo de arriba, arriba.
    assert!(clip([10.0, -1.0, 1.8])[0] > 0.0);
    assert!(clip([10.0, 0.0, 3.0])[1] > 0.0);
    assert!(cerca(CamaraDePaseo::FOV.to_degrees(), 60.0, 1e-9));
    assert!(cerca(cam.ejes().2[0], 1.0, 1e-12));
}

#[test]
fn la_camara_del_cuerpo_va_en_los_ojos_y_ve_todo_el_modelo() {
    let reg = reglas();
    let c = quieto_en(3.0, 4.0, 1.0);
    let cam = camara(&c, &reg, [0.0, 0.0, 0.0], 50.0);
    assert_eq!(cam.ojo, [3.0, 4.0, 2.8]);
    // El plano lejano pasa del modelo entero visto desde el ojo.
    assert!(cam.lejos > 50.0 + 3.0_f64.hypot(4.0) && cerca(cam.cerca, 0.05, 1e-9));
}

// ---- Como en un juego de bloques (Android 878b8546 y 1dfc436e): correr,
// agacharse, los bordes, las escaleras y empezar de pie. ----

fn con(c: Cuerpo, f: impl FnOnce(&mut Cuerpo)) -> Cuerpo {
    let mut c = c;
    f(&mut c);
    c
}

#[test]
fn corriendo_se_va_vez_y_media_mas_deprisa_y_agachado_a_un_tercio() {
    let r = Sopa::default()
        .suelo(-50.0, -50.0, 50.0, 50.0, 0.0)
        .rejilla();
    let correr = Mandos {
        correr: true,
        ..delante()
    };
    assert!(cerca(
        andar(quieto(), correr, 1.0, &r).x,
        ANDAR * CORRER,
        1e-6
    ));
    let agachar = Mandos {
        agachar: true,
        ..delante()
    };
    let a = andar(quieto(), agachar, 1.0, &r);
    assert!(cerca(a.x, ANDAR * SIGILO, 1e-6) && a.agachado, "{a:?}");
    // Agachado no se corre aunque se pida.
    let ambos = Mandos {
        agachar: true,
        correr: true,
        ..delante()
    };
    assert!(cerca(
        andar(quieto(), ambos, 1.0, &r).x,
        ANDAR * SIGILO,
        1e-6
    ));
    // El fantasma tambien corre.
    let f = Reglas {
        modo: Modo::Fantasma,
        ..reglas()
    };
    let x = andar_con(quieto_en(0.0, 0.0, 5.0), correr, 1.0, &r, &f, 1.0 / 60.0);
    assert!(cerca(x.x, VOLAR * CORRER, 1e-6), "{x:?}");
}

#[test]
fn agachado_los_ojos_bajan_se_pasa_por_debajo_de_lo_bajo_y_no_se_levanta_donde_no_cabe() {
    // De x = 2 a 5 el techo esta a 1,60: de pie (1,90 de alto) no se cabe.
    let r = Sopa::default()
        .suelo(-50.0, -50.0, 50.0, 50.0, 0.0)
        .suelo(2.0, -5.0, 5.0, 5.0, 1.6)
        .rejilla();
    let de_pie = andar(quieto(), delante(), 3.0, &r);
    assert!(de_pie.x < 2.4, "de pie no entra: {de_pie:?}");
    let agachar = Mandos {
        agachar: true,
        ..delante()
    };
    let a = andar(quieto(), agachar, 4.0, &r);
    assert!(a.x > 3.0 && a.x < 4.5, "agachado entra: {a:?}");
    assert!(cerca(ojo(&a, &reglas())[2] - a.pies, 1.8 - AGACHADO, 1e-9));
    // Debajo, al soltar sigue agachado (no cabe la cabeza)...
    let debajo = paso(&a, &Mandos::default(), 1.0 / 60.0, &reglas(), Some(&r));
    assert!(debajo.agachado);
    // ...y al salir por el otro lado se levanta solo.
    let fuera = andar(debajo, delante(), 8.0, &r);
    assert!(fuera.x > 5.5 && !fuera.agachado, "{fuera:?}");
    assert!(cerca(ojo(&fuera, &reglas())[2] - fuera.pies, 1.8, 1e-9));
}

#[test]
fn agachado_no_se_cae_del_borde_de_una_losa_y_de_pie_si() {
    let r = Sopa::default()
        .suelo(-50.0, -50.0, 50.0, 50.0, 0.0)
        .suelo(-5.0, -5.0, 2.0, 5.0, 3.0)
        .rejilla();
    let arriba = quieto_en(0.0, 0.0, 3.0);
    let agachar = Mandos {
        agachar: true,
        ..delante()
    };
    let a = andar(arriba, agachar, 6.0, &r);
    assert!(cerca(a.pies, 3.0, 1e-6), "{a:?}");
    assert!(
        a.x > 1.9 && a.x < 2.0 + PIE + 0.01,
        "se queda en el borde: {a:?}"
    );
    // En diagonal resbala a lo largo del borde, sin caerse.
    let d = andar(con(arriba, |c| c.rumbo = PI / 4.0), agachar, 4.0, &r);
    assert!(cerca(d.pies, 3.0, 1e-6) && d.y > 1.5, "{d:?}");
    // Caso negativo: de pie se cae.
    let p = andar(arriba, delante(), 3.0, &r);
    assert!(cerca(p.pies, 0.0, 1e-6) && p.x > 2.5, "{p:?}");
    // Un peldano de 18 cm hacia abajo no es un borde: agachado se baja.
    let e = Sopa::default()
        .suelo(-50.0, -50.0, 50.0, 50.0, 0.0)
        .caja(-5.0, -5.0, 0.0, 2.0, 5.0, 0.18)
        .rejilla();
    let b = andar(quieto_en(0.0, 0.0, 0.18), agachar, 4.0, &e);
    assert!(cerca(b.pies, 0.0, 1e-6) && b.x > 2.5, "{b:?}");
}

#[test]
fn una_escalera_se_baja_pegado_a_los_peldanos_sin_quedarse_en_el_aire() {
    let mut s = Sopa::default();
    s.suelo(-50.0, -50.0, 50.0, 50.0, 0.0);
    for i in 0..10 {
        let i = i as f64;
        s.caja(
            2.0 + i * 0.28,
            -1.0,
            0.0,
            2.0 + (i + 1.0) * 0.28,
            1.0,
            0.18 * (i + 1.0),
        );
    }
    s.caja(4.8, -1.0, 0.0, 10.0, 1.0, 1.8);
    let r = s.rejilla();
    let empieza = con(quieto_en(6.0, 0.0, 1.8), |c| c.rumbo = PI);
    let (mut c, mut en_el_aire, mut bajada) = (empieza, 0, 0.0f64);
    for _ in 0..180 {
        let n = paso(&c, &delante(), 1.0 / 60.0, &reglas(), Some(&r));
        en_el_aire += usize::from(!n.en_suelo);
        bajada = bajada.max(c.pies - n.pies);
        c = n;
    }
    assert!(cerca(c.pies, 0.0, 1e-6) && c.x < 2.0, "{c:?}");
    assert_eq!(en_el_aire, 0, "ni un fotograma en el aire");
    assert!(cerca(bajada, 0.18, 1e-6), "de peldano en peldano: {bajada}");
    // Con el ojo suavizado, la camara no salta mas de 6 cm por fotograma.
    let mut o = juego::OjoSuave::default();
    let mut c = empieza;
    let mut antes = o.seguir(ojo(&c, &reglas())[2], true, 0.0, 0.6);
    let mut salto = 0.0f64;
    for _ in 0..180 {
        let n = paso(&c, &delante(), 1.0 / 60.0, &reglas(), Some(&r));
        let v = o.seguir(
            ojo(&n, &reglas())[2],
            c.en_suelo && n.en_suelo,
            1.0 / 60.0,
            0.6,
        );
        salto = salto.max((v - antes).abs());
        antes = v;
        c = n;
    }
    assert!(salto < 0.06, "salto={salto}");
}

#[test]
fn el_terreno_del_modelo_no_levanta_sobre_un_suelo_de_verdad_que_queda_por_debajo() {
    let r = Sopa::default()
        .suelo(-50.0, -50.0, 0.0, 50.0, 0.0)
        .suelo(-50.0, -50.0, 50.0, 50.0, -3.0)
        .rejilla();
    let reg = Reglas {
        suelo_minimo: -2.2,
        ..reglas()
    };
    let c = andar_con(
        quieto_en(-2.0, 0.0, 0.0),
        delante(),
        3.0,
        &r,
        &reg,
        1.0 / 60.0,
    );
    assert!(c.x > 1.0 && cerca(c.pies, -3.0, 1e-6), "{c:?}");
    // Un punto suelto a cientos de metros por debajo no es un suelo: ahi
    // si para el terreno.
    let lejos = Sopa::default()
        .suelo(-50.0, -50.0, 0.0, 50.0, 0.0)
        .suelo(-50.0, -50.0, 50.0, 50.0, -400.0)
        .rejilla();
    let e = andar_con(
        quieto_en(-2.0, 0.0, 0.0),
        delante(),
        4.0,
        &lejos,
        &reg,
        1.0 / 60.0,
    );
    assert!(cerca(e.pies, -2.2, 1e-6), "{e:?}");
}

#[test]
fn no_se_empieza_bajo_la_losa_de_arriba_ni_en_un_falso_techo_ni_en_una_mesa() {
    let r = Sopa::default()
        .suelo(-10.0, -10.0, 10.0, 10.0, 0.0)
        .caja(-10.0, -10.0, 2.58, 10.0, 10.0, 2.60)
        .caja(-10.0, -10.0, 2.80, 10.0, 10.0, 3.10)
        .suelo(-10.0, -10.0, 10.0, 10.0, 6.0)
        .rejilla();
    let caja = [-10.0f32, -10.0, 0.0, 10.0, 10.0, 6.0];
    let c = empezar([1.0, 2.0, 1.5], 0.0, caja, None, Some(&r), &reglas(), &[]);
    assert!(cerca(c.pies, 0.0, 1e-9), "{c:?}");
    assert!(cerca(ojo(&c, &reglas())[2], 1.8, 1e-9));
    let arriba = empezar([1.0, 2.0, 4.0], 0.0, caja, None, Some(&r), &reglas(), &[]);
    assert!(cerca(arriba.pies, 3.10, 1e-6), "{arriba:?}");
    // Una mesa (el elemento 1) bajo el centro: se empieza al lado, en el suelo.
    let mut s = Sopa::default();
    let mut elem = Vec::new();
    s.suelo(-10.0, -10.0, 10.0, 10.0, 0.0);
    s.suelo(-10.0, -10.0, 10.0, 10.0, 3.0);
    elem.extend([0, 0, 0, 0]);
    s.suelo(-0.6, -0.4, 0.6, 0.4, 0.75);
    s.suelo(-0.6, -0.4, 0.6, 0.4, 0.72);
    elem.extend([1, 1, 1, 1]);
    let sopa = SopaEnArrays {
        elem: Some(elem),
        ..s.sopa()
    };
    let rejilla = RejillaDeChoques::construir(sopa, 1.0);
    let tipos = ["IfcSlab", "IfcFurniture"];
    // Sin saber que es cada cosa: encima de la mesa.
    let a = empezar(
        [0.0, 0.0, 1.0],
        0.0,
        caja,
        None,
        Some(&rejilla),
        &reglas(),
        &[],
    );
    assert!(cerca(a.pies, 0.75, 1e-6), "{a:?}");
    let firme = |e: u32| es_suelo(tipos[e as usize]);
    let m = ConFirmes {
        rejilla: &rejilla,
        firme: &firme,
    };
    let d = empezar([0.0, 0.0, 1.0], 0.0, caja, None, Some(&m), &reglas(), &[]);
    assert!(cerca(d.pies, 0.0, 1e-9), "{d:?}");
    let lejos = d.x.hypot(d.y);
    assert!(
        (0.4..=BUSCAR_SITIO).contains(&lejos),
        "al lado de la mesa: {d:?}"
    );
    // Si todo alrededor es mueble, lo primero en que se cabe: como antes.
    let nada = |_: u32| false;
    let solo_mesa = ConFirmes {
        rejilla: &rejilla,
        firme: &nada,
    };
    let b = empezar(
        [0.0, 0.0, 1.0],
        0.0,
        caja,
        None,
        Some(&solo_mesa),
        &reglas(),
        &[],
    );
    assert!(cerca(b.pies, 0.75, 1e-6), "{b:?}");
}

#[test]
fn lo_que_es_suelo_para_empezar() {
    for t in [
        "IfcSlab",
        "IFCROOF",
        "IfcStairFlight",
        "IfcRamp",
        "IfcCovering",
        "IfcFooting",
        "IfcSite",
        "IfcBuildingElementProxy",
        "",
        "3DFACE",
    ] {
        assert!(es_suelo(t), "{t}");
    }
    for t in [
        "IfcFurniture",
        "IfcFurnishingElement",
        "IfcWallStandardCase",
        "IfcBeam",
        "IfcColumn",
        "IfcRailing",
        "IfcWindow",
    ] {
        assert!(!es_suelo(t), "{t}");
    }
}
