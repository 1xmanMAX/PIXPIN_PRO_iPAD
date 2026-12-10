//! **El visor de planos pintado sin ensenar ninguna ventana** (las capturas
//! de la Microsoft Store): la barra flotando encima, el plano con lo medido
//! y la medida a medias, y el riel de la derecha. Las mismas piezas y la
//! misma tarjeta que la ventana ([`Gpu::para_medir`]: una ventana propia que
//! nunca se muestra), leidas a RGBA con [`Gpu::leer_destino`].
//!
//! Lo usan las pruebas `#[ignore]` de la app que dejan las muestras en
//! `PINDESK_MUESTRAS`.

use super::*;

/// Una imagen RGBA: ancho, alto y pixeles.
pub type Rgba = (u32, u32, Vec<u8>);

/// Lo que se pinta del plano.
pub struct Muestra<'a> {
    /// El nombre del archivo en la barra y su recuadro de tipo.
    pub nombre: &'a str,
    pub tipo: Option<TipoDeArchivo>,
    /// La ventana del plano, sin la barra.
    pub ancho: u32,
    pub alto: u32,
    /// La escala de la pantalla (1: 96 ppp).
    pub e: f64,
    pub claro: bool,
    /// Lo que se ve, `[x0, y0, x1, y1]` en coordenadas del plano; sin
    /// ella, lo que importa del dibujo ([`Modelo::caja_util`]).
    pub vista: Option<[f64; 4]>,
    /// Las medidas ya hechas: cadenas de puntos del plano.
    pub medidas: Vec<Vec<[f64; 2]>>,
    /// Una medida a medias: sus puntos y donde engancha ahora el cursor.
    pub midiendo: Option<(Vec<[f64; 2]>, [f64; 2])>,
    /// La pista de abajo mientras se mide.
    pub pista: &'a str,
    /// Los botones del riel (`marcador`, `anotar`, `marcos`).
    pub riel: &'a [&'a str],
}

/// **Pinta el visor del plano `m`** como lo dice `x`: la barra arriba a la
/// izquierda, separada como en el escritorio, y la ventana del plano debajo,
/// las dos con sus esquinas redondeadas; lo de fuera, transparente.
pub fn pintar(m: &Modelo, x: &Muestra) -> Result<Rgba, String> {
    let e = x.e;
    let (w, h) = (x.ancho, x.alto);
    let txt = |e: windows::core::Error| e.to_string();
    let mut textos = Textos::nuevo();
    let rel = |p: [f64; 2]| [p[0] - m.origen[0], p[1] - m.origen[1]];

    // El plano, lo medido encima y el riel.
    let mut gpu = Gpu::para_medir(w, h).map_err(txt)?;
    let plano = gpu.subir(m).map_err(txt)?;
    let caja = match x.vista {
        Some(v) => {
            let (a, b) = (rel([v[0], v[1]]), rel([v[2], v[3]]));
            [a[0] as f32, a[1] as f32, b[0] as f32, b[1] as f32]
        }
        None => m.caja_util(),
    };
    let camara = Camara::encuadrar(caja, w, h);
    let (fondo, color7, modo) = if x.claro {
        ([0.99, 0.988, 0.976, 1.0], [0.0, 0.0, 0.0, 1.0], 2.0)
    } else {
        ([0.13, 0.15, 0.19, 1.0], [1.0, 1.0, 1.0, 1.0], 1.0)
    };
    let acotar = Acotar {
        activo: x.midiendo.is_some(),
        puntos: x
            .midiendo
            .as_ref()
            .map(|(p, _)| p.iter().map(|q| rel(*q)).collect())
            .unwrap_or_default(),
        hechas: x
            .medidas
            .iter()
            .map(|c| c.iter().map(|q| rel(*q)).collect())
            .collect(),
        cursor: None,
        enganche: x.midiendo.as_ref().map(|(_, c)| rel(*c)),
        tipo: crate::regla::Tipo::Punto,
    };
    let lista = VentanitaDeMarcos::default();
    let textos_lista = TextosListaMarcos::default();
    let marcos = Marcos {
        hechos: &[],
        nuevo: None,
        marcando: false,
        lista: &lista,
        textos_lista: &textos_lista,
        raton: (0, 0),
    };
    let encima = encima_del_plano(
        &mut textos,
        &acotar,
        &marcos,
        &camara,
        w,
        h,
        e,
        m.unidades,
        x.claro,
        x.pista,
    );
    let encima_g = gpu.subir(&encima).map_err(txt)?;
    let riel_m = riel(e, w, x.riel, None, &vec![false; x.riel.len()]);
    let riel_g = gpu.subir(&riel_m).map_err(txt)?;
    gpu.dibujar(
        fondo,
        &[
            (&plano, camara.vista(w, h, color7, modo)),
            (&encima_g, vista_pantalla(&encima, w, h)),
            (&riel_g, vista_pantalla(&riel_m, w, h)),
        ],
    )
    .map_err(txt)?;
    let ventana = gpu.leer_destino().map_err(txt)?;

    // La barra, en su propia ventana como en el escritorio.
    let cab = Cabecera::nueva(&mut textos, x.nombre, x.tipo.clone(), e);
    let activos = BOTONES.map(|b| b == "acotar" && x.midiendo.is_some());
    let avisos = BOTONES.map(|_| false);
    let barra_m = barra(
        &mut textos,
        e,
        &BOTONES,
        &cab,
        Aspecto {
            claro: x.claro,
            activos: &activos,
            avisos: &avisos,
            ..Aspecto::default()
        },
    );
    let barra = barra_a_rgba(&barra_m, ancho_barra(e, &BOTONES, &cab), e, x.claro)?;
    Ok(juntar(&barra, &ventana, e))
}

