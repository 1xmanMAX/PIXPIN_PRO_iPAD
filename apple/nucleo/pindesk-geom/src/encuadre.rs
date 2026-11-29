//! **El encuadre del dibujo** (Android 0.254, `EncuadreDelDibujo.kt`): la zona
//! donde de verdad esta el dibujo de un plano, sin lo que queda suelto lejos.
//!
//! El aviso del usuario: en algunos DWG la vista general salia en blanco,
//! porque unas pocas rayas o puntos a kilometros (una cota absurda, un objeto
//! olvidado, un bloque copiado fuera) estiraban la caja y el dibujo quedaba
//! diminuto en un rincon. El recorte por percentiles de antes (0,5 % - 99,5 %
//! de los vertices por eje) no bastaba cuando lo lejano pasaba del 0,5 % de
//! los vertices (un bloque entero fuera) o cuando el plano tenia menos de 200.
//!
//! Como se hace, con los puntos del dibujo (extremos de las rayas, cajas de
//! los arcos, posiciones de las letras), muestreados si son muchos
//! ([`paso_de_muestreo`]):
//! 1. Se reparten en una rejilla de [`LADO`] x [`LADO`] sobre su caja y se
//!    juntan las celdas ocupadas vecinas (tambien en diagonal) en grupos.
//! 2. El grupo con mas puntos es el nucleo. Se le van sumando los grupos
//!    **cercanos** (a menos de [`CERCA`] veces el tamano del nucleo, que va
//!    creciendo) y los **de peso** (con al menos [`PESO_QUE_CUENTA`] de los
//!    puntos del nucleo).
//! 3. Lo que queda fuera (poco y lejos) no cuenta. Si se quito algo, se
//!    repite con la caja de lo que queda: la rejilla se afina (un dibujo de
//!    1 km con un punto a 300 km cae al principio en una sola celda).
//! 4. Si nunca se quito nada, la caja es la entera, tal cual: un dibujo
//!    normal se ve como siempre.
//!
//! Es lineal en los puntos (como mucho [`MAX_PUNTOS`] y [`VUELTAS`]
//! pasadas), sin ordenar nada.

/// Las celdas por lado de la rejilla.
pub const LADO: usize = 64;
/// Cuantas veces se afina como mucho (64^6: de sobra para cualquier
/// distancia en `f32`).
pub const VUELTAS: usize = 8;
/// Un grupo lejano con al menos esta parte de los puntos del nucleo es
/// dibujo de verdad, y se queda.
pub const PESO_QUE_CUENTA: f64 = 0.3;
/// «Cercano» es estar a menos de esto por el tamano del nucleo: un rotulo o
/// una leyenda al lado no se quitan.
pub const CERCA: f64 = 2.0;
/// Los puntos que se miran como mucho: si hay mas, se toman salteados.
pub const MAX_PUNTOS: usize = 120_000;
/// El margen alrededor de la zona densa, sobre su lado mayor.
pub const MARGEN: f64 = 0.03;

/// Cada cuantos puntos se toma uno para no pasar de [`MAX_PUNTOS`] con
/// `total` (al menos 1).
pub fn paso_de_muestreo(total: usize) -> usize {
    total.div_ceil(MAX_PUNTOS).max(1)
}

/// La caja `[x0, y0, x1, y1]` de la zona densa de `puntos`, dentro de `caja`
/// (la entera). Si no hay nada lejos que quitar, `caja` tal cual. Sin puntos
/// (o sin ninguno finito), tambien.
pub fn zona_densa(puntos: &[[f64; 2]], caja: [f64; 4]) -> [f64; 4] {
    let mut vivos: Vec<u32> = (0..puntos.len())
        .filter(|&i| puntos[i][0].is_finite() && puntos[i][1].is_finite())
        .map(|i| i as u32)
        .collect();
    if vivos.is_empty() {
        return caja;
    }
    let mut quito_algo = false;
    for _ in 0..VUELTAS {
        // Lo mismo da otra vuelta con lo mismo: sale lo mismo.
        let Some(quedan) = quitar_lo_lejano(puntos, &vivos) else {
            break;
        };
        if quedan.len() == vivos.len() {
            break;
        }
        vivos = quedan;
        quito_algo = true;
    }
    if !quito_algo {
        return caja;
    }
    let [x0, y0, x1, y1] = caja_de(puntos, &vivos);
    // Un margen, y algo de lado si lo que queda es un punto o una raya recta
    // (para que la camara no enloquezca).
    let lado = (x1 - x0).max(y1 - y0);
    let m = if lado > 0.0 {
        lado * MARGEN
    } else {
        ((caja[2] - caja[0]).max(caja[3] - caja[1]) * 1e-6).max(1.0)
    };
    [
        (x0 - m).max(caja[0]),
        (y0 - m).max(caja[1]),
        (x1 + m).min(caja[2]),
        (y1 + m).min(caja[3]),
    ]
}

