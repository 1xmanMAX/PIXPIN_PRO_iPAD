//! **El cuaderno: el lienzo puesto en hojas** (13-nov-2026, puerto de
//! `motor/Cuaderno.kt` de Android 0.209–0.214). El usuario, en el movil:
//! «un lienzo que sea un cuaderno: las mismas herramientas, pero en hojas A4
//! verticales, con papel de cuaderno, que se vaya bajando de hoja en hoja y
//! se anadan hojas cuando yo quiera; y que salga como un PDF de varias
//! paginas».
//!
//! Una hoja **es un marco con papel** (`marco`): ya recorta, ya decide el
//! encuadre al exportar y el PDF ya saca una pagina por marco. Aqui va lo que
//! se hace con las hojas, todo con deshacer (un paso cada cosa):
//!
//! - **Anadir una hoja** ([`anadir_hoja`]): debajo de la ultima, del ancho
//!   de la anterior y con su pauta; la primera, delante de lo que se mira.
//! - **Subir, bajar y quitar** ([`mover_hoja`], [`quitar_hoja`]): cada hoja
//!   se lleva lo suyo (lo que tiene el centro dentro, [`contenido_propio`]) y
//!   las demas se vuelven a poner **en fila** ([`reapilar`]): centradas sobre
//!   la primera y a [`marco::HUECO_ENTRE_HOJAS`] (24) una de otra. Quitar
//!   borra lo suyo; la ultima no se quita.
//! - **El papel** ([`poner_pauta`]): una de las 28 pautas
//!   (`pautas_de_hoja`), a una hoja o a todas.
//!
//! El orden sale de donde estan (`marco::hojas_en_orden`): no hay lista
//! guardada que pueda contradecirse.

use crate::camara::Camara;
use crate::elemento::{ColorRgba, Elemento, Figura, PautaHoja, TamanoPapel};
use crate::escena::Escena;
use crate::marco::{self, ANCHO_DE_LA_HOJA, HUECO_ENTRE_HOJAS};
use crate::pautas_de_hoja::{self, TipoPauta};
use crate::vector::Punto2;

/// **Las hojas del cuaderno** (los marcos con papel), en el orden en que se
/// leen. Los marcos sueltos no son paginas.
pub fn paginas(elementos: &[Elemento]) -> Vec<&Elemento> {
    marco::hojas_en_orden(elementos)
        .into_iter()
        .filter(|h| h.extras.papel.is_some())
        .collect()
}

/// **Lo que es de una hoja**: lo que tiene el centro dentro. No basta con que
/// la toque —un trazo que asoma desde la de arriba no es de esta—, y es lo
/// que se mueve con ella al reordenar y lo que se va con ella al quitarla.
pub fn contenido_propio(elementos: &[Elemento], hoja: &Elemento) -> Vec<u64> {
    let (x1, y1, x2, y2) = hoja.caja();
    elementos
        .iter()
        .filter(|e| !e.borrado && !marco::es_marco(e))
        .filter(|e| {
            let (a, b, c, d) = e.caja();
            let (mx, my) = ((a + c) / 2.0, (b + d) / 2.0);
            mx >= x1 && mx <= x2 && my >= y1 && my <= y2
        })
        .map(|e| e.id)
        .collect()
}

/// **Las hojas puestas en fila**: en el orden de `orden`, centradas sobre la
/// primera (con hojas de pie y tumbadas mezcladas se lee como un visor de
/// PDF), desde `desde` (la esquina de arriba a la izquierda de la primera) y
/// cada una [`HUECO_ENTRE_HOJAS`] debajo de la anterior. Devuelve cuanto hay
/// que mover cada una; las que ya estan en su sitio no salen.
pub fn reapilar(orden: &[&Elemento], desde: Punto2) -> Vec<(u64, f32, f32)> {
    let Some(primera) = orden.first() else {
        return Vec::new();
    };
    let centro = desde.x + primera.ancho.abs() / 2.0;
    let mut y = desde.y;
    let mut salida = Vec::new();
    for h in orden {
        let (x1, y1, x2, y2) = h.caja();
        let dx = centro - (x2 - x1) / 2.0 - x1;
        let dy = y - y1;
        if dx.abs() > 1e-3 || dy.abs() > 1e-3 {
            salida.push((h.id, dx, dy));
        }
        y += (y2 - y1) + HUECO_ENTRE_HOJAS;
    }
    salida
}

/// Mueve cada hoja de `movimientos` con lo suyo, apuntandolo en el paso
/// abierto. Lo de cada hoja se mira ANTES de mover ninguna.
fn mover_con_lo_suyo(escena: &mut Escena, movimientos: &[(u64, f32, f32)]) {
    let mut de: Vec<(u64, f32, f32)> = Vec::new();
    for &(id, dx, dy) in movimientos {
        let Some(h) = escena.buscar(id) else {
            continue;
        };
        de.push((id, dx, dy));
        for e in contenido_propio(&escena.elementos, h) {
            if !de.iter().any(|(x, _, _)| *x == e) {
                de.push((e, dx, dy));
            }
        }
    }
    for (id, dx, dy) in de {
        escena.apuntar_edicion(id);
        if let Some(e) = escena.buscar_mut(id) {
            e.mover(dx, dy);
            e.tocar();
        }
    }
}

/// **Sube (`delta` < 0) o baja una hoja** `delta` puestos, con lo que lleva
/// escrito, y vuelve a poner todas en fila desde donde empezaba el cuaderno.
/// `true` si cambio algo.
pub fn mover_hoja(escena: &mut Escena, id: u64, delta: i32) -> bool {
    let hojas: Vec<u64> = paginas(&escena.elementos).iter().map(|h| h.id).collect();
    let Some(i) = hojas.iter().position(|h| *h == id) else {
        return false;
    };
    let j = (i as i64 + delta as i64).clamp(0, hojas.len() as i64 - 1) as usize;
    if j == i {
        return false;
    }
    let mut orden = hojas.clone();
    let h = orden.remove(i);
    orden.insert(j, h);
    en_fila(escena, &hojas, &orden)
}

/// Pone en fila `orden` desde la esquina de la que era la primera de `antes`.
fn en_fila(escena: &mut Escena, antes: &[u64], orden: &[u64]) -> bool {
    let Some(inicio) = antes.first().and_then(|id| escena.buscar(*id)) else {
        return false;
    };
    let (x1, y1, _, _) = inicio.caja();
    let desde = Punto2::nuevo(x1, y1);
    let refs: Vec<&Elemento> = orden.iter().filter_map(|id| escena.buscar(*id)).collect();
    let movimientos = reapilar(&refs, desde);
    if movimientos.is_empty() {
        return false;
    }
    let abierto_aqui = escena.paso_abierto();
    escena.abrir_paso();
    mover_con_lo_suyo(escena, &movimientos);
    if !abierto_aqui {
        escena.cerrar_paso();
    }
    true
}

/// **Quita una hoja** y lo que tiene escrito (borrado como se borra todo,
/// para que deshacer lo devuelva) y sube las de debajo para cerrar el hueco.
/// Un cuaderno no se queda sin hojas: con una sola, no se quita.
pub fn quitar_hoja(escena: &mut Escena, id: u64) -> bool {
    let hojas: Vec<u64> = paginas(&escena.elementos).iter().map(|h| h.id).collect();
    if hojas.len() <= 1 || !hojas.contains(&id) {
        return false;
    }
    let Some(hoja) = escena.buscar(id) else {
        return false;
    };
    let suyo = contenido_propio(&escena.elementos, hoja);
    escena.abrir_paso();
    for e in suyo {
        escena.borrar_apuntando(e);
    }
    escena.borrar_apuntando(id);
    let quedan: Vec<u64> = hojas.iter().copied().filter(|h| *h != id).collect();
    // Desde donde empezaba el cuaderno (aunque se quite la primera).
    let inicio = escena.buscar(hojas[0]).map(Elemento::caja);
    if let Some((x1, y1, _, _)) = inicio {
        let refs: Vec<&Elemento> = quedan.iter().filter_map(|h| escena.buscar(*h)).collect();
        let movimientos = reapilar(&refs, Punto2::nuevo(x1, y1));
        mover_con_lo_suyo(escena, &movimientos);
    }
    escena.cerrar_paso();
    true
}