/// La barra `m` (de `ancho` pixeles) en su ventana, a RGBA, con el fondo de
/// la ventana de la barra.
pub(crate) fn barra_a_rgba(m: &Modelo, ancho: f64, e: f64, claro: bool) -> Result<Rgba, String> {
    let txt = |e: windows::core::Error| e.to_string();
    let (bw, bh) = (ancho.ceil() as u32, (ALTO_BARRA * e).ceil() as u32);
    let mut gb = Gpu::para_medir(bw, bh).map_err(txt)?;
    let pb = gb.subir(m).map_err(txt)?;
    let fondo = if claro {
        [0.976, 0.976, 0.984, 1.0]
    } else {
        [0.118, 0.118, 0.125, 1.0]
    };
    gb.dibujar(fondo, &[(&pb, vista_pantalla(m, bw, bh))])
        .map_err(txt)?;
    gb.leer_destino().map_err(txt)
}

/// **La barra encima de la ventana**, separadas 8 px como las pone
/// [`colocar_barra`], las dos con las esquinas redondeadas de Windows 11;
/// lo de alrededor, transparente.
pub(crate) fn juntar(barra: &Rgba, ventana: &Rgba, e: f64) -> Rgba {
    let sep = (8.0 * e).round() as u32;
    let (bw, bh) = (barra.0, barra.1);
    let (w, h) = (ventana.0, ventana.1);
    let ancho = bw.max(w);
    let alto = bh + sep + h;
    let mut px = vec![0u8; (ancho * alto * 4) as usize];
    let radio = 8.0 * e;
    pegar(&mut px, ancho, barra, 0, 0, radio);
    pegar(&mut px, ancho, ventana, 0, bh + sep, radio);
    (ancho, alto, px)
}

/// Copia `img` en (`x`, `y`) con sus esquinas redondeadas de `radio`.
fn pegar(px: &mut [u8], ancho: u32, img: &Rgba, x: u32, y: u32, radio: f64) {
    let (w, h, fuente) = img;
    for j in 0..*h {
        for i in 0..*w {
            let a = cubre_redondeado(i, j, *w, *h, radio);
            if a <= 0.0 {
                continue;
            }
            let o = (((y + j) * ancho + x + i) * 4) as usize;
            let s = ((j * w + i) * 4) as usize;
            px[o..o + 3].copy_from_slice(&fuente[s..s + 3]);
            px[o + 3] = (a * 255.0).round() as u8;
        }
    }
}

/// Cuanto cubre el pixel (`i`, `j`) un rectangulo `w` x `h` con las esquinas
/// redondeadas de `radio` (0 fuera, 1 dentro, entre medias en el borde).
pub(crate) fn cubre_redondeado(i: u32, j: u32, w: u32, h: u32, radio: f64) -> f64 {
    let (x, y) = (i as f64 + 0.5, j as f64 + 0.5);
    let cx = x.clamp(radio, w as f64 - radio);
    let cy = y.clamp(radio, h as f64 - radio);
    let d = (x - cx).hypot(y - cy);
    (radio - d + 0.5).clamp(0.0, 1.0)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_esquinas_se_redondean_y_el_centro_no() {
        assert_eq!(cubre_redondeado(0, 0, 100, 50, 8.0), 0.0);
        assert_eq!(cubre_redondeado(50, 25, 100, 50, 8.0), 1.0);
        // En el borde recto, entero; en la esquina, nada.
        assert_eq!(cubre_redondeado(50, 0, 100, 50, 8.0), 1.0);
        assert_eq!(cubre_redondeado(99, 49, 100, 50, 8.0), 0.0);
    }

    #[test]
    fn la_barra_va_encima_separada_y_lo_de_fuera_es_transparente() {
        let barra = (40u32, 10u32, vec![255u8; 40 * 10 * 4]);
        let ventana = (100u32, 50u32, vec![128u8; 100 * 50 * 4]);
        let (w, h, px) = juntar(&barra, &ventana, 1.0);
        assert_eq!((w, h), (100, 10 + 8 + 50));
        let alfa = |i: u32, j: u32| px[((j * w + i) * 4 + 3) as usize];
        // A la derecha de la barra y en el hueco, nada.
        assert_eq!(alfa(70, 5), 0);
        assert_eq!(alfa(20, 13), 0);
        // La barra y la ventana, enteras por dentro.
        assert_eq!(alfa(20, 5), 255);
        assert_eq!(alfa(50, 40), 255);
        assert_eq!(px[((40 * w + 50) * 4) as usize], 128);
    }
}