/// Si `util` es la caja entera `caja` (no habia nada lejos que dejar fuera).
pub fn es_la_entera<T: PartialEq>(util: &[T; 4], caja: &[T; 4]) -> bool {
    util == caja
}

fn caja_de(puntos: &[[f64; 2]], vivos: &[u32]) -> [f64; 4] {
    let mut c = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for &i in vivos {
        let [x, y] = puntos[i as usize];
        c[0] = c[0].min(x);
        c[1] = c[1].min(y);
        c[2] = c[2].max(x);
        c[3] = c[3].max(y);
    }
    c
}

/// Una pasada: los de `vivos` que se quedan, o `None` si no hay rejilla que
/// hacer (todos en el mismo sitio). Si no sobra nada, todos.
fn quitar_lo_lejano(puntos: &[[f64; 2]], vivos: &[u32]) -> Option<Vec<u32>> {
    let [x0, y0, x1, y1] = caja_de(puntos, vivos);
    let (w, h) = (x1 - x0, y1 - y0);
    if !(w > 0.0 || h > 0.0) {
        return None;
    }
    let nx = if w > 0.0 { LADO } else { 1 };
    let ny = if h > 0.0 { LADO } else { 1 };
    let celda = |i: u32| -> usize {
        let [x, y] = puntos[i as usize];
        let cx = if w > 0.0 {
            (((x - x0) / w * nx as f64) as usize).min(nx - 1)
        } else {
            0
        };
        let cy = if h > 0.0 {
            (((y - y0) / h * ny as f64) as usize).min(ny - 1)
        } else {
            0
        };
        cy * nx + cx
    };
    let celdas = nx * ny;
    let mut cuenta = vec![0u32; celdas];
    for &i in vivos {
        cuenta[celda(i)] += 1;
    }

    // Los grupos de celdas ocupadas que se tocan (tambien en diagonal), con
    // sus puntos y su caja real.
    let mut grupo = vec![usize::MAX; celdas];
    let mut pesos: Vec<u64> = Vec::new();
    let mut pila: Vec<usize> = Vec::with_capacity(celdas);
    for c in 0..celdas {
        if cuenta[c] == 0 || grupo[c] != usize::MAX {
            continue;
        }
        let g = pesos.len();
        let mut peso = 0u64;
        pila.push(c);
        grupo[c] = g;
        while let Some(e) = pila.pop() {
            peso += cuenta[e] as u64;
            let (ex, ey) = ((e % nx) as isize, (e / nx) as isize);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (vx, vy) = (ex + dx, ey + dy);
                    if vx < 0 || vy < 0 || vx >= nx as isize || vy >= ny as isize {
                        continue;
                    }
                    let v = vy as usize * nx + vx as usize;
                    if cuenta[v] > 0 && grupo[v] == usize::MAX {
                        grupo[v] = g;
                        pila.push(v);
                    }
                }
            }
        }
        pesos.push(peso);
    }
    let grupos = pesos.len();
    if grupos <= 1 {
        return Some(vivos.to_vec());
    }
    let mut cajas = vec![
        [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY
        ];
        grupos
    ];
    for &i in vivos {
        let b = &mut cajas[grupo[celda(i)]];
        let [x, y] = puntos[i as usize];
        b[0] = b[0].min(x);
        b[1] = b[1].min(y);
        b[2] = b[2].max(x);
        b[3] = b[3].max(y);
    }

    // El nucleo y lo que se le suma: lo cercano (a menos de [`CERCA`] veces
    // su tamano) y lo que pesa.
    let mut nucleo = 0;
    for g in 1..grupos {
        if pesos[g] > pesos[nucleo] {
            nucleo = g;
        }
    }
    let mut dentro = vec![false; grupos];
    dentro[nucleo] = true;
    let mut k0 = cajas[nucleo];
    let minimo_de_peso = pesos[nucleo] as f64 * PESO_QUE_CUENTA;
    let mut cambio = true;
    while cambio {
        cambio = false;
        let tamano = (k0[2] - k0[0])
            .max(k0[3] - k0[1])
            .max(w.max(h) / LADO as f64);
        for g in 0..grupos {
            if dentro[g] {
                continue;
            }
            let b = cajas[g];
            let hueco = (b[0] - k0[2])
                .max(k0[0] - b[2])
                .max(b[1] - k0[3])
                .max(k0[1] - b[3])
                .max(0.0);
            if hueco <= CERCA * tamano || pesos[g] as f64 >= minimo_de_peso {
                dentro[g] = true;
                cambio = true;
                k0 = [
                    k0[0].min(b[0]),
                    k0[1].min(b[1]),
                    k0[2].max(b[2]),
                    k0[3].max(b[3]),
                ];
            }
        }
    }
    Some(
        vivos
            .iter()
            .copied()
            .filter(|&i| dentro[grupo[celda(i)]])
            .collect(),
    )
}