/// **Anade una hoja** debajo de la ultima (o, sin hojas, centrada en
/// `donde_si_no_hay`, lo que se mira): A4 o el papel de la anterior, de su
/// ancho y con su pauta. Devuelve su id.
pub fn anadir_hoja(escena: &mut Escena, donde_si_no_hay: Punto2) -> u64 {
    let ultima = paginas(&escena.elementos).last().map(|h| (*h).clone());
    let papel = ultima
        .as_ref()
        .and_then(|u| u.extras.papel)
        .unwrap_or(TamanoPapel::A4);
    let ((x, y, ancho, alto), pauta) =
        marco::sitio_de_la_hoja_siguiente(&escena.elementos, papel, donde_si_no_hay);
    // Sin hojas, la de un cuaderno nuevo: cuadriculada.
    let pauta = if ultima.is_none() {
        PautaHoja::Cuadros
    } else {
        pauta
    };
    let ancho = if ultima.is_none() {
        ANCHO_DE_LA_HOJA
    } else {
        ancho
    };
    // De pie o tumbada, como la anterior (Android 0.214, `orientacion`).
    let horizontal = ultima.as_ref().is_some_and(pautas_de_hoja::es_horizontal);
    let alto = if ultima.is_none() {
        ancho * papel.proporcion()
    } else if horizontal {
        ancho * proporcion_de_la_hoja(papel, true)
    } else {
        alto
    };
    let mut e = Elemento {
        figura: Figura::Marco {
            nombre: String::new(),
        },
        x,
        y,
        ancho,
        alto,
        // **En un cuaderno la hoja nace clavada**: es la pagina, no una
        // figura (`locked`, Android `esHojaFija`). Como la anterior.
        bloqueado: ultima.as_ref().is_some_and(|u| u.bloqueado),
        ..Elemento::default()
    };
    e.extras.papel = Some(papel);
    e.extras.pauta = pauta;
    e.extras.orientacion = ultima.as_ref().and_then(|u| u.extras.orientacion.clone());
    // La pauta fina, tambien de la anterior (Android c146f643).
    e.extras.tipo_de_pauta = ultima.and_then(|u| u.extras.tipo_de_pauta);
    escena.anadir(e)
}

/// **Pone una de las 28 pautas** a la hoja `id`, o a todas las hojas con
/// `None`. `true` si cambio algo.
pub fn poner_pauta(escena: &mut Escena, id: Option<u64>, tipo: TipoPauta) -> bool {
    let ids: Vec<u64> = paginas(&escena.elementos)
        .iter()
        .filter(|h| id.is_none_or(|i| h.id == i))
        .filter(|h| pautas_de_hoja::tipo_de(h) != tipo)
        .map(|h| h.id)
        .collect();
    if ids.is_empty() {
        return false;
    }
    let abierto_aqui = escena.paso_abierto();
    escena.abrir_paso();
    for i in ids {
        escena.apuntar_edicion(i);
        if let Some(e) = escena.buscar_mut(i) {
            pautas_de_hoja::poner(e, tipo);
            e.tocar();
        }
    }
    if !abierto_aqui {
        escena.cerrar_paso();
    }
    true
}

/// El numero de la hoja `id` y cuantas hay («3 de 7»), si es una hoja.
pub fn numero(elementos: &[Elemento], id: u64) -> Option<(usize, usize)> {
    let p = paginas(elementos);
    p.iter().position(|h| h.id == id).map(|i| (i + 1, p.len()))
}

/// Las claves de la escena de un cuaderno (`docs/cuaderno-android.md` de
/// Android, «El formato»): un lector que no las entiende abre el cuaderno como
/// lo que es, un lienzo con sus hojas en fila.
pub const CLAVE_DISPOSICION: &str = "disposicion";
pub const CLAVE_CUADRICULA: &str = "cuadricula";
pub const CLAVE_CUADRICULA_AL_EXPORTAR: &str = "cuadriculaAlExportar";

/// **Un cuaderno nuevo** con el papel de fabrica: A4 de pie, cuadros de
/// 5 mm y el color que tenga el lienzo. Ver [`cuaderno_nuevo_con`].
pub fn cuaderno_nuevo() -> crate::excalidraw::Lienzo {
    cuaderno_nuevo_con(&PapelDelCuaderno::default())
}

/// **Un cuaderno nuevo con su papel** (21-nov-2026 y 11-dic-2026, el
/// mosaico «Cuaderno de hojas» de Funciones; el usuario: «en Android me deja
/// elegir el tipo de hoja y entra en un modo de solo hojas»). Lo que escribe
/// `cuadernoNuevo(base, papel)` de Android, para que nazca igual venga de
/// donde venga:
///
/// - **una hoja** clavada (`locked`) en el origen, del papel elegido
///   ([`con_papel`]: su pauta, su tamano y de pie o tumbada, a la escala de
///   milimetros de un A4 de 820);
/// - `disposicion: "cuaderno"`, el fondo del lienzo a juego con la pauta
///   (`cuadricula`: `ninguna`, `cuadros`, `puntos` o `rayas`, la de
///   `fondoDePauta`) y el papel en el PDF (`cuadriculaAlExportar: true`);
/// - el color del papel en `backgroundColor`, arriba, donde lo lee el movil.
///
/// Es el formato del lienzo de siempre: el mismo fichero, el mismo
/// `.pindesk` y la misma sincronizacion.
pub fn cuaderno_nuevo_con(papel: &PapelDelCuaderno) -> crate::excalidraw::Lienzo {
    let mut escena = Escena::nueva();
    if let Some(c) = papel.color {
        escena.fondo = c;
    }
    let mut hoja = Elemento {
        figura: Figura::Marco {
            nombre: String::new(),
        },
        bloqueado: true,
        ..Elemento::default()
    };
    con_papel(&mut hoja, papel);
    escena.anadir(hoja);
    let mut base = crate::excalidraw::Lienzo::vacio();
    // Como la `Scene` del movil: el papel arriba (y no un `appState` que el
    // movil no lee).
    base.resto.insert(
        "backgroundColor".into(),
        crate::excalidraw::color_hacia(crate::escena::FONDO_DE_FABRICA).into(),
    );
    let mut lienzo = crate::excalidraw::con_escena(&base, &escena);
    lienzo
        .resto
        .insert(CLAVE_DISPOSICION.into(), "cuaderno".into());
    lienzo.resto.insert(
        CLAVE_CUADRICULA.into(),
        fondo_de_pauta(papel.tipo.compat()).into(),
    );
    lienzo
        .resto
        .insert(CLAVE_CUADRICULA_AL_EXPORTAR.into(), true.into());
    lienzo
}

/// El fondo del lienzo que va con una pauta de hoja (`fondoDePauta` y los
/// `@SerialName` de `Cuadricula` de Android).
pub fn fondo_de_pauta(p: PautaHoja) -> &'static str {
    match p {
        PautaHoja::Lisa => "ninguna",
        PautaHoja::Cuadros => "cuadros",
        PautaHoja::Puntos => "puntos",
        PautaHoja::Rayada => "rayas",
    }
}

/// Si el lienzo es un cuaderno (`disposicion: "cuaderno"`, el de Android).
pub fn es_cuaderno(lienzo: &crate::excalidraw::Lienzo) -> bool {
    lienzo.resto.get(CLAVE_DISPOSICION).and_then(|v| v.as_str()) == Some("cuaderno")
}

