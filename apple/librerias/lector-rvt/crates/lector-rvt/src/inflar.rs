//! Descomprimir los flujos de Revit: miembros gzip sin cola, en paginas.
//!
//! Lo que se sabe del formato (ver `docs/formato-rvt.md`, aprendido de rvt-rs,
//! Apache-2.0):
//!
//! - Revit escribe la cabecera gzip (RFC 1952: `1F 8B 08`, 10 bytes y los
//!   campos opcionales) pero no siempre la cola (CRC32 + ISIZE). Por eso aqui
//!   se salta la cabecera a mano y se descomprime el DEFLATE crudo (RFC 1951);
//!   la cola, si esta, no se exige.
//! - Los flujos `Partitions/*`, `Formats/Latest` y varios `Global/*` se
//!   guardan en paginas de 65 249 bytes: 64 896 de datos y 353 de suma de
//!   comprobacion al final de cada pagina completa. La ultima pagina, corta,
//!   va entera. Hay que quitar esas colas antes de descomprimir.
//! - Un flujo puede llevar varios miembros gzip seguidos (las particiones
//!   llevan de 3 a mas de 900), con una cabecera propia delante.
//!
//! El codigo es nuestro; el DEFLATE lo hace `miniz_oxide` (sin unsafe).

use crate::error::{Error, Resultado};
use miniz_oxide::inflate::TINFLStatus;
use miniz_oxide::inflate::core::{DecompressorOxide, decompress, inflate_flags};

/// La firma de un miembro gzip con DEFLATE.
pub const MAGIA_GZIP: [u8; 3] = [0x1F, 0x8B, 0x08];

/// Bytes guardados de una pagina completa.
pub const PAGINA_GUARDADA: usize = 65_249;
/// Bytes de datos de una pagina completa (el resto es la suma de comprobacion).
pub const PAGINA_DATOS: usize = 64_896;

/// Si el flujo se guarda en paginas con suma de comprobacion.
pub fn va_en_paginas(ruta: &str) -> bool {
    if let Some(resto) = ruta.strip_prefix("Partitions/") {
        return !resto.is_empty() && !resto.contains('/');
    }
    matches!(
        ruta,
        "Formats/Latest"
            | "Global/ContentDocuments"
            | "Global/DocumentIncrementTable"
            | "Global/ElemTable"
            | "Global/History"
            | "Global/Latest"
            | "Global/PartitionTable"
    )
}

/// Quita la cola de cada pagina completa. Sin copias si no hay paginas.
pub fn quitar_colas(guardado: &[u8]) -> std::borrow::Cow<'_, [u8]> {
    let completas = guardado.len() / PAGINA_GUARDADA;
    if completas == 0 {
        return std::borrow::Cow::Borrowed(guardado);
    }
    let mut out = Vec::with_capacity(guardado.len() - completas * (PAGINA_GUARDADA - PAGINA_DATOS));
    for p in guardado.chunks(PAGINA_GUARDADA) {
        if p.len() == PAGINA_GUARDADA {
            out.extend_from_slice(&p[..PAGINA_DATOS]);
        } else {
            out.extend_from_slice(p);
        }
    }
    std::borrow::Cow::Owned(out)
}

/// [`quitar_colas`] sobre el mismo bufer, sin una segunda copia del flujo
/// (una particion guardada son decenas de megas).
pub fn quitar_colas_en(guardado: &mut Vec<u8>) {
    let n = guardado.len();
    if n < PAGINA_GUARDADA {
        return;
    }
    let (mut de, mut a) = (0usize, 0usize);
    while de < n {
        let pagina = (n - de).min(PAGINA_GUARDADA);
        let datos = if pagina == PAGINA_GUARDADA {
            PAGINA_DATOS
        } else {
            pagina
        };
        guardado.copy_within(de..de + datos, a);
        a += datos;
        de += pagina;
    }
    guardado.truncate(a);
}

