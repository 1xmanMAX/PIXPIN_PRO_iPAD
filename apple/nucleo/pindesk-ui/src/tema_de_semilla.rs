//! **Un tema entero a partir de un color** (Android 0.242,
//! `ui/theme/TemaDeSemilla.kt`, 21-nov-2026): el «¿Qué color de tema
//! quieres?» de Ajustes.
//!
//! Es la receta de Aurora ([`crate::aurora`]) hecha al momento y con el tinte
//! del color elegido en vez del verde azulado fijo. Paletas tonales como las
//! de Material 3, con CIELAB/LCh (la idea de **tono**: la L*, de 0 negro a
//! 100 blanco):
//!
//! 1. De la semilla salen su **tinte** y su **croma** (LCh). El croma se
//!    acota a 54 (mas, chilla) y a 6 por abajo (grafito sigue siendo un gris
//!    con una pizca de azul).
//! 2. Cinco familias: **primario** (el tinte, todo el croma), **secundario**
//!    (0,4 del croma), **terciario** (el tinte girado 60°, 0,6), **neutro**
//!    y **neutro variante**. El error, el exito, el aviso y la informacion
//!    son los de Aurora: dicen lo mismo con cualquier color.
//! 3. Cada color es (tinte, croma, tono): el croma mas alto ≤ el pedido que
//!    **quepa en sRGB con ese tono exacto**, y en los tonos de 88 para arriba
//!    acotado a 26. Como el tono no se toca, el contraste no depende del color
//!    elegido: es la cuenta de las L*, y por eso vale para todos.
//! 4. Los roles, como Aurora: de dia acento 38, contenedor 90, papel 96,5; de
//!    noche acento 80, contenedor 30, papel 10 y la escalera 6 · 10 · 15 · 19
//!    · 24 · 29 · 34.
//! 5. **Negro puro** (solo de noche): papel, superficie, `dim` y `lowest` a
//!    `#000000`, y lo de encima a 4 · 8 · 12 · 17 · 22, para que un panel se
//!    despegue del negro.
//!
//! Determinista: la misma semilla da siempre los mismos colores. Lo guarda en
//! caché [`crate::aurora`], que es quien lo pone.

use crate::aurora::{
    Aurora, COLORES_DIA, COLORES_NOCHE, Colores, ESQUEMA_DIA, ESQUEMA_NOCHE, Esquema,
};

const XN: f64 = 0.95047;
const ZN: f64 = 1.08883;
const EPS: f64 = 216.0 / 24389.0;
const KAPPA: f64 = 24389.0 / 27.0;