// =========================================================================
// El papel del cuaderno: tamano, orientacion y color (11-dic-2026)
// =========================================================================
//
// El usuario: «en Android me deja elegir el tipo de hoja (A4, cuadriculada,
// rayada, etc.) y entra en un modo de solo hojas; aca no me deja elegir ni
// puedo ver esas hojas». Puerto de `PapelDelCuaderno`, `conPapel`,
// `cambiarPapelDeHojas`, `insertarHojaDebajo`, `hojaALaVista` y
// `normalizarCuaderno` de `Cuaderno.kt`, y de `milimetrosDelPapel`,
// `proporcionDeLaHoja`, `anchoDeHojaNueva` y `puntosDeLaPagina` de
// `PautasDeHoja.kt` (Android 0.214).

/// `orientacion` de una hoja tumbada. A `None`, de pie.
pub const ORIENTACION_HORIZONTAL: &str = "horizontal";

/// Los tamanos que ofrece el selector de papel, en su orden.
pub const TAMANOS_DEL_SELECTOR: [TamanoPapel; 3] =
    [TamanoPapel::A4, TamanoPapel::A5, TamanoPapel::Carta];

/// **Los colores del papel** que se ofrecen (`COLORES_DEL_PAPEL` de
/// `ElegirPapel.kt`): su nombre (la clave del catalogo es
/// `cuaderno-papel-color-<nombre>`) y su color, `0xRRGGBB`. Blanco y oscuro
/// son el papel de dia y el de noche del lienzo (`DrawTheme.FONDO_DIA` y
/// `FONDO_NOCHE`).
pub const COLORES_DEL_PAPEL: [(&str, u32); 4] = [
    ("blanco", 0xFFFFFF),
    ("crema", 0xFDF6E3),
    ("gris", 0xECEEF1),
    ("oscuro", 0x121212),
];

/// Un `0xRRGGBB` como color opaco.
pub fn color_rgb(rgb: u32) -> ColorRgba {
    let c = |s: u32| ((rgb >> s) & 0xFF) as f32 / 255.0;
    ColorRgba::opaco(c(16), c(8), c(0))
}

/// **Lo que se elige al crear un cuaderno o al cambiarle el papel**
/// (`PapelDelCuaderno` de Android): la pauta, el tamano, de pie o tumbada y
/// el color del papel (el de la escena; `None`, el que tenga).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PapelDelCuaderno {
    pub tipo: TipoPauta,
    pub tamano: TamanoPapel,
    pub horizontal: bool,
    pub color: Option<ColorRgba>,
}

impl Default for PapelDelCuaderno {
    /// El de un cuaderno nuevo: A4 de pie, cuadros de 5 mm.
    fn default() -> Self {
        PapelDelCuaderno {
            tipo: TipoPauta::Cuadros,
            tamano: TamanoPapel::A4,
            horizontal: false,
            color: None,
        }
    }
}

/// El alto entre el ancho de una hoja de ese papel, de pie o tumbada. Solo
/// se tumban los papeles con medida (A4, A5, carta).
pub fn proporcion_de_la_hoja(papel: TamanoPapel, horizontal: bool) -> f32 {
    if horizontal && pautas_de_hoja::milimetros_del_papel(Some(papel)).is_some() {
        1.0 / papel.proporcion()
    } else {
        papel.proporcion()
    }
}

/// **El ancho de escena de una hoja nueva** de ese papel: a la misma escala
/// de milimetros que un A4 de [`ANCHO_DE_LA_HOJA`] (820). Asi un A5 sale mas
/// pequeno que un A4, como en la mesa, y los cuadros de 5 mm miden lo mismo
/// en todas. Sin medida (cuadrada, de pantalla), 820.
pub fn ancho_de_hoja_nueva(papel: TamanoPapel, horizontal: bool) -> f32 {
    if pautas_de_hoja::milimetros_del_papel(Some(papel)).is_none() {
        return ANCHO_DE_LA_HOJA;
    }
    (pautas_de_hoja::ancho_en_mm_de(Some(papel), horizontal)
        * pautas_de_hoja::MILIMETRO_DEL_CUADERNO) as f32
}

/// **El tamano de la pagina del PDF de una hoja**, en puntos (72 por
/// pulgada): A4 de pie, 595 × 842. `None` si no es de un papel con medida.
pub fn puntos_de_la_pagina(hoja: &Elemento) -> Option<(u32, u32)> {
    let (w, h) = pautas_de_hoja::milimetros_del_papel(hoja.extras.papel)?;
    let a = |mm: f64| (mm * 72.0 / 25.4).round() as u32;
    Some(if pautas_de_hoja::es_horizontal(hoja) {
        (a(h), a(w))
    } else {
        (a(w), a(h))
    })
}

/// **Una hoja con este papel**: su pauta, su tamano y su orientacion, al
/// ancho de su papel (`conPapel`). La esquina de arriba a la izquierda se
/// queda donde estaba.
pub fn con_papel(hoja: &mut Elemento, papel: &PapelDelCuaderno) {
    let tumbada =
        papel.horizontal && pautas_de_hoja::milimetros_del_papel(Some(papel.tamano)).is_some();
    let ancho = ancho_de_hoja_nueva(papel.tamano, tumbada);
    pautas_de_hoja::poner(hoja, papel.tipo);
    hoja.extras.papel = Some(papel.tamano);
    hoja.extras.orientacion = tumbada.then(|| ORIENTACION_HORIZONTAL.to_string());
    hoja.ancho = ancho;
    hoja.alto = ancho * proporcion_de_la_hoja(papel.tamano, tumbada);
}

/// El papel que lleva ahora una hoja, para abrir el selector con el puesto
/// (`papelDeLaHoja`): sin hoja, el de fabrica. `fondo` es el papel del
/// lienzo.
pub fn papel_de_la_hoja(hoja: Option<&Elemento>, fondo: ColorRgba) -> PapelDelCuaderno {
    PapelDelCuaderno {
        tipo: hoja.map_or(TipoPauta::Cuadros, pautas_de_hoja::tipo_de),
        tamano: hoja.and_then(|h| h.extras.papel).unwrap_or(TamanoPapel::A4),
        horizontal: hoja.is_some_and(pautas_de_hoja::es_horizontal),
        color: Some(fondo),
    }
}

/// **El papel de unas hojas** (`ids`, o todas con `None`): pauta, tamano y
/// orientacion (`cambiarPapelDeHojas`). Si cambia el tamano, las hojas se
/// vuelven a poner en fila, cada una con lo suyo (lo escrito se queda donde
/// estaba respecto de la esquina de arriba de su hoja). El color no: es de
/// la escena (`Escena::poner_fondo`). Un paso de deshacer; `true` si cambio
/// algo.
pub fn cambiar_papel(escena: &mut Escena, papel: &PapelDelCuaderno, ids: Option<&[u64]>) -> bool {
    let hojas: Vec<u64> = paginas(&escena.elementos).iter().map(|h| h.id).collect();
    let cambian: Vec<(u64, Elemento)> = hojas
        .iter()
        .filter(|id| ids.is_none_or(|i| i.contains(id)))
        .filter_map(|id| {
            let antes = escena.buscar(*id)?;
            let mut nueva = antes.clone();
            con_papel(&mut nueva, papel);
            let igual = nueva.ancho == antes.ancho
                && nueva.alto == antes.alto
                && nueva.extras == antes.extras;
            (!igual).then_some((*id, nueva))
        })
        .collect();
    if cambian.is_empty() {
        return false;
    }
    let abierto_aqui = escena.paso_abierto();
    escena.abrir_paso();
    let inicio = hojas.first().and_then(|id| escena.buscar(*id)).map(|h| {
        let (x1, y1, _, _) = h.caja();
        Punto2::nuevo(x1, y1)
    });
    // Lo de cada hoja se busca con la caja de antes: primero se ponen en
    // fila con su tamano nuevo (moviendo lo suyo) y luego se les cambia.
    if let Some(desde) = inicio {
        let nuevas: Vec<Elemento> = hojas
            .iter()
            .filter_map(|id| {
                cambian
                    .iter()
                    .find(|(c, _)| c == id)
                    .map(|(_, e)| e.clone())
                    .or_else(|| escena.buscar(*id).cloned())
            })
            .collect();
        let refs: Vec<&Elemento> = nuevas.iter().collect();
        let movimientos = reapilar(&refs, desde);
        mover_con_lo_suyo(escena, &movimientos);
    }
    for (id, nueva) in cambian {
        escena.apuntar_edicion(id);
        if let Some(e) = escena.buscar_mut(id) {
            let (x, y) = (e.x, e.y);
            *e = Elemento { x, y, ..nueva };
            e.tocar();
        }
    }
    if !abierto_aqui {
        escena.cerrar_paso();
    }
    true
}