/// Largo de la cabecera gzip que empieza en `datos[0]`, si la hay.
pub fn largo_cabecera_gzip(datos: &[u8]) -> Option<usize> {
    if datos.get(..3)? != MAGIA_GZIP {
        return None;
    }
    let banderas = *datos.get(3)?;
    if banderas & 0xE0 != 0 {
        return None; // bits reservados: no es una cabecera de verdad
    }
    let mut p = 10usize;
    if banderas & 0x04 != 0 {
        let x = datos.get(p..p + 2)?;
        p += 2 + usize::from(u16::from_le_bytes([x[0], x[1]]));
    }
    for bit in [0x08u8, 0x10] {
        if banderas & bit != 0 {
            p += datos.get(p..)?.iter().position(|&b| b == 0)? + 1;
        }
    }
    if banderas & 0x02 != 0 {
        p += 2;
    }
    (p <= datos.len()).then_some(p)
}

/// El resultado de descomprimir un miembro.
#[derive(Debug)]
pub struct Miembro {
    /// Donde empieza la cabecera gzip en la entrada.
    pub inicio: usize,
    /// Bytes de la entrada que ocupa (cabecera + DEFLATE, sin la cola).
    pub consumido: usize,
    pub datos: Vec<u8>,
    /// El DEFLATE se corto antes de su bloque final.
    pub truncado: bool,
}

/// Descomprime DEFLATE crudo con tope. Devuelve (datos, bytes leidos, truncado).
pub fn inflar_crudo(entrada: &[u8], tope: usize) -> Resultado<(Vec<u8>, usize, bool)> {
    let mut d = Box::<DecompressorOxide>::default();
    let mut out: Vec<u8> = vec![
        0;
        entrada
            .len()
            .saturating_mul(4)
            .clamp(64, 1 << 20)
            .min(tope.max(64))
    ];
    let mut pos_in = 0usize;
    let mut pos_out = 0usize;
    let banderas = inflate_flags::TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF;
    loop {
        let (estado, leidos, escritos) =
            decompress(&mut d, &entrada[pos_in..], &mut out, pos_out, banderas);
        pos_in += leidos;
        pos_out += escritos;
        match estado {
            TINFLStatus::Done => {
                out.truncate(pos_out);
                return Ok((out, pos_in, false));
            }
            TINFLStatus::HasMoreOutput => {
                if out.len() >= tope {
                    return Err(Error::Limite("un miembro descomprime a mas del tope"));
                }
                let nuevo = out.len().saturating_mul(2).min(tope);
                out.resize(nuevo, 0);
            }
            TINFLStatus::NeedsMoreInput | TINFLStatus::FailedCannotMakeProgress => {
                // Se acabo la entrada antes del bloque final: lo que haya sirve.
                out.truncate(pos_out);
                return Ok((out, pos_in, true));
            }
            _ => return Err(Error::Descompresion("DEFLATE invalido")),
        }
    }
}

/// Descomprime el miembro gzip que empieza en `datos[inicio]`.
pub fn inflar_miembro(datos: &[u8], inicio: usize, tope: usize) -> Resultado<Miembro> {
    let resto = datos
        .get(inicio..)
        .ok_or(Error::Descompresion("fuera de la entrada"))?;
    let cab = largo_cabecera_gzip(resto).ok_or(Error::Descompresion("sin cabecera gzip"))?;
    let (d, leidos, truncado) = inflar_crudo(&resto[cab..], tope)?;
    Ok(Miembro {
        inicio,
        consumido: cab + leidos,
        datos: d,
        truncado,
    })
}

/// Busca la siguiente firma gzip desde `desde`.
pub fn buscar_gzip(datos: &[u8], desde: usize) -> Option<usize> {
    let mut i = desde;
    while let Some(rel) = datos.get(i..)?.iter().position(|&b| b == 0x1F) {
        let p = i + rel;
        if datos.get(p..p + 3) == Some(&MAGIA_GZIP[..])
            && largo_cabecera_gzip(&datos[p..]).is_some()
        {
            return Some(p);
        }
        i = p + 1;
    }
    None
}