fn lineal(v: f64) -> f64 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn gamma(v: f64) -> f64 {
    if v <= 0.003_130_8 {
        12.92 * v
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

/// El (tono, croma, tinte) LCh de `0xRRGGBB`.
pub fn lch(rgb: u32) -> (f64, f64, f64) {
    let c = |s: u32| lineal(f64::from((rgb >> s) & 0xFF) / 255.0);
    let (r, g, b) = (c(16), c(8), c(0));
    let x = 0.412_456_4 * r + 0.357_576_1 * g + 0.180_437_5 * b;
    let y = 0.212_672_9 * r + 0.715_152_2 * g + 0.072_175_0 * b;
    let z = 0.019_333_9 * r + 0.119_192_0 * g + 0.950_304_1 * b;
    let f = |t: f64| {
        if t > EPS {
            t.cbrt()
        } else {
            (KAPPA * t + 16.0) / 116.0
        }
    };
    let (fx, fy, fz) = (f(x / XN), f(y), f(z / ZN));
    let l = 116.0 * fy - 16.0;
    let a = 500.0 * (fx - fy);
    let bb = 200.0 * (fy - fz);
    let mut h = bb.atan2(a).to_degrees();
    if h < 0.0 {
        h += 360.0;
    }
    (l, a.hypot(bb), h)
}

/// El RGB lineal de (tono, croma, tinte), sin recortar.
fn rgb_lineal(l: f64, c: f64, h: f64) -> [f64; 3] {
    let rad = h.to_radians();
    let (a, b) = (c * rad.cos(), c * rad.sin());
    let fy = (l + 16.0) / 116.0;
    let fx = fy + a / 500.0;
    let fz = fy - b / 200.0;
    let fi = |t: f64| {
        let t3 = t * t * t;
        if t3 > EPS {
            t3
        } else {
            (116.0 * t - 16.0) / KAPPA
        }
    };
    let x = XN * fi(fx);
    let y = if l > 8.0 { fy * fy * fy } else { l / KAPPA };
    let z = ZN * fi(fz);
    [
        3.240_454_2 * x - 1.537_138_5 * y - 0.498_531_4 * z,
        -0.969_266_0 * x + 1.876_010_8 * y + 0.041_556_0 * z,
        0.055_643_4 * x - 0.204_025_9 * y + 1.057_225_2 * z,
    ]
}

fn cabe(v: &[f64; 3]) -> bool {
    v.iter().all(|c| (-1e-6..=1.0 + 1e-6).contains(c))
}

/// El color de tono `l`, tinte `h` y el croma mas alto ≤ `c` que quepa en
/// sRGB con ese tono. Busqueda binaria: 24 pasos sobran para 8 bits.
pub fn color(l: f64, c: f64, h: f64) -> u32 {
    let mut rgb = rgb_lineal(l, c, h);
    if !cabe(&rgb) {
        let (mut bajo, mut alto) = (0.0, c);
        for _ in 0..24 {
            let m = (bajo + alto) / 2.0;
            if cabe(&rgb_lineal(l, m, h)) {
                bajo = m;
            } else {
                alto = m;
            }
        }
        rgb = rgb_lineal(l, bajo, h);
    }
    let canal = |v: f64| (gamma(v.clamp(0.0, 1.0)) * 255.0).round().clamp(0.0, 255.0) as u32;
    (canal(rgb[0]) << 16) | (canal(rgb[1]) << 8) | canal(rgb[2])
}

/// Una paleta tonal: un tinte y un croma, y de ahi cualquier tono.
#[derive(Clone, Copy)]
struct Paleta {
    tinte: f64,
    croma: f64,
}

impl Paleta {
    fn tono(self, t: f64) -> u32 {
        self.tono_con(t, f64::MAX)
    }

    fn tono_con(self, t: f64, tope: f64) -> u32 {
        let alto = if t >= 88.0 { 26.0 } else { f64::MAX };
        color(t, self.croma.min(tope).min(alto), self.tinte)
    }
}

struct Familias {
    p: Paleta,
    s: Paleta,
    t: Paleta,
    n: Paleta,
    nv: Paleta,
}

impl Familias {
    fn de(semilla: u32, noche: bool) -> Familias {
        let (_, c, h) = lch(semilla);
        let croma = c.clamp(6.0, 54.0);
        let (fn_, tope_n) = if noche { (0.14, 6.0) } else { (0.1, 4.0) };
        Familias {
            p: Paleta { tinte: h, croma },
            s: Paleta {
                tinte: h,
                croma: croma * 0.4,
            },
            t: Paleta {
                tinte: (h + 60.0) % 360.0,
                croma: croma * 0.6,
            },
            n: Paleta {
                tinte: h,
                croma: (croma * fn_).min(tope_n),
            },
            nv: Paleta {
                tinte: h,
                croma: (croma * 0.3).min(10.0),
            },
        }
    }
}

/// **El esquema de Material entero** de `semilla`: de dia o de noche, y con
/// `negro` (solo de noche) los fondos a `#000000`.
pub fn esquema(semilla: u32, noche: bool, negro: bool) -> Esquema {
    let f = Familias::de(semilla, noche);
    let (p, s, t, n, nv) = (f.p, f.s, f.t, f.n, f.nv);
    if !noche {
        let a = ESQUEMA_DIA;
        return Esquema {
            primary: p.tono(38.0),
            on_primary: 0xFFFFFF,
            primary_container: p.tono(90.0),
            on_primary_container: p.tono(10.0),
            inverse_primary: p.tono(80.0),
            secondary: s.tono(38.0),
            on_secondary: 0xFFFFFF,
            secondary_container: s.tono(90.0),
            on_secondary_container: s.tono(10.0),
            tertiary: t.tono(38.0),
            on_tertiary: 0xFFFFFF,
            tertiary_container: t.tono(90.0),
            on_tertiary_container: t.tono(10.0),
            error: a.error,
            on_error: a.on_error,
            error_container: a.error_container,
            on_error_container: a.on_error_container,
            background: n.tono(96.5),
            on_background: n.tono(12.0),
            surface: n.tono(96.5),
            on_surface: n.tono(12.0),
            surface_variant: nv.tono(88.0),
            on_surface_variant: nv.tono(32.0),
            surface_tint: p.tono(38.0),
            inverse_surface: n.tono(20.0),
            inverse_on_surface: n.tono(95.0),
            outline: nv.tono(47.0),
            outline_variant: nv.tono(78.0),
            scrim: 0x000000,
            surface_bright: n.tono(98.0),
            surface_dim: n.tono(87.0),
            surface_container_lowest: 0xFFFFFF,
            surface_container_low: n.tono(94.0),
            surface_container: n.tono(91.5),
            surface_container_high: n.tono(89.0),
            surface_container_highest: n.tono(86.0),
        };
    }
    let a = ESQUEMA_NOCHE;
    let k = |si: f64, no: f64| if negro { si } else { no };
    let negro_o = |otro: u32| if negro { 0x000000 } else { otro };
    Esquema {
        primary: p.tono(80.0),
        on_primary: p.tono(20.0),
        primary_container: p.tono(30.0),
        on_primary_container: p.tono(90.0),
        inverse_primary: p.tono(38.0),
        secondary: s.tono(80.0),
        on_secondary: s.tono(20.0),
        secondary_container: s.tono(30.0),
        on_secondary_container: s.tono(90.0),
        tertiary: t.tono(80.0),
        on_tertiary: t.tono(20.0),
        tertiary_container: t.tono(30.0),
        on_tertiary_container: t.tono(90.0),
        error: a.error,
        on_error: a.on_error,
        error_container: a.error_container,
        on_error_container: a.on_error_container,
        background: negro_o(n.tono(10.0)),
        on_background: n.tono(92.0),
        surface: negro_o(n.tono(10.0)),
        on_surface: n.tono(92.0),
        surface_variant: nv.tono(k(14.0, 29.0)),
        on_surface_variant: nv.tono(k(78.0, 80.0)),
        surface_tint: p.tono(80.0),
        inverse_surface: n.tono(90.0),
        inverse_on_surface: n.tono(20.0),
        outline: nv.tono(62.0),
        outline_variant: nv.tono(k(28.0, 38.0)),
        scrim: 0x000000,
        surface_bright: n.tono(k(22.0, 34.0)),
        surface_dim: negro_o(n.tono(10.0)),
        surface_container_lowest: negro_o(n.tono(6.0)),
        surface_container_low: n.tono(k(4.0, 15.0)),
        surface_container: n.tono(k(8.0, 19.0)),
        surface_container_high: n.tono(k(12.0, 24.0)),
        surface_container_highest: n.tono(k(17.0, 29.0)),
    }
}

/// **Los colores de PinDesk** que Material no tiene (chat, pildora,
/// visores), con los tonos que tienen en Aurora y el tinte de la semilla.
/// Los estados, el resaltado y el enlace, los de Aurora; el lienzo y el
/// plano, neutros: son el papel del contenido, que no cambia con el tema.
pub fn colores(semilla: u32, noche: bool, negro: bool) -> Colores {
    let f = Familias::de(semilla, noche);
    let (p, s, t, n, nv) = (f.p, f.s, f.t, f.n, f.nv);
    if !noche {
        return Colores {
            lienzo: 0xFCFCFC,
            plano_fondo: 0xFFFFFF,
            cromo: n.tono(91.5),
            cromo_tinta: nv.tono(32.0),
            cromo_elegido: s.tono(90.0),
            cromo_tinta_elegida: s.tono(10.0),
            burbuja_mia: p.tono_con(94.0, 20.0),
            tinta_mia: p.tono_con(10.0, 10.0),
            hora_mia: p.tono_con(36.0, 25.0),
            burbuja_ajena: 0xFFFFFF,
            tinta_ajena: n.tono(12.0),
            hora_ajena: nv.tono(40.0),
            burbuja_asistente: t.tono_con(96.0, 9.0),
            tinta_asistente: n.tono(12.0),
            hora_asistente: t.tono_con(40.0, 25.0),
            papel_chat_a: p.tono_con(72.0, 16.0),
            papel_chat_b: s.tono_con(71.0, 14.0),
            seleccion: p.tono_con(80.0, 30.0),
            fondo_codigo: nv.tono(92.0),
            separador: nv.tono(84.0),
            pildora_arriba: nv.tono_con(26.0, 8.0),
            pildora_abajo: p.tono_con(20.0, 12.0),
            pildora_tinta: n.tono(94.0),
            cristal_visor: nv.tono_con(16.0, 6.0),
            cristal_visor_elegido: p.tono_con(38.0, 26.0),
            ..COLORES_DIA
        };
    }
    let k = |si: f64, no: f64| if negro { si } else { no };
    Colores {
        lienzo: 0x1B1B1B,
        plano_fondo: 0x161616,
        cromo: n.tono(k(8.0, 19.0)),
        cromo_tinta: nv.tono(80.0),
        cromo_elegido: s.tono(30.0),
        cromo_tinta_elegida: s.tono(90.0),
        burbuja_mia: p.tono_con(32.0, 22.0),
        tinta_mia: p.tono_con(94.0, 6.0),
        hora_mia: p.tono_con(80.0, 18.0),
        burbuja_ajena: nv.tono_con(32.0, 7.0),
        tinta_ajena: n.tono(92.0),
        hora_ajena: nv.tono(76.0),
        burbuja_asistente: t.tono_con(32.0, 14.0),
        tinta_asistente: n.tono(92.0),
        hora_asistente: t.tono_con(78.0, 15.0),
        papel_chat_a: p.tono_con(k(4.0, 11.0), 7.0),
        papel_chat_b: s.tono_con(k(3.0, 9.0), 7.0),
        seleccion: p.tono_con(40.0, 24.0),
        fondo_codigo: nv.tono(16.0),
        separador: nv.tono(32.0),
        pildora_arriba: nv.tono_con(30.0, 8.0),
        pildora_abajo: p.tono_con(24.0, 14.0),
        pildora_tinta: n.tono(94.0),
        cristal_visor: nv.tono_con(16.0, 6.0),
        cristal_visor_elegido: p.tono_con(38.0, 26.0),
        ..COLORES_NOCHE
    }
}

/// **El acento lleno de noche** de una semilla, el que lleva blanco encima
/// (el de [`crate::aurora::ACENTO_NOCHE`] con este tinte): el primario a tono
/// 47, que con blanco encima da mas de 4,5:1 y sobre el papel de noche, mas
/// de 3:1. Como el contraste sale de la L*, vale para cualquier tinte.
pub fn acento_noche(semilla: u32) -> u32 {
    Familias::de(semilla, true).p.tono(47.0)
}

/// El juego entero de una semilla, de dia o de noche (con o sin negro).
pub fn juego(semilla: u32, noche: bool, negro: bool) -> Aurora {
    let negro = negro && noche;
    Aurora {
        noche,
        esquema: esquema(semilla, noche, negro),
        colores: colores(semilla, noche, negro),
        acento_noche: acento_noche(semilla),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::aurora::{contraste, luminancia, pares};
    use pindesk_store::ColorTema;

    fn casos() -> Vec<(String, u32, bool, bool)> {
        ColorTema::paleta()
            .flat_map(|c| {
                let s = c.semilla().unwrap();
                [(false, false), (true, false), (true, true)]
                    .map(|(noche, negro)| (format!("{c:?}"), s, noche, negro))
            })
            .collect()
    }

    fn nombre(c: &(String, u32, bool, bool)) -> String {
        format!(
            "{} {}",
            c.0,
            match (c.2, c.3) {
                (false, _) => "dia",
                (true, false) => "noche",
                (true, true) => "negro",
            }
        )
    }

    /// Los fondos de Material sobre los que va texto (`TemaDeSemillaTest`).
    fn fondos(e: &Esquema) -> Vec<(&'static str, u32)> {
        vec![
            ("surface", e.surface),
            ("surface_dim", e.surface_dim),
            ("surface_bright", e.surface_bright),
            ("surface_container_lowest", e.surface_container_lowest),
            ("surface_container_low", e.surface_container_low),
            ("surface_container", e.surface_container),
            ("surface_container_high", e.surface_container_high),
            ("surface_container_highest", e.surface_container_highest),
            ("surface_variant", e.surface_variant),
        ]
    }

    #[test]
    fn todo_texto_se_lee_sobre_su_fondo_con_cada_color() {
        let mut malos = Vec::new();
        for c in casos() {
            let a = juego(c.1, c.2, c.3);
            let (e, p) = (&a.esquema, &a.colores);
            let mut v = vec![
                ("on_background", e.on_background, e.background),
                ("on_primary", e.on_primary, e.primary),
                (
                    "on_primary_container",
                    e.on_primary_container,
                    e.primary_container,
                ),
                ("on_secondary", e.on_secondary, e.secondary),
                (
                    "on_secondary_container",
                    e.on_secondary_container,
                    e.secondary_container,
                ),
                ("on_tertiary", e.on_tertiary, e.tertiary),
                (
                    "on_tertiary_container",
                    e.on_tertiary_container,
                    e.tertiary_container,
                ),
                (
                    "inverse_on_surface",
                    e.inverse_on_surface,
                    e.inverse_surface,
                ),
                ("inverse_primary", e.inverse_primary, e.inverse_surface),
                ("secondary/surface", e.secondary, e.surface),
                ("tertiary/surface", e.tertiary, e.surface),
                ("cromo", p.cromo_tinta, p.cromo),
                ("cromo elegido", p.cromo_tinta_elegida, p.cromo_elegido),
                ("tinta mia", p.tinta_mia, p.burbuja_mia),
                ("hora mia", p.hora_mia, p.burbuja_mia),
                ("tinta ajena", p.tinta_ajena, p.burbuja_ajena),
                ("hora ajena", p.hora_ajena, p.burbuja_ajena),
                ("tinta asistente", p.tinta_asistente, p.burbuja_asistente),
                ("hora asistente", p.hora_asistente, p.burbuja_asistente),
                ("codigo", e.on_surface, p.fondo_codigo),
                ("seleccion", e.on_surface, p.seleccion),
                ("pildora arriba", p.pildora_tinta, p.pildora_arriba),
                ("pildora abajo", p.pildora_tinta, p.pildora_abajo),
                ("blanco/cristal", 0xFFFFFF, p.cristal_visor),
                ("blanco/cristal elegido", 0xFFFFFF, p.cristal_visor_elegido),
                ("blanco/acento de noche", 0xFFFFFF, a.acento_noche),
            ];
            for (n, f) in fondos(e) {
                v.push((n, e.on_surface, f));
                v.push((n, e.on_surface_variant, f));
                v.push((n, e.primary, f));
            }
            for (par, tinta, fondo) in v {
                let r = contraste(tinta, fondo);
                if r < 4.5 {
                    malos.push(format!("{} {par} = {r:.2}", nombre(&c)));
                }
            }
        }
        assert!(
            malos.is_empty(),
            "por debajo de 4,5:1:\n{}",
            malos.join("\n")
        );
    }

    #[test]
    fn los_bordes_se_ven_y_las_burbujas_se_despegan() {
        let mut malos = Vec::new();
        for c in casos() {
            let a = juego(c.1, c.2, c.3);
            let e = &a.esquema;
            for (n, f) in fondos(e)
                .into_iter()
                .filter(|(n, _)| *n != "surface_bright" && *n != "surface_dim")
            {
                let r = contraste(e.outline, f);
                if r < 3.0 {
                    malos.push(format!("{} outline/{n} = {r:.2}", nombre(&c)));
                }
            }
            let sutil = contraste(e.outline_variant, e.surface);
            if !(1.5..=3.0).contains(&sutil) {
                malos.push(format!("{} outline_variant = {sutil:.2}", nombre(&c)));
            }
            let p = &a.colores;
            for b in [p.burbuja_mia, p.burbuja_ajena, p.burbuja_asistente] {
                for papel in [p.papel_chat_a, p.papel_chat_b] {
                    if contraste(b, papel) < 1.8 {
                        malos.push(format!("{} burbuja/papel", nombre(&c)));
                    }
                }
            }
        }
        assert!(malos.is_empty(), "{}", malos.join("\n"));
    }

    #[test]
    fn es_determinista_y_del_color_elegido() {
        for c in ColorTema::paleta() {
            let s = c.semilla().unwrap();
            assert_eq!(esquema(s, false, false), esquema(s, false, false));
            let (_, croma_semilla, tinte) = lch(s);
            let (l, croma, h) = lch(esquema(s, false, false).primary);
            assert!((l - 38.0).abs() < 1.0, "{c:?}: tono del primario {l}");
            if croma_semilla > 15.0 {
                let dif = ((h - tinte + 540.0) % 360.0 - 180.0).abs();
                assert!(
                    dif < 8.0,
                    "{c:?}: el primario se va de tinte ({h} frente a {tinte})"
                );
                assert!(croma > 15.0, "{c:?}: el primario sale gris ({croma})");
            }
        }
        // Dos colores distintos dan esquemas distintos, y ninguno es Aurora.
        let mut vistos: Vec<Esquema> = Vec::new();
        for c in ColorTema::paleta() {
            let e = esquema(c.semilla().unwrap(), true, false);
            assert!(!vistos.contains(&e), "{c:?} repetido");
            assert_ne!(e, ESQUEMA_NOCHE);
            vistos.push(e);
        }
    }

    #[test]
    fn con_el_negro_puro_las_superficies_son_negras() {
        for c in ColorTema::paleta() {
            let s = c.semilla().unwrap();
            let e = esquema(s, true, true);
            for f in [
                e.background,
                e.surface,
                e.surface_dim,
                e.surface_container_lowest,
            ] {
                assert_eq!(f, 0x000000, "{c:?}");
            }
            let escalera = [
                e.surface,
                e.surface_container_low,
                e.surface_container,
                e.surface_container_high,
                e.surface_container_highest,
            ];
            for par in escalera.windows(2) {
                assert!(luminancia(par[1]) > luminancia(par[0]), "{c:?}: escalon");
            }
            // Los acentos siguen siendo los del color, y de dia no hay negro.
            assert_eq!(esquema(s, true, false).primary, e.primary);
            assert_eq!(juego(s, false, true), juego(s, false, false));
        }
    }

    #[test]
    fn los_pares_de_aurora_valen_tambien_con_cada_color() {
        // Las mismas cuentas que miran Aurora en el PC (barras, agente, el
        // acento lleno con blanco), con cada semilla.
        let mut malos = Vec::new();
        for c in casos() {
            let a = juego(c.1, c.2, c.3);
            for (par, tinta, fondo, minimo) in pares(&a) {
                let r = contraste(tinta, fondo);
                if r < minimo {
                    malos.push(format!("{} {par}: {r:.2} < {minimo}", nombre(&c)));
                }
            }
        }
        assert!(malos.is_empty(), "{}", malos.join("\n"));
    }
}