/// **Una hoja nueva justo debajo de `id`** (la que se esta mirando), con su
/// mismo papel; las de debajo bajan con lo suyo (`insertarHojaDebajo`). Su
/// id, o `None` si `id` no es una hoja.
pub fn insertar_hoja_debajo(escena: &mut Escena, id: u64) -> Option<u64> {
    let hojas: Vec<u64> = paginas(&escena.elementos).iter().map(|h| h.id).collect();
    let i = hojas.iter().position(|h| *h == id)?;
    let modelo = escena.buscar(id)?.clone();
    let abierto_aqui = escena.paso_abierto();
    escena.abrir_paso();
    // Primero bajan las de debajo, con lo suyo; luego entra la nueva en el
    // hueco: asi lo de la de debajo no se confunde con la nueva.
    let alto = modelo.alto.abs() + HUECO_ENTRE_HOJAS;
    let bajan: Vec<(u64, f32, f32)> = hojas[i + 1..].iter().map(|h| (*h, 0.0, alto)).collect();
    mover_con_lo_suyo(escena, &bajan);
    let nueva = Elemento {
        id: 0,
        y: modelo.y + modelo.alto.abs() + HUECO_ENTRE_HOJAS,
        figura: Figura::Marco {
            nombre: String::new(),
        },
        grupos: Vec::new(),
        enlace: None,
        borrado: false,
        version: 0,
        extras: crate::elemento::Extras {
            papel: modelo.extras.papel,
            pauta: modelo.extras.pauta,
            tipo_de_pauta: modelo.extras.tipo_de_pauta.clone(),
            orientacion: modelo.extras.orientacion.clone(),
            ..crate::elemento::Extras::default()
        },
        ..modelo
    };
    let nueva = escena.anadir(nueva);
    if !abierto_aqui {
        escena.cerrar_paso();
    }
    Some(nueva)
}

/// **La hoja que se esta mirando**: la que tiene mas alto a la vista entre
/// `arriba` y `abajo` (en el mundo); si no se ve ninguna, la mas cercana
/// (`hojaALaVista`). Indice en `hojas`, o `None` sin hojas.
pub fn hoja_a_la_vista(hojas: &[&Elemento], arriba: f32, abajo: f32) -> Option<usize> {
    let mut mejor = None;
    let mut visto = 0.0f32;
    for (i, h) in hojas.iter().enumerate() {
        let (_, y1, _, y2) = h.caja();
        let v = y2.min(abajo) - y1.max(arriba);
        if v > visto {
            visto = v;
            mejor = Some(i);
        }
    }
    if mejor.is_some() {
        return mejor;
    }
    let centro = (arriba + abajo) / 2.0;
    (0..hojas.len()).min_by(|a, b| {
        let d = |i: usize| {
            let (_, y1, _, y2) = hojas[i].caja();
            ((y1 + y2) / 2.0 - centro).abs()
        };
        d(*a).total_cmp(&d(*b))
    })
}

/// **Un marco suelto en la columna de las hojas es una hoja** (el usuario,
/// 25-dic-2026: una hoja sin papel, con la raya azul, encima de la buena): del
/// mismo ancho y en el mismo sitio de lado que una con papel, coge el suyo.
/// Los demas marcos no se tocan. `true` si adopto alguno.
fn adoptar_marcos(escena: &mut Escena) -> bool {
    let hojas: Vec<Elemento> = paginas(&escena.elementos).into_iter().cloned().collect();
    let iguales = |a: &Elemento, b: &Elemento| {
        let (ax0, _, ax1, _) = a.caja();
        let (bx0, _, bx1, _) = b.caja();
        let margen = (bx1 - bx0) * 0.02;
        (ax0 - bx0).abs() <= margen && (ax1 - bx1).abs() <= margen
    };
    let nuevas: Vec<(u64, Elemento)> = escena
        .elementos
        .iter()
        .filter(|e| marco::es_marco(e) && !e.borrado && e.extras.papel.is_none())
        .filter_map(|e| hojas.iter().find(|h| iguales(e, h)).map(|h| (e.id, h.clone())))
        .collect();
    for (id, como) in &nuevas {
        if let Some(e) = escena.buscar_mut(*id) {
            e.extras.papel = como.extras.papel;
            e.extras.pauta = como.extras.pauta;
            e.extras.tipo_de_pauta = como.extras.tipo_de_pauta.clone();
            e.extras.orientacion = como.extras.orientacion.clone();
            e.tocar();
        }
    }
    !nuevas.is_empty()
}

/// **Lo que se hace al abrir un cuaderno** (`normalizarCuaderno`): sus hojas
/// clavadas, sin girar y en fila con el hueco de ahora, cada una con lo suyo.
/// Es la migracion de los cuadernos de antes y no cambia nada en uno que ya
/// este bien. No entra en el historial: no es algo que haya hecho el
/// usuario. `true` si cambio algo.
pub fn normalizar(escena: &mut Escena) -> bool {
    let adoptadas = adoptar_marcos(escena);
    let hojas: Vec<u64> = paginas(&escena.elementos).iter().map(|h| h.id).collect();
    let Some(inicio) = hojas.first().and_then(|id| escena.buscar(*id)) else {
        return false;
    };
    let (x1, y1, _, _) = inicio.caja();
    let refs: Vec<&Elemento> = hojas.iter().filter_map(|id| escena.buscar(*id)).collect();
    let movimientos = reapilar(&refs, Punto2::nuevo(x1, y1));
    let mut de: Vec<(u64, f32, f32)> = Vec::new();
    for &(id, dx, dy) in &movimientos {
        de.push((id, dx, dy));
        if let Some(h) = escena.buscar(id) {
            for e in contenido_propio(&escena.elementos, h) {
                if !de.iter().any(|(x, _, _)| *x == e) {
                    de.push((e, dx, dy));
                }
            }
        }
    }
    let mut cambio = adoptadas || !de.is_empty();
    for (id, dx, dy) in de {
        if let Some(e) = escena.buscar_mut(id) {
            e.mover(dx, dy);
            e.tocar();
        }
    }
    for id in hojas {
        if let Some(h) = escena.buscar_mut(id)
            && (!h.bloqueado || h.angulo != 0.0)
        {
            h.bloqueado = true;
            h.angulo = 0.0;
            h.tocar();
            cambio = true;
        }
    }
    cambio
}

/// **La camara con la hoja de ancho** (`encajarHojaAlAncho`): la hoja llena
/// el ancho de la vista con medio hueco a cada lado y su canto de arriba
/// medio hueco por debajo del borde. `ancho_vista` en pixeles logicos.
pub fn camara_al_ancho(hoja: &Elemento, ancho_vista: f32) -> Camara {
    let (x1, y1, x2, _) = hoja.caja();
    let ancho = (x2 - x1).max(1.0);
    let margen = HUECO_ENTRE_HOJAS / 2.0;
    let zoom = (ancho_vista / (ancho + margen * 2.0)).clamp(0.05, 4.0);
    Camara {
        x: x1 - (ancho_vista / zoom - ancho) / 2.0,
        y: y1 - margen,
        zoom,
    }
}

/// **La camara con la hoja entera** a la vista (`encajarHojaEntera`), con un
/// hueco de margen.
pub fn camara_hoja_entera(hoja: &Elemento, ancho_vista: f32, alto_vista: f32) -> Camara {
    Camara::encajar(hoja.caja(), ancho_vista, alto_vista, HUECO_ENTRE_HOJAS)
}