#[cfg(test)]
mod pruebas {
    //! Con dibujos inventados aqui mismo (los de `EncuadreDelDibujoTest` de
    //! Android): una planta densa con unas pocas rayas o puntos muy lejos (se
    //! encuadra la planta), un dibujo normal (la caja entera, exacta) y uno
    //! vacio. Ningun plano de verdad.
    use super::*;

    /// Las rayas de un dibujo, en `f32` como las del plano leido.
    #[derive(Default)]
    struct Rayas(Vec<[f32; 4]>);

    impl Rayas {
        fn raya(&mut self, x0: f32, y0: f32, x1: f32, y1: f32) {
            self.0.push([x0, y0, x1, y1]);
        }
        fn puntos(&self) -> Vec<[f64; 2]> {
            self.0
                .iter()
                .flat_map(|r| [[r[0] as f64, r[1] as f64], [r[2] as f64, r[3] as f64]])
                .collect()
        }
        fn caja(&self) -> [f64; 4] {
            let mut c = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
            for [x, y] in self.puntos() {
                c = [c[0].min(x), c[1].min(y), c[2].max(x), c[3].max(y)];
            }
            c
        }
        fn zona(&self) -> [f64; 4] {
            zona_densa(&self.puntos(), self.caja())
        }
    }

    /// Un generador pequeno y fijo (para no depender de `rand`).
    struct Azar(u64);
    impl Azar {
        fn real(&mut self) -> f32 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            ((self.0 >> 40) as f32) / (1u64 << 24) as f32
        }
    }

    /// Una planta de `ancho` x `alto` con su contorno, una cuadricula de
    /// muros y `extra` rayas cortas al azar.
    #[allow(clippy::too_many_arguments)]
    fn planta(r: &mut Rayas, x0: f32, y0: f32, ancho: f32, alto: f32, extra: usize, semilla: u64) {
        r.raya(x0, y0, x0 + ancho, y0);
        r.raya(x0 + ancho, y0, x0 + ancho, y0 + alto);
        r.raya(x0 + ancho, y0 + alto, x0, y0 + alto);
        r.raya(x0, y0 + alto, x0, y0);
        for k in 1..10 {
            let k = k as f32;
            r.raya(x0 + ancho * k / 10.0, y0, x0 + ancho * k / 10.0, y0 + alto);
            r.raya(x0, y0 + alto * k / 10.0, x0 + ancho, y0 + alto * k / 10.0);
        }
        let mut azar = Azar(semilla.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        for _ in 0..extra {
            let x = x0 + azar.real() * ancho;
            let y = y0 + azar.real() * alto;
            let x1 = (x + azar.real() * 2.0).min(x0 + ancho);
            let y1 = (y + azar.real() * 2.0).min(y0 + alto);
            r.raya(x, y, x1, y1);
        }
    }

    /// Que `u` enmarque la planta de (x0, y0) a (x1, y1): la contiene y
    /// apenas la pasa (el margen).
    fn enmarca(u: [f64; 4], x0: f64, y0: f64, x1: f64, y1: f64) {
        let holgura = (x1 - x0).max(y1 - y0) * 0.1;
        assert!(
            u[0] <= x0 && u[1] <= y0 && u[2] >= x1 && u[3] >= y1,
            "contiene la planta: {u:?}"
        );
        assert!(
            u[0] >= x0 - holgura
                && u[1] >= y0 - holgura
                && u[2] <= x1 + holgura
                && u[3] <= y1 + holgura,
            "y no mucho mas: {u:?}"
        );
    }

    #[test]
    fn una_planta_densa_con_una_raya_lejisimos_se_encuadra_la_planta() {
        let mut r = Rayas::default();
        planta(&mut r, 1000.0, 2000.0, 1500.0, 900.0, 3000, 1);
        r.raya(340_000.0, 5_000.0, 340_010.0, 5_020.0);
        enmarca(r.zona(), 1000.0, 2000.0, 2500.0, 2900.0);
    }

    #[test]
    fn tres_cosas_sueltas_lejos_en_sitios_distintos_tampoco_cuentan() {
        let mut r = Rayas::default();
        planta(&mut r, 0.0, 0.0, 60.0, 40.0, 500, 2);
        r.raya(-90_000.0, -50_000.0, -90_000.0, -50_000.0); // un punto
        r.raya(8_000.0, 120_000.0, 8_100.0, 120_050.0);
        r.raya(250_000.0, 3.0, 250_000.5, 3.5);
        enmarca(r.zona(), 0.0, 0.0, 60.0, 40.0);
    }

    #[test]
    fn un_bloque_entero_lejos_con_mas_del_medio_por_ciento_de_los_puntos_tampoco() {
        // Lo que el recorte por percentiles de antes no quitaba: un 5 % de
        // los puntos, juntos y a 500 km.
        let mut r = Rayas::default();
        planta(&mut r, 0.0, 0.0, 200.0, 100.0, 2000, 3);
        planta(&mut r, 500_000.0, 500_000.0, 3.0, 3.0, 80, 4);
        enmarca(r.zona(), 0.0, 0.0, 200.0, 100.0);
    }

    #[test]
    fn una_raya_desde_el_origen_hasta_el_plano_en_utm_se_queda_con_el_plano() {
        // Una raya con una punta en (0, 0) por error y el plano en UTM.
        let mut r = Rayas::default();
        planta(&mut r, 450_000.0, 4_400_000.0, 800.0, 600.0, 1500, 5);
        r.raya(0.0, 0.0, 450_400.0, 4_400_300.0);
        // En f32 a 4 400 km no hay mas precision que medio metro.
        enmarca(r.zona(), 450_000.0, 4_400_000.0, 450_800.0, 4_400_600.0);
    }

    #[test]
    fn un_dibujo_normal_se_encuadra_con_su_caja_entera() {
        let mut r = Rayas::default();
        planta(&mut r, 0.0, 0.0, 120.0, 80.0, 4000, 6);
        // Un cajetin y una leyenda aparte, pero cerca: son del dibujo.
        planta(&mut r, 130.0, 0.0, 30.0, 20.0, 30, 7);
        r.raya(-10.0, -10.0, 170.0, -10.0);
        r.raya(170.0, -10.0, 170.0, 95.0);
        r.raya(170.0, 95.0, -10.0, 95.0);
        r.raya(-10.0, 95.0, -10.0, -10.0);
        assert_eq!(r.zona(), r.caja());
    }

    #[test]
    fn dos_plantas_iguales_separadas_se_ven_las_dos() {
        let mut r = Rayas::default();
        planta(&mut r, 0.0, 0.0, 50.0, 50.0, 800, 8);
        planta(&mut r, 5_000.0, 0.0, 50.0, 50.0, 800, 9);
        assert_eq!(r.zona(), r.caja());
    }

    #[test]
    fn un_dibujo_vacio_o_de_un_solo_punto_da_su_caja() {
        let c = [-1.0, -2.0, 3.0, 4.0];
        assert_eq!(zona_densa(&[], c), c);
        assert_eq!(zona_densa(&[[1.0, 1.0], [1.0, 1.0]], c), c);
        assert_eq!(zona_densa(&[[f64::NAN, 0.0]], c), c);
        assert!(es_la_entera(&zona_densa(&[], c), &c));
    }

    #[test]
    fn un_plano_grande_va_rapido() {
        let mut r = Rayas::default();
        planta(&mut r, 0.0, 0.0, 5_000.0, 3_000.0, 400_000, 10);
        r.raya(900_000.0, 900_000.0, 900_001.0, 900_001.0);
        let p = r.puntos();
        let t0 = std::time::Instant::now();
        let u = zona_densa(&p, r.caja());
        let ms = t0.elapsed().as_millis();
        enmarca(u, 0.0, 0.0, 5_000.0, 3_000.0);
        assert!(ms < 2_000, "800 000 puntos en {ms} ms");
    }

    #[test]
    fn el_paso_de_muestreo() {
        assert_eq!(paso_de_muestreo(0), 1);
        assert_eq!(paso_de_muestreo(MAX_PUNTOS), 1);
        assert_eq!(paso_de_muestreo(MAX_PUNTOS + 1), 2);
    }
}
