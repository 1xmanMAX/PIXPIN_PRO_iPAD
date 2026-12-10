//! **El visor del modelo 3D pintado sin ensenar ninguna ventana** (las
//! capturas de la Microsoft Store): la barra encima, el modelo cortado por
//! la caja de seccion con sus tiradores, el panel de niveles y categorias,
//! lo elegido con sus datos y el riel. Las mismas piezas y la misma tarjeta
//! que la ventana ([`Gpu::para_medir`]), leidas a RGBA.

use super::*;
use crate::ventana::muestra::{Rgba, barra_a_rgba, juntar};

/// Lo que se pinta del modelo.
pub struct Muestra3d<'a> {
    pub nombre: &'a str,
    pub tipo: Option<TipoDeArchivo>,
    /// La ventana del modelo, sin la barra.
    pub ancho: u32,
    pub alto: u32,
    pub e: f64,
    pub claro: bool,
    /// Desde donde se mira (radianes): el giro alrededor de Z y la altura
    /// sobre el horizonte; `acercar` < 1 acerca respecto al encuadre.
    pub rumbo: f64,
    pub altura: f64,
    pub acercar: f64,
    /// La caja de seccion, en fracciones de la caja del modelo
    /// (`[x0, y0, z0, x1, y1, z1]`, de 0 a 1); `None`, sin cortar.
    pub seccion: Option<[f32; 6]>,
    /// El tirador de la cara (0-5) que se esta llevando: su altura sale al
    /// lado.
    pub cara: Option<usize>,
    /// El elemento elegido (su indice): resaltado y con sus datos abajo.
    pub elegido: Option<u32>,
    /// El panel de niveles y categorias abierto.
    pub panel: bool,
    pub ui: &'a TextosUi3d,
    /// Los botones del riel (`marcador`, `paseo`, `piezas`, `medir`).
    pub riel: &'a [&'a str],
}

/// **Pinta el visor del modelo `m`** como lo dice `x`, con la barra encima
/// como en el escritorio y lo de fuera transparente.
pub fn pintar(m: &Modelo3d, x: &Muestra3d) -> Result<Rgba, String> {
    let e = x.e;
    let (w, h) = (x.ancho, x.alto);
    let txt = |e: windows::core::Error| e.to_string();
    let mut textos = Textos::nuevo();
    let mut gpu = Gpu::para_medir(w, h).map_err(txt)?;
    let g = gpu.subir_3d(m).map_err(txt)?;
    let c = m.caja;
    let radio = ((c[3] - c[0]).hypot(c[4] - c[1]).hypot(c[5] - c[2]) as f64 / 2.0).max(1e-3);
    let util = m.caja_util();
    let mut cam = Orbita::encuadrar(util, w, h);
    cam.rumbo = x.rumbo;
    cam.altura = x.altura.clamp(-ALTURA_MAX, ALTURA_MAX);
    cam.dist = cam.distancia_para(util, w, h).max(1e-3) * x.acercar;
    let seccion = x.seccion.map(|f| {
        let en = |k: usize| util[k % 3] + (util[k % 3 + 3] - util[k % 3]) * f[k];
        [en(0), en(1), en(2), en(3), en(4), en(5)]
    });
    let v = vista_3d(&cam, (w, h), radio, x.elegido, seccion, None, x.claro, e);
    let matriz = cam.matriz(w, h, radio);
    let unidad = unidad_de(m.metros);
    let arbol = x.panel.then(|| Arbol::de(m, x.ui));
    let datos = Encima {
        elegido: x
            .elegido
            .and_then(|i| m.elementos.get(i as usize))
            .map(|el| arbol::describir(el, m, unidad)),
        arbol: arbol.as_ref(),
        caja: seccion.map(|s| caja_en_pantalla(s, &matriz, w, h, x.cara)),
        cara: x
            .cara
            .zip(seccion)
            .map(|(k, s)| (k, m.origen[k % 3] + s[k] as f64)),
        pivote: None,
        unidad,
        pista: None,
        paseo: None,
        letrero: None,
        medida: None,
    };
    let encima = encima_del_modelo(&mut textos, &datos, x.ui, w, h, e, x.claro);
    let encima_g = gpu.subir(&encima).map_err(txt)?;
    let activos: Vec<bool> = x.riel.iter().map(|b| *b == "piezas" && x.panel).collect();
    let riel_m = riel(e, w, x.riel, None, &activos);
    let riel_g = gpu.subir(&riel_m).map_err(txt)?;
    let fondo = if x.claro {
        [0.955, 0.958, 0.965, 1.0]
    } else {
        [0.13, 0.15, 0.19, 1.0]
    };
    gpu.dibujar_3d(
        fondo,
        Some((&g, v)),
        true,
        &[
            (&encima_g, vista_pantalla(&encima, w, h)),
            (&riel_g, vista_pantalla(&riel_m, w, h)),
        ],
    )
    .map_err(txt)?;
    let ventana = gpu.leer_destino().map_err(txt)?;

    let cab = Cabecera::nueva(&mut textos, x.nombre, x.tipo.clone(), e);
    let activos = BOTONES.map(|b| b == "corte" && seccion.is_some());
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