/// **La camara que va a la hoja `i`** sin cambiar el aumento: su canto de
/// arriba medio hueco por debajo del borde, y centrada de lado si cabe (lo
/// de Re Pag / Av Pag de un visor de PDF).
pub fn camara_en_la_hoja(hoja: &Elemento, camara: &Camara, ancho_vista: f32) -> Camara {
    let (x1, y1, x2, _) = hoja.caja();
    let zoom = camara.zoom.max(1e-4);
    let ancho_mundo = ancho_vista / zoom;
    let x = if x2 - x1 <= ancho_mundo {
        (x1 + x2) / 2.0 - ancho_mundo / 2.0
    } else {
        camara.x
    };
    Camara {
        x,
        y: y1 - HUECO_ENTRE_HOJAS / 2.0,
        zoom,
    }
}

/// **La mesa del cuaderno** (`colorDeLaMesa`): el papel un poco mas oscuro
/// —como la mesa gris de un visor de PDF, para que las hojas se lean como
/// hojas— o mas hundido de noche.
pub fn color_de_la_mesa(papel: ColorRgba) -> ColorRgba {
    let noche = crate::escena::es_papel_de_noche(papel);
    let (hacia, t) = if noche {
        (ColorRgba::opaco(0.0, 0.0, 0.0), 0.45)
    } else {
        (color_rgb(0x7C8594), 0.22)
    };
    let m = |a: f32, b: f32| a + (b - a) * t;
    ColorRgba::opaco(
        m(papel.r, hacia.r),
        m(papel.g, hacia.g),
        m(papel.b, hacia.b),
    )
}