/// Las posiciones de los miembros de un flujo, sin guardar lo descomprimido.
/// Recorre en orden: despues de cada miembro busca el siguiente desde donde
/// termino (asi una firma falsa dentro de los datos comprimidos no cuenta).
pub fn miembros<F: FnMut(Miembro) -> bool>(
    datos: &[u8],
    tope_miembro: usize,
    tope_total: usize,
    mut cada: F,
) -> Resultado<()> {
    let mut total = 0usize;
    let mut i = 0usize;
    while let Some(p) = buscar_gzip(datos, i) {
        match inflar_miembro(datos, p, tope_miembro) {
            Ok(m) => {
                total = total.saturating_add(m.datos.len());
                if total > tope_total {
                    return Err(Error::Limite("el flujo descomprime a mas del tope"));
                }
                i = p + m.consumido.max(3);
                if !cada(m) {
                    break;
                }
            }
            Err(Error::Limite(q)) => return Err(Error::Limite(q)),
            // Una firma que no era: seguir buscando.
            Err(_) => i = p + 1,
        }
    }
    Ok(())
}

/// Todo el flujo descomprimido, miembro tras miembro, y donde termina cada uno.
pub fn inflar_todo(
    datos: &[u8],
    tope_miembro: usize,
    tope_total: usize,
) -> Resultado<(Vec<u8>, Vec<usize>)> {
    inflar_hasta(datos, tope_miembro, tope_total, |_| None)
}

/// Cuanto se aparta de entrada para lo descomprimido: unas ocho veces lo
/// guardado (una particion descomprime a cinco o seis). Asi el bufer no se
/// muda mientras crece: cada mudanza tiene un momento el viejo y el nuevo, y
/// con cien megas eso es el pico de memoria de toda la lectura. Lo apartado
/// y no escrito no ocupa memoria de verdad; con punteros de 32 bits, donde
/// lo que falta son direcciones, se aparta menos.
fn reserva(guardado: usize, tope_total: usize) -> usize {
    let tope = if cfg!(target_pointer_width = "32") {
        192 << 20
    } else {
        2048 << 20
    };
    guardado.saturating_mul(8).min(tope_total).min(tope)
}

/// Como [`inflar_todo`], pero despues de cada miembro `corte` mira lo que va
/// descomprimido y puede decir hasta donde hace falta: ahi se deja de
/// descomprimir y lo que sobra se quita. (Una particion trae detras del
/// documento los de las familias cargadas, que nadie lee: ver
/// `grafo::cadena::Frontera`.)
pub fn inflar_hasta(
    datos: &[u8],
    tope_miembro: usize,
    tope_total: usize,
    mut corte: impl FnMut(&[u8]) -> Option<usize>,
) -> Resultado<(Vec<u8>, Vec<usize>)> {
    let mut out: Vec<u8> = Vec::new();
    // Si no se puede apartar tanto, crece como siempre.
    let _ = out.try_reserve_exact(reserva(datos.len(), tope_total));
    let mut fines = Vec::new();
    miembros(datos, tope_miembro, tope_total, |m| {
        out.extend_from_slice(&m.datos);
        fines.push(out.len());
        match corte(&out) {
            Some(c) if c <= out.len() => {
                out.truncate(c);
                fines.retain(|f| *f < c);
                fines.push(c);
                false
            }
            _ => true,
        }
    })?;
    if fines.is_empty() {
        return Err(Error::Descompresion(
            "el flujo no tiene ningun miembro gzip",
        ));
    }
    Ok((out, fines))
}

/// Quita las colas de pagina de un flujo que llega **de a trozos**: sabe
/// cuanto mide el flujo entero (la ultima pagina, corta, va entera) y por
/// donde va. Da lo mismo que [`quitar_colas`] sobre el flujo junto.
#[derive(Debug, Clone)]
pub struct ColasEnCorriente {
    /// Paginas completas del flujo (las que llevan cola).
    completas: u64,
    /// Bytes guardados que ya pasaron.
    pos: u64,
}

impl ColasEnCorriente {
    /// Para un flujo de `tam` bytes guardados; `en_paginas` segun
    /// [`va_en_paginas`] (si no va en paginas, no se quita nada).
    pub fn nuevo(tam: u64, en_paginas: bool) -> Self {
        Self {
            completas: if en_paginas {
                tam / PAGINA_GUARDADA as u64
            } else {
                0
            },
            pos: 0,
        }
    }