/// **Donde va el boton «+ Añadir hoja»**: centrado y un poco por debajo de la
/// ultima hoja, en el mundo (el punto de arriba en el centro). `None` sin
/// hojas.
pub fn sitio_del_boton_anadir(elementos: &[Elemento]) -> Option<Punto2> {
    let p = paginas(elementos);
    let u = p.last()?;
    let (x1, _, x2, y2) = u.caja();
    Some(Punto2::nuevo((x1 + x2) / 2.0, y2))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Un marco sin papel en la columna de las hojas pasa a ser una; uno de
    /// otro ancho, no.
    #[test]
    fn un_marco_del_ancho_de_las_hojas_es_una_hoja() {
        let mut escena = Escena::nueva();
        let hoja = anadir_hoja(&mut escena, Punto2::nuevo(0.0, 0.0));
        let suya = escena.buscar(hoja).unwrap().clone();
        let mut marco = suya.clone();
        marco.id = 0;
        marco.extras.papel = None;
        marco.y -= marco.alto + 5.0;
        let suelto = escena.anadir(marco.clone());
        marco.ancho *= 0.5;
        marco.y += 5000.0;
        let otro = escena.anadir(marco);
        assert_eq!(paginas(&escena.elementos).len(), 1);
        assert!(normalizar(&mut escena));
        let ids: Vec<u64> = paginas(&escena.elementos).iter().map(|h| h.id).collect();
        assert_eq!(ids, vec![suelto, hoja], "la de arriba es la primera");
        assert!(escena.buscar(otro).unwrap().extras.papel.is_none());
        assert!(!normalizar(&mut escena), "la segunda vez ya esta bien");
    }

    /// 21-nov-2026: el cuaderno nuevo es el del movil y vuelve igual del
    /// disco (las claves que el PC no pinta se conservan al guardar).
    #[test]
    fn un_cuaderno_nuevo_nace_con_su_hoja_a4_y_las_claves_del_movil() {
        let l = cuaderno_nuevo();
        assert!(es_cuaderno(&l));
        let escena = crate::excalidraw::a_escena(&l);
        let hojas = paginas(&escena.elementos);
        assert_eq!(hojas.len(), 1, "una hoja");
        let h = hojas[0];
        assert_eq!(h.extras.papel, Some(TamanoPapel::A4));
        assert_eq!(h.extras.pauta, PautaHoja::Cuadros);
        assert_eq!(h.ancho, ANCHO_DE_LA_HOJA);
        assert!(h.alto > h.ancho, "vertical");
        let json = crate::excalidraw::escribir(&l);
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["disposicion"], "cuaderno");
        assert_eq!(v["cuadricula"], "cuadros");
        assert_eq!(v["cuadriculaAlExportar"], true);
        assert!(!json.contains("\"excalidraw.com\""), "nada de otra app");
        // Vuelve del disco igual.
        let vuelta = crate::excalidraw::leer(&json).unwrap();
        assert!(es_cuaderno(&vuelta));
        let guardado =
            crate::excalidraw::con_escena(&vuelta, &crate::excalidraw::a_escena(&vuelta));
        assert!(es_cuaderno(&guardado));
        // Caso negativo: un lienzo de siempre no es cuaderno.
        assert!(!es_cuaderno(&crate::excalidraw::Lienzo::vacio()));
    }

    fn cuaderno(n: usize) -> Escena {
        let mut e = Escena::nueva();
        for _ in 0..n {
            anadir_hoja(&mut e, Punto2::nuevo(0.0, 0.0));
        }
        e
    }

    fn trazo(escena: &mut Escena, x: f32, y: f32) -> u64 {
        escena.anadir(Elemento {
            figura: Figura::Rectangulo,
            x,
            y,
            ancho: 40.0,
            alto: 40.0,
            ..Elemento::default()
        })
    }

    fn ys(e: &Escena) -> Vec<f32> {
        paginas(&e.elementos).iter().map(|h| h.y).collect()
    }

    #[test]
    fn las_hojas_nacen_en_fila_a4_cuadriculadas_y_mas_juntas() {
        let e = cuaderno(3);
        let p = paginas(&e.elementos);
        assert_eq!(p.len(), 3);
        let alto = ANCHO_DE_LA_HOJA * TamanoPapel::A4.proporcion();
        assert!((p[0].alto - alto).abs() < 1e-3);
        assert!((p[1].y - (p[0].y + alto + 24.0)).abs() < 1e-3);
        assert!(p.iter().all(|h| h.extras.pauta == PautaHoja::Cuadros));
        assert_eq!(numero(&e.elementos, p[2].id), Some((3, 3)));
    }

    #[test]
    fn bajar_una_hoja_se_lleva_lo_suyo_y_deshacer_lo_devuelve() {
        let mut e = cuaderno(3);
        let p: Vec<(u64, f32)> = paginas(&e.elementos).iter().map(|h| (h.id, h.y)).collect();
        let suyo = trazo(&mut e, 100.0, p[0].1 + 100.0);
        let antes = ys(&e);
        assert!(mover_hoja(&mut e, p[0].0, 1));
        // La primera es ahora la segunda, y su trazo fue con ella.
        assert_eq!(numero(&e.elementos, p[0].0), Some((2, 3)));
        let h = e.buscar(p[0].0).unwrap().y;
        let t = e.buscar(suyo).unwrap().y;
        assert!((t - h - 100.0).abs() < 1e-3);
        // En fila: mismas posiciones que antes, otro orden.
        assert!(ys(&e).iter().zip(&antes).all(|(a, b)| (a - b).abs() < 1e-2));
        assert!(e.deshacer());
        assert_eq!(numero(&e.elementos, p[0].0), Some((1, 3)));
        assert!((e.buscar(suyo).unwrap().y - (p[0].1 + 100.0)).abs() < 1e-3);
        // Caso negativo: la primera no sube mas.
        assert!(!mover_hoja(&mut e, p[0].0, -1));
    }

    #[test]
    fn quitar_una_hoja_borra_lo_suyo_y_cierra_el_hueco_pero_no_la_ultima() {
        let mut e = cuaderno(3);
        let p: Vec<(u64, f32)> = paginas(&e.elementos).iter().map(|h| (h.id, h.y)).collect();
        let suyo = trazo(&mut e, 100.0, p[1].1 + 50.0);
        let de_la_tercera = trazo(&mut e, 100.0, p[2].1 + 50.0);
        assert!(quitar_hoja(&mut e, p[1].0));
        assert!(e.buscar(suyo).unwrap().borrado);
        assert_eq!(paginas(&e.elementos).len(), 2);
        // La tercera sube a donde estaba la segunda, con lo suyo.
        assert!((e.buscar(p[2].0).unwrap().y - p[1].1).abs() < 1e-3);
        assert!((e.buscar(de_la_tercera).unwrap().y - (p[1].1 + 50.0)).abs() < 1e-3);
        assert!(e.deshacer());
        assert!(!e.buscar(suyo).unwrap().borrado);
        assert_eq!(paginas(&e.elementos).len(), 3);
        // Caso negativo: con una sola, no se quita.
        let mut uno = cuaderno(1);
        let id = paginas(&uno.elementos)[0].id;
        assert!(!quitar_hoja(&mut uno, id));
    }

    #[test]
    fn el_papel_pasa_a_una_hoja_o_a_todas_y_la_siguiente_lo_hereda() {
        let mut e = cuaderno(2);
        let p: Vec<u64> = paginas(&e.elementos).iter().map(|h| h.id).collect();
        assert!(poner_pauta(&mut e, Some(p[0]), TipoPauta::Tianzige));
        assert_eq!(
            pautas_de_hoja::tipo_de(e.buscar(p[0]).unwrap()),
            TipoPauta::Tianzige
        );
        assert_eq!(
            pautas_de_hoja::tipo_de(e.buscar(p[1]).unwrap()),
            TipoPauta::Cuadros
        );
        assert!(poner_pauta(&mut e, None, TipoPauta::Caligrafia4));
        assert!(
            !poner_pauta(&mut e, None, TipoPauta::Caligrafia4),
            "ya estaba"
        );
        let nueva = anadir_hoja(&mut e, Punto2::nuevo(0.0, 0.0));
        assert_eq!(
            pautas_de_hoja::tipo_de(e.buscar(nueva).unwrap()),
            TipoPauta::Caligrafia4
        );
        assert!(e.deshacer() && e.deshacer());
        assert_eq!(
            pautas_de_hoja::tipo_de(e.buscar(p[1]).unwrap()),
            TipoPauta::Cuadros
        );
    }

    #[test]
    fn la_pauta_fina_viaja_en_el_excalidraw_y_una_desconocida_se_conserva() {
        use crate::excalidraw::{Lienzo, a_escena, con_escena, escribir, leer};
        let mut e = cuaderno(1);
        let id = paginas(&e.elementos)[0].id;
        poner_pauta(&mut e, Some(id), TipoPauta::Mizige);
        let texto = escribir(&con_escena(&Lienzo::vacio(), &e));
        assert!(
            texto.contains("\"tipoDePauta\": \"mizige\"")
                || texto.contains("\"tipoDePauta\":\"mizige\"")
        );
        assert!(
            texto.contains("\"pauta\": \"cuadros\"") || texto.contains("\"pauta\":\"cuadros\"")
        );
        let vuelta = a_escena(&leer(&texto).unwrap());
        let h = paginas(&vuelta.elementos)[0];
        assert_eq!(pautas_de_hoja::tipo_de(h), TipoPauta::Mizige);
        // Una de un PinDesk mas nuevo: se pinta la de siempre y se conserva.
        let otra = texto.replace("mizige", "espiral");
        let l = leer(&otra).unwrap();
        let vuelta = a_escena(&l);
        let h = paginas(&vuelta.elementos)[0];
        assert_eq!(pautas_de_hoja::tipo_de(h), TipoPauta::Cuadros);
        assert!(escribir(&con_escena(&l, &vuelta)).contains("espiral"));
        // Volver a una de siempre la quita del fichero.
        let mut e2 = vuelta.clone();
        poner_pauta(&mut e2, None, TipoPauta::Rayada);
        assert!(!escribir(&con_escena(&l, &e2)).contains("tipoDePauta"));
    }

    #[test]
    fn la_fila_va_centrada_sobre_la_primera() {
        let mut a = Elemento {
            id: 1,
            ancho: 820.0,
            alto: 1160.0,
            figura: Figura::Marco {
                nombre: String::new(),
            },
            ..Elemento::default()
        };
        a.extras.papel = Some(TamanoPapel::A4);
        let mut b = a.clone();
        b.id = 2;
        b.x = 300.0;
        b.y = 5000.0;
        b.ancho = 400.0;
        let m = reapilar(&[&a, &b], Punto2::nuevo(0.0, 0.0));
        assert_eq!(m.len(), 1, "la primera ya esta");
        let (_, dx, dy) = m[0];
        assert!((300.0 + dx - 210.0).abs() < 1e-3, "centrada");
        assert!((5000.0 + dy - (1160.0 + 24.0)).abs() < 1e-3);
    }

    // ---------------------------------------------------------------------
    // El papel del cuaderno (11-dic-2026)
    // ---------------------------------------------------------------------

    fn cerca(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.05
    }

    #[test]
    fn las_medidas_del_papel_son_las_de_verdad_a_la_escala_del_a4() {
        // A4 de pie: 820 de ancho (210 mm), 297/210 de alto.
        assert!(cerca(ancho_de_hoja_nueva(TamanoPapel::A4, false), 820.0));
        assert!(cerca(
            820.0 * proporcion_de_la_hoja(TamanoPapel::A4, false),
            1159.71
        ));
        // Tumbado: 297 mm de ancho a la misma escala, y el alto es el ancho
        // de pie.
        let w = ancho_de_hoja_nueva(TamanoPapel::A4, true);
        assert!(cerca(w, 1159.71));
        assert!(cerca(
            w * proporcion_de_la_hoja(TamanoPapel::A4, true),
            820.0
        ));
        // A5 mas pequeno que el A4, como en la mesa; carta un pelo mas ancha.
        assert!(cerca(ancho_de_hoja_nueva(TamanoPapel::A5, false), 577.9));
        assert!(cerca(
            ancho_de_hoja_nueva(TamanoPapel::Carta, false),
            843.04
        ));
        // Sin medida no se tumba.
        assert_eq!(
            proporcion_de_la_hoja(TamanoPapel::Cuadrada, true),
            TamanoPapel::Cuadrada.proporcion()
        );
        assert_eq!(ancho_de_hoja_nueva(TamanoPapel::Cuadrada, false), 820.0);
        // La pagina del PDF en puntos.
        let mut h = Elemento {
            figura: Figura::Marco {
                nombre: String::new(),
            },
            ..Elemento::default()
        };
        let papel = |tamano, horizontal| PapelDelCuaderno {
            tamano,
            horizontal,
            ..PapelDelCuaderno::default()
        };
        con_papel(&mut h, &papel(TamanoPapel::A4, false));
        assert_eq!(puntos_de_la_pagina(&h), Some((595, 842)));
        con_papel(&mut h, &papel(TamanoPapel::A4, true));
        assert_eq!(puntos_de_la_pagina(&h), Some((842, 595)));
        assert_eq!(h.extras.orientacion.as_deref(), Some("horizontal"));
        con_papel(&mut h, &papel(TamanoPapel::Carta, false));
        assert_eq!(puntos_de_la_pagina(&h), Some((612, 792)));
        assert_eq!(h.extras.orientacion, None);
        // Caso negativo: una cuadrada no tiene pagina con medida.
        h.extras.papel = Some(TamanoPapel::Cuadrada);
        assert_eq!(puntos_de_la_pagina(&h), None);
    }

    /// Los cuadros miden 5 mm de la hoja: 19,52 de escena en un A4 de 820,
    /// una fuerte cada cinco; de pie y tumbada, lo mismo.
    #[test]
    fn el_paso_de_la_cuadricula_es_de_5_mm_y_el_renglon_de_8() {
        use crate::pautas_de_hoja::{ClaseRaya, pauta_de_la_hoja};
        for horizontal in [false, true] {
            let mut h = Elemento {
                figura: Figura::Marco {
                    nombre: String::new(),
                },
                ..Elemento::default()
            };
            con_papel(
                &mut h,
                &PapelDelCuaderno {
                    horizontal,
                    ..PapelDelCuaderno::default()
                },
            );
            let mm = pautas_de_hoja::milimetro_de(&h);
            assert!((mm - 820.0 / 210.0).abs() < 1e-3, "{horizontal}: {mm}");
            let rayas = pauta_de_la_hoja(&h, f64::INFINITY);
            let mut xs: Vec<(f64, ClaseRaya)> = rayas
                .iter()
                .filter(|r| r.a.0 == r.b.0 && r.radio == 0.0)
                .map(|r| (r.a.0, r.clase))
                .collect();
            xs.sort_by(|a, b| a.0.total_cmp(&b.0));
            assert!(xs.len() > 20);
            for w in xs.windows(2) {
                assert!((w[1].0 - w[0].0 - 5.0 * mm).abs() < 1e-3);
            }
            // La primera a 5 mm del canto; la quinta, fuerte.
            assert!((xs[0].0 - (h.x as f64 + 5.0 * mm)).abs() < 1e-3);
            assert_eq!(xs[4].1, ClaseRaya::Fuerte);
            assert_ne!(xs[3].1, ClaseRaya::Fuerte);
            // A lo ancho caben las que caben: 42 cuadros de pie, 59 tumbada.
            let cuadros = if horizontal { 59 } else { 42 };
            assert!(
                xs.len() == cuadros - 1 || xs.len() == cuadros,
                "{}",
                xs.len()
            );
        }
        // Rayas de 8 mm con su margen rojo a 25 mm.
        let mut h = Elemento {
            figura: Figura::Marco {
                nombre: String::new(),
            },
            ..Elemento::default()
        };
        con_papel(
            &mut h,
            &PapelDelCuaderno {
                tipo: TipoPauta::Rayada,
                ..PapelDelCuaderno::default()
            },
        );
        let mm = pautas_de_hoja::milimetro_de(&h);
        let rayas = pauta_de_la_hoja(&h, f64::INFINITY);
        let margen: Vec<_> = rayas
            .iter()
            .filter(|r| r.clase == ClaseRaya::Margen)
            .collect();
        assert_eq!(margen.len(), 1);
        assert!((margen[0].a.0 - 25.0 * mm).abs() < 1e-3);
        let mut ys: Vec<f64> = rayas
            .iter()
            .filter(|r| r.clase == ClaseRaya::Fina)
            .map(|r| r.a.1)
            .collect();
        ys.sort_by(f64::total_cmp);
        assert!((ys[1] - ys[0] - 8.0 * mm).abs() < 1e-3);
        // Caso negativo: la lisa no tiene ni una raya.
        pautas_de_hoja::poner(&mut h, TipoPauta::Lisa);
        assert!(pauta_de_la_hoja(&h, f64::INFINITY).is_empty());
    }

    /// Un cuaderno como el que escribe Android (`ExcalidrawStore.guardar`:
    /// la `Scene` entera, sin `appState`): se lee con su papel y, sin
    /// tocarlo, se escribe igual; cambiado, con las claves de Android.
    #[test]
    fn el_cuaderno_de_android_se_lee_y_se_escribe_con_sus_claves() {
        use crate::excalidraw::{a_escena, con_escena, escribir, leer};
        let android = r##"{
  "elements": [
    {"id": "hojaA", "type": "frame", "x": 0.0, "y": 0.0, "width": 820.0,
     "height": 579.81, "angle": 0.0, "strokeColor": "#1e1e1e",
     "backgroundColor": "transparent", "fillStyle": "solid", "strokeWidth": 2.0,
     "strokeStyle": "solid", "roughness": 1, "opacity": 100, "groupIds": [],
     "seed": 1, "version": 3, "versionNonce": 7, "isDeleted": false,
     "locked": true, "updated": 1765400000000, "papel": "a5", "pauta": "rayada",
     "tipoDePauta": "cornell", "orientacion": "horizontal"},
    {"id": "hojaB", "type": "frame", "x": 0.0, "y": 603.81, "width": 820.0,
     "height": 579.81, "angle": 0.0, "strokeColor": "#1e1e1e",
     "backgroundColor": "transparent", "fillStyle": "solid", "strokeWidth": 2.0,
     "strokeStyle": "solid", "roughness": 1, "opacity": 100, "groupIds": [],
     "seed": 2, "version": 1, "versionNonce": 8, "isDeleted": false,
     "locked": true, "updated": 1765400000000, "papel": "a5", "pauta": "puntos",
     "orientacion": "horizontal"}
  ],
  "backgroundColor": "#fdf6e3",
  "disposicion": "cuaderno",
  "cuadricula": "rayas",
  "cuadriculaAlExportar": true
}"##;
        let l = leer(android).unwrap();
        assert!(es_cuaderno(&l));
        let escena = a_escena(&l);
        assert_eq!(escena.fondo, color_rgb(0xFDF6E3));
        let p = paginas(&escena.elementos);
        assert_eq!(p.len(), 2);
        assert_eq!(pautas_de_hoja::tipo_de(p[0]), TipoPauta::Cornell);
        assert_eq!(pautas_de_hoja::tipo_de(p[1]), TipoPauta::Puntos);
        assert!(
            p.iter()
                .all(|h| pautas_de_hoja::es_horizontal(h) && h.bloqueado)
        );
        // A5 tumbado: 210 mm de ancho.
        assert!((pautas_de_hoja::milimetro_de(p[0]) - 820.0 / 210.0).abs() < 1e-3);
        let papel = papel_de_la_hoja(Some(p[0]), escena.fondo);
        assert_eq!(papel.tamano, TamanoPapel::A5);
        assert!(papel.horizontal);
        // Sin tocar, nada cambia (ni se le inventa un `appState`).
        let igual = escribir(&con_escena(&l, &escena));
        assert_eq!(igual, escribir(&l));
        assert!(!igual.contains("appState"));
        // La segunda a A4 de pie y cuadros: las claves de Android.
        let mut e = escena.clone();
        let id = p[1].id;
        assert!(cambiar_papel(
            &mut e,
            &PapelDelCuaderno::default(),
            Some(&[id])
        ));
        let v: serde_json::Value = serde_json::from_str(&escribir(&con_escena(&l, &e))).unwrap();
        let b = v["elements"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["id"] == "hojaB")
            .unwrap();
        assert_eq!(b["papel"], "a4");
        assert_eq!(b["pauta"], "cuadros");
        assert!(b.get("orientacion").is_none(), "de pie: sin la clave");
        assert!(b.get("tipoDePauta").is_none());
        assert_eq!(b["locked"], true);
        assert!((b["width"].as_f64().unwrap() - 820.0).abs() < 0.01);
        let a = v["elements"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["id"] == "hojaA")
            .unwrap();
        assert_eq!(a["tipoDePauta"], "cornell");
        assert_eq!(a["orientacion"], "horizontal");
        assert_eq!(v["disposicion"], "cuaderno");
        // Caso negativo: una orientacion que no se conoce se conserva.
        let raro = android.replacen("\"horizontal\"", "\"diagonal\"", 1);
        let l2 = leer(&raro).unwrap();
        let e2 = a_escena(&l2);
        assert!(!pautas_de_hoja::es_horizontal(paginas(&e2.elementos)[0]));
        assert!(escribir(&con_escena(&l2, &e2)).contains("diagonal"));
    }

    #[test]
    fn un_cuaderno_nuevo_lleva_el_papel_elegido_como_el_de_android() {
        let papel = PapelDelCuaderno {
            tipo: TipoPauta::Pentagrama,
            tamano: TamanoPapel::A5,
            horizontal: true,
            color: Some(color_rgb(0xFDF6E3)),
        };
        let l = cuaderno_nuevo_con(&papel);
        let v: serde_json::Value = serde_json::from_str(&crate::excalidraw::escribir(&l)).unwrap();
        assert_eq!(v["disposicion"], "cuaderno");
        assert_eq!(v["cuadricula"], "rayas", "el pentagrama va a rayas");
        assert_eq!(v["cuadriculaAlExportar"], true);
        assert_eq!(v["backgroundColor"], "#fdf6e3");
        assert!(v.get("appState").is_none(), "como la Scene del movil");
        let h = &v["elements"][0];
        assert_eq!(h["type"], "frame");
        assert_eq!(h["papel"], "a5");
        assert_eq!(h["pauta"], "rayada");
        assert_eq!(h["tipoDePauta"], "pentagrama");
        assert_eq!(h["orientacion"], "horizontal");
        assert_eq!(h["locked"], true);
        assert_eq!(h["x"], 0.0);
        assert_eq!(h["y"], 0.0);
        assert!((h["width"].as_f64().unwrap() - 820.0).abs() < 0.01);
        // La siguiente hoja hereda papel, orientacion y el clavo.
        let mut e = crate::excalidraw::a_escena(&l);
        let otra = anadir_hoja(&mut e, Punto2::nuevo(0.0, 0.0));
        let o = e.buscar(otra).unwrap();
        assert!(pautas_de_hoja::es_horizontal(o));
        assert!(o.bloqueado);
        assert!(o.alto < o.ancho, "tumbada");
        assert_eq!(pautas_de_hoja::tipo_de(o), TipoPauta::Pentagrama);
        // Caso negativo: el de fabrica, de pie, blanco y a cuadros.
        let f: serde_json::Value =
            serde_json::from_str(&crate::excalidraw::escribir(&cuaderno_nuevo())).unwrap();
        assert_eq!(f["backgroundColor"], "#ffffff");
        assert_eq!(f["cuadricula"], "cuadros");
        assert!(f["elements"][0].get("orientacion").is_none());
    }

    #[test]
    fn cambiar_el_papel_a_todas_recoloca_las_hojas_con_lo_suyo_y_se_deshace() {
        let mut e = cuaderno(3);
        let p: Vec<u64> = paginas(&e.elementos).iter().map(|h| h.id).collect();
        let y2 = e.buscar(p[1]).unwrap().y;
        let suyo = trazo(&mut e, 50.0, y2 + 30.0);
        let tumbadas = PapelDelCuaderno {
            tipo: TipoPauta::Hexagonal,
            horizontal: true,
            ..PapelDelCuaderno::default()
        };
        assert!(cambiar_papel(&mut e, &tumbadas, None));
        let h: Vec<&Elemento> = paginas(&e.elementos);
        assert!(h.iter().all(|x| x.ancho > x.alto));
        assert!(
            h.iter()
                .all(|x| pautas_de_hoja::tipo_de(x) == TipoPauta::Hexagonal)
        );
        // En fila con el hueco de siempre, y el trazo fue con su hoja.
        assert!(cerca(h[1].y, h[0].y + h[0].alto + HUECO_ENTRE_HOJAS));
        assert!(cerca(
            e.buscar(suyo).unwrap().y - e.buscar(p[1]).unwrap().y,
            30.0
        ));
        assert!(!cambiar_papel(&mut e, &tumbadas, None), "ya estaba");
        assert!(e.deshacer());
        assert!(paginas(&e.elementos).iter().all(|x| x.alto > x.ancho));
        assert!(cerca(e.buscar(suyo).unwrap().y, y2 + 30.0));
    }

    #[test]
    fn insertar_una_hoja_debajo_baja_las_demas_con_lo_suyo() {
        let mut e = cuaderno(2);
        let p: Vec<u64> = paginas(&e.elementos).iter().map(|h| h.id).collect();
        poner_pauta(&mut e, Some(p[0]), TipoPauta::Tareas);
        let y2 = e.buscar(p[1]).unwrap().y;
        let suyo = trazo(&mut e, 50.0, y2 + 30.0);
        let nueva = insertar_hoja_debajo(&mut e, p[0]).unwrap();
        assert_eq!(numero(&e.elementos, nueva), Some((2, 3)));
        assert_eq!(numero(&e.elementos, p[1]), Some((3, 3)));
        let n = e.buscar(nueva).unwrap();
        assert_eq!(
            pautas_de_hoja::tipo_de(n),
            TipoPauta::Tareas,
            "de la de arriba"
        );
        assert!(cerca(n.y, y2));
        assert!(cerca(
            e.buscar(suyo).unwrap().y - e.buscar(p[1]).unwrap().y,
            30.0
        ));
        assert!(e.deshacer());
        assert_eq!(paginas(&e.elementos).len(), 2);
        // Caso negativo: lo que no es hoja.
        assert_eq!(insertar_hoja_debajo(&mut e, suyo), None);
    }

    #[test]
    fn la_hoja_a_la_vista_es_la_que_mas_se_ve() {
        let e = cuaderno(3);
        let p = paginas(&e.elementos);
        let alto = p[0].alto;
        assert_eq!(hoja_a_la_vista(&p, p[0].y, p[0].y + 400.0), Some(0));
        // Medio de la primera y mas de la segunda.
        let y = p[0].y + alto * 0.7;
        assert_eq!(hoja_a_la_vista(&p, y, y + alto * 0.9), Some(1));
        // Muy abajo: la mas cercana, la ultima.
        assert_eq!(hoja_a_la_vista(&p, 1e6, 1e6 + 10.0), Some(2));
        assert_eq!(hoja_a_la_vista(&[], 0.0, 10.0), None);
    }

    #[test]
    fn normalizar_clava_las_hojas_y_las_pone_en_fila_una_vez() {
        let mut e = cuaderno(2);
        let p: Vec<u64> = paginas(&e.elementos).iter().map(|h| h.id).collect();
        // Una de antes: suelta, girada y lejos.
        e.buscar_mut(p[1]).unwrap().y += 500.0;
        e.buscar_mut(p[1]).unwrap().angulo = 0.3;
        let y = e.buscar(p[1]).unwrap().y;
        let suyo = trazo(&mut e, 60.0, y + 40.0);
        assert!(normalizar(&mut e));
        let h = paginas(&e.elementos);
        assert!(h.iter().all(|x| x.bloqueado && x.angulo == 0.0));
        assert!(cerca(h[1].y, h[0].y + h[0].alto + HUECO_ENTRE_HOJAS));
        assert!(cerca(e.buscar(suyo).unwrap().y - h[1].y, 40.0));
        // Caso negativo: ya bien, no cambia nada.
        assert!(!normalizar(&mut e));
    }

    #[test]
    fn la_camara_pone_la_hoja_de_ancho_y_pasa_de_hoja_sin_cambiar_el_zoom() {
        let e = cuaderno(2);
        let p = paginas(&e.elementos);
        let c = camara_al_ancho(p[0], 1000.0);
        let izq = c.a_pantalla(Punto2::nuevo(p[0].x, p[0].y));
        let der = c.a_pantalla(Punto2::nuevo(p[0].x + p[0].ancho, p[0].y));
        assert!(cerca(izq.x, 1000.0 - der.x), "centrada");
        assert!(cerca(izq.y, HUECO_ENTRE_HOJAS / 2.0 * c.zoom));
        let c2 = camara_en_la_hoja(p[1], &c, 1000.0);
        assert_eq!(c2.zoom, c.zoom);
        assert!(cerca(c2.a_pantalla(Punto2::nuevo(p[1].x, p[1].y)).y, izq.y));
        let entera = camara_hoja_entera(p[0], 1000.0, 600.0);
        assert!(entera.zoom < c.zoom, "entera se ve mas pequena");
    }

    #[test]
    fn la_mesa_es_mas_oscura_que_el_papel_de_dia_y_de_noche() {
        let luz = |c: ColorRgba| 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
        for (_, rgb) in COLORES_DEL_PAPEL {
            let papel = color_rgb(rgb);
            let mesa = color_de_la_mesa(papel);
            assert!(luz(mesa) < luz(papel) || luz(papel) < 0.01, "{rgb:06x}");
        }
        // De dia, una mesa gris clara, no negra.
        assert!(luz(color_de_la_mesa(color_rgb(0xFFFFFF))) > 0.7);
    }
}