    /// Agrega a `out` lo de `trozo` (los bytes guardados que siguen) que
    /// no es cola de pagina.
    pub fn limpiar(&mut self, mut trozo: &[u8], out: &mut Vec<u8>) {
        let pg = PAGINA_GUARDADA as u64;
        while !trozo.is_empty() {
            let pagina = self.pos / pg;
            let dentro = (self.pos % pg) as usize;
            if pagina >= self.completas {
                // La ultima, corta: entera.
                out.extend_from_slice(trozo);
                self.pos += trozo.len() as u64;
                return;
            }
            let (n, datos) = if dentro < PAGINA_DATOS {
                ((PAGINA_DATOS - dentro).min(trozo.len()), true)
            } else {
                ((PAGINA_GUARDADA - dentro).min(trozo.len()), false)
            };
            if datos {
                out.extend_from_slice(&trozo[..n]);
            }
            self.pos += n as u64;
            trozo = &trozo[n..];
        }
    }
}

/// Lo que se lee del origen cada vez en [`miembros_en_corriente`].
const TROZO_DE_LECTURA: usize = 256 * 1024;
/// Cuanto guardado hay que tener por delante de un miembro para probarlo
/// (salvo que el flujo se acabe): un miembro de Revit descomprime a 128 KB
/// como mucho, asi que casi nunca hay que volver a intentarlo con mas.
const MARGEN_DE_MIEMBRO: usize = 512 * 1024;

/// Como [`miembros`], con el flujo guardado llegando **de a trozos**: `mas`
/// agrega al bufer los bytes guardados que siguen (ya sin colas de pagina)
/// y devuelve cuantos, 0 al final. Solo se tiene en memoria una ventana del
/// flujo guardado (lo que falta descomprimir de los trozos leidos), no el
/// flujo entero: una particion guardada son decenas de megas. Da los mismos
/// miembros que [`miembros`] sobre el flujo junto (`Miembro::inicio` es la
/// posicion en el flujo entero).
pub fn miembros_en_corriente<F: FnMut(Miembro) -> bool>(
    mut mas: impl FnMut(&mut Vec<u8>) -> Resultado<usize>,
    tope_miembro: usize,
    tope_total: usize,
    mut cada: F,
) -> Resultado<()> {
    let mut ventana: Vec<u8> = Vec::new();
    // Donde cae `ventana[0]` en el flujo entero.
    let mut base = 0usize;
    let mut i = 0usize;
    let mut fin = false;
    let mut total = 0usize;
    // Cuanto pedir la proxima vez que un miembro no quepa en la ventana.
    let mut pedir = MARGEN_DE_MIEMBRO;
    loop {
        // Lo ya pasado, fuera.
        if i >= TROZO_DE_LECTURA {
            ventana.drain(..i);
            base += i;
            i = 0;
        }
        while !fin && ventana.len() - i < pedir {
            if mas(&mut ventana)? == 0 {
                fin = true;
            }
        }
        let Some(p) = buscar_gzip(&ventana, i) else {
            if fin {
                break;
            }
            // Ninguna firma en lo que hay: puede empezar en los ultimos
            // bytes (una cabecera gzip a medias). Se guardan y se lee mas.
            i = ventana.len().saturating_sub(MARGEN_DE_MIEMBRO / 2).max(i);
            pedir = ventana.len() - i + TROZO_DE_LECTURA;
            continue;
        };
        if !fin && ventana.len() - p < pedir.min(MARGEN_DE_MIEMBRO) {
            // Muy cerca del final de la ventana: con mas por delante.
            i = p;
            pedir = MARGEN_DE_MIEMBRO;
            continue;
        }
        match inflar_miembro(&ventana, p, tope_miembro) {
            // Se acabo la ventana, no el flujo: otra vez con el doble.
            Ok(m) if m.truncado && !fin => {
                i = p;
                pedir = (ventana.len() - p).saturating_mul(2).max(MARGEN_DE_MIEMBRO);
            }
            Ok(mut m) => {
                pedir = MARGEN_DE_MIEMBRO;
                total = total.saturating_add(m.datos.len());
                if total > tope_total {
                    return Err(Error::Limite("el flujo descomprime a mas del tope"));
                }
                i = p + m.consumido.max(3);
                m.inicio = base + p;
                if !cada(m) {
                    break;
                }
            }
            Err(Error::Limite(q)) => return Err(Error::Limite(q)),
            // Una firma que no era: seguir buscando.
            Err(_) => {
                pedir = MARGEN_DE_MIEMBRO;
                i = p + 1;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn gzip(datos: &[u8]) -> Vec<u8> {
        let mut v = vec![0x1F, 0x8B, 0x08, 0, 0, 0, 0, 0, 0, 0xFF];
        v.extend(miniz_oxide::deflate::compress_to_vec(datos, 6));
        v
    }

    #[test]
    fn miembros_seguidos_sin_cola() {
        let mut s = vec![0u8; 44];
        s.extend(gzip(b"hola mundo hola mundo"));
        s.extend(gzip(&[7u8; 5000]));
        let (d, fines) = inflar_todo(&s, 1 << 20, 1 << 20).unwrap();
        assert_eq!(fines, vec![21, 5021]);
        assert_eq!(&d[..21], b"hola mundo hola mundo");
    }

    #[test]
    fn se_deja_de_descomprimir_donde_diga_el_corte() {
        let mut s = vec![0u8; 44];
        let partes: Vec<Vec<u8>> = (0..6u8).map(|k| vec![k; 1000]).collect();
        for p in &partes {
            s.extend(gzip(p));
        }
        let entero = inflar_todo(&s, 1 << 20, 1 << 20).unwrap();
        assert_eq!(entero.0.len(), 6000);
        // Sin corte, lo mismo que entero.
        let mut vistos = 0;
        let igual = inflar_hasta(&s, 1 << 20, 1 << 20, |_| {
            vistos += 1;
            None
        })
        .unwrap();
        assert_eq!(igual, entero);
        assert_eq!(vistos, 6);
        // Con corte en 2500 (se sabe al tener 3000): tres miembros y no mas.
        let mut vistos = 0;
        let (d, fines) = inflar_hasta(&s, 1 << 20, 1 << 20, |d| {
            vistos += 1;
            (d.len() >= 2500).then_some(2500)
        })
        .unwrap();
        assert_eq!(vistos, 3);
        assert_eq!(d, entero.0[..2500]);
        assert_eq!(fines, vec![1000, 2000, 2500]);
        // Un corte imposible (mas alla de lo descomprimido) no corta.
        let (d, _) = inflar_hasta(&s, 1 << 20, 1 << 20, |d| Some(d.len() + 1)).unwrap();
        assert_eq!(d.len(), 6000);
        // El tope sigue valiendo.
        assert!(matches!(
            inflar_hasta(&s, 1 << 20, 3500, |_| None),
            Err(Error::Limite(_))
        ));
    }

    /// Los miembros de `s` leidos de a `paso` bytes.
    fn en_corriente(s: &[u8], paso: usize) -> Vec<(usize, usize, Vec<u8>, bool)> {
        let mut pos = 0usize;
        let mut v = Vec::new();
        miembros_en_corriente(
            |out| {
                let n = paso.min(s.len() - pos);
                out.extend_from_slice(&s[pos..pos + n]);
                pos += n;
                Ok(n)
            },
            1 << 22,
            1 << 26,
            |m| {
                v.push((m.inicio, m.consumido, m.datos, m.truncado));
                true
            },
        )
        .unwrap();
        v
    }

    #[test]
    fn en_corriente_da_los_mismos_miembros() {
        // Miembros chicos y grandes (mas que la ventana), basura entre
        // ellos, una firma falsa y un final cortado.
        let mut s = vec![0u8; 44];
        let mut ruido = 12345u32;
        let mut azar = |n: usize| -> Vec<u8> {
            (0..n)
                .map(|_| {
                    ruido = ruido.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    (ruido >> 24) as u8
                })
                .collect()
        };
        s.extend(gzip(b"hola mundo hola mundo"));
        s.extend(gzip(&azar(900_000)));
        s.extend([0x1F, 0x8B, 0x08, 0xFF, 1, 2, 3]);
        s.extend(gzip(&azar(3_000_000)));
        for k in 0..40u8 {
            s.extend(gzip(&vec![k; 131_072]));
        }
        s.extend([0x1F, 0x8B, 0x08, 0, 0, 0, 0, 0, 0, 0xFF, 0xAA, 0xBB]);
        s.extend(gzip(&azar(70_000)));
        let cortado = gzip(&azar(200_000));
        s.extend(&cortado[..cortado.len() / 2]);
        let mut entero = Vec::new();
        miembros(&s, 1 << 22, 1 << 26, |m| {
            entero.push((m.inicio, m.consumido, m.datos, m.truncado));
            true
        })
        .unwrap();
        assert!(entero.len() >= 44);
        for paso in [1 << 30, 300_000, 65_536, 4096, 777] {
            assert!(en_corriente(&s, paso) == entero, "paso {paso}");
        }
        // Parar a medias y el tope total, como en `miembros`.
        let mut n = 0;
        let mut pos = 0usize;
        miembros_en_corriente(
            |out| {
                let k = 5000.min(s.len() - pos);
                out.extend_from_slice(&s[pos..pos + k]);
                pos += k;
                Ok(k)
            },
            1 << 22,
            1 << 26,
            |_| {
                n += 1;
                n < 3
            },
        )
        .unwrap();
        assert_eq!(n, 3);
        let mut pos = 0usize;
        let r = miembros_en_corriente(
            |out| {
                let k = 5000.min(s.len() - pos);
                out.extend_from_slice(&s[pos..pos + k]);
                pos += k;
                Ok(k)
            },
            1 << 22,
            1_000_000,
            |_| true,
        );
        assert!(matches!(r, Err(Error::Limite(_))));
        // Vacio y sin miembros: nada, sin panico.
        assert!(en_corriente(&[], 10).is_empty());
        assert!(en_corriente(&[7u8; 5000], 100).is_empty());
    }

    #[test]
    fn colas_de_pagina_en_corriente() {
        for largo in [
            0,
            10,
            PAGINA_DATOS + 5,
            PAGINA_GUARDADA - 1,
            PAGINA_GUARDADA,
            PAGINA_GUARDADA + 1,
            PAGINA_GUARDADA * 3,
            PAGINA_GUARDADA * 3 + PAGINA_DATOS + 100,
        ] {
            let g: Vec<u8> = (0..largo).map(|i| (i * 31 % 251) as u8).collect();
            let junto = quitar_colas(&g).into_owned();
            for paso in [1usize << 30, 65_249, 64_896, 4096, 353, 7] {
                let mut c = ColasEnCorriente::nuevo(g.len() as u64, true);
                let mut out = Vec::new();
                for t in g.chunks(paso) {
                    c.limpiar(t, &mut out);
                }
                assert!(out == junto, "largo {largo} paso {paso}");
            }
            // Un flujo que no va en paginas: tal cual.
            let mut c = ColasEnCorriente::nuevo(g.len() as u64, false);
            let mut out = Vec::new();
            c.limpiar(&g, &mut out);
            assert!(out == g);
        }
    }

    #[test]
    fn colas_de_pagina_en_el_mismo_bufer() {
        for largo in [
            0,
            10,
            PAGINA_GUARDADA - 1,
            PAGINA_GUARDADA,
            PAGINA_GUARDADA + 1,
            PAGINA_GUARDADA * 3,
            PAGINA_GUARDADA * 3 + 777,
        ] {
            let g: Vec<u8> = (0..largo).map(|i| (i * 31 % 251) as u8).collect();
            let mut en = g.clone();
            quitar_colas_en(&mut en);
            assert_eq!(en, quitar_colas(&g).into_owned(), "largo {largo}");
        }
    }

    #[test]
    fn el_tope_corta_una_bomba() {
        let b = gzip(&vec![0u8; 10_000_000]);
        assert!(matches!(
            inflar_miembro(&b, 0, 1 << 20),
            Err(Error::Limite(_))
        ));
    }

    #[test]
    fn colas_de_pagina() {
        let mut g = vec![1u8; PAGINA_DATOS];
        g.extend(vec![9u8; PAGINA_GUARDADA - PAGINA_DATOS]);
        g.extend(vec![2u8; 10]);
        let l = quitar_colas(&g);
        assert_eq!(l.len(), PAGINA_DATOS + 10);
        assert!(l[..PAGINA_DATOS].iter().all(|&b| b == 1));
    }
}
