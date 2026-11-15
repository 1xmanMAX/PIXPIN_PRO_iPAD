//! El archivo compuesto de Microsoft (CFB / OLE2, [MS-CFB]): un sistema de archivos en miniatura
//! con carpetas y flujos. Solo lectura, tolerante con archivos cortados.

use std::collections::HashSet;

use crate::bytes::{trozo, u16_en, u32_en};
use crate::error::{ErrorLectura, Resultado};

pub const FIRMA: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
const FIN_DE_CADENA: u32 = 0xFFFF_FFFC; // este valor y los mayores terminan una cadena
const SIN_ENTRADA: u32 = 0xFFFF_FFFF;
/// Ningun flujo de un .mpp razonable pasa de esto; evita reservar gigas por un tamano falso.
const MAX_FLUJO: usize = 512 << 20;

#[derive(Debug, Clone)]
struct Entrada {
    nombre: String,
    /// 1 carpeta, 2 flujo, 5 raiz.
    tipo: u8,
    izquierdo: u32,
    derecho: u32,
    hijo: u32,
    sector: u32,
    tamano: u64,
}

/// Un archivo compuesto abierto.
pub struct Compuesto<'a> {
    datos: &'a [u8],
    tam_sector: usize,
    fat: Vec<u32>,
    minifat: Vec<u32>,
    miniflujo: Vec<u8>,
    umbral_mini: u64,
    entradas: Vec<Entrada>,
}

/// Una carpeta dentro del archivo (indice de su entrada).
#[derive(Debug, Clone, Copy)]
pub struct Carpeta(usize);

impl<'a> Compuesto<'a> {
    pub fn abrir(datos: &'a [u8]) -> Resultado<Compuesto<'a>> {
        if datos.len() < 8 || datos[..8] != FIRMA {
            return Err(ErrorLectura::FormatoDesconocido);
        }
        if datos.len() < 512 {
            return Err(ErrorLectura::Cortado(
                "la cabecera del archivo compuesto no esta completa".into(),
            ));
        }
        let exp = u16_en(datos, 30).unwrap_or(0);
        if exp != 9 && exp != 12 {
            return Err(ErrorLectura::Danado("tamaño de sector desconocido".into()));
        }
        let tam_sector = 1usize << exp;
        let n_fat = u32_en(datos, 44).unwrap_or(0) as usize;
        let dir_ini = u32_en(datos, 48).unwrap_or(SIN_ENTRADA);
        let umbral_mini = u32_en(datos, 56).unwrap_or(4096) as u64;
        let minifat_ini = u32_en(datos, 60).unwrap_or(SIN_ENTRADA);
        let mut difat_sig = u32_en(datos, 68).unwrap_or(SIN_ENTRADA);
        let n_difat = u32_en(datos, 72).unwrap_or(0) as usize;
        let max_sectores = datos.len() / tam_sector + 1;

        // DIFAT: las 109 entradas de la cabecera y, si hay, los sectores encadenados.
        let mut difat: Vec<u32> = (0..109).filter_map(|i| u32_en(datos, 76 + 4 * i)).collect();
        let mut vistos = HashSet::new();
        let mut leidos = 0;
        while difat_sig < FIN_DE_CADENA
            && leidos < n_difat.min(max_sectores)
            && vistos.insert(difat_sig)
        {
            let s = Self::sector_de(datos, tam_sector, difat_sig);
            if s.len() < tam_sector {
                break;
            }
            let por_sector = tam_sector / 4 - 1;
            difat.extend((0..por_sector).filter_map(|i| u32_en(s, 4 * i)));
            difat_sig = u32_en(s, tam_sector - 4).unwrap_or(SIN_ENTRADA);
            leidos += 1;
        }
        difat.truncate(n_fat.min(max_sectores));

        let mut fat: Vec<u32> = Vec::new();
        for &s in &difat {
            if s >= FIN_DE_CADENA {
                continue;
            }
            let sec = Self::sector_de(datos, tam_sector, s);
            // Un sector de FAT fuera del archivo se cuenta como libre para no descuadrar los indices.
            for i in 0..tam_sector / 4 {
                fat.push(u32_en(sec, 4 * i).unwrap_or(SIN_ENTRADA));
            }
        }

        let mut c = Compuesto {
            datos,
            tam_sector,
            fat,
            minifat: Vec::new(),
            miniflujo: Vec::new(),
            umbral_mini,
            entradas: Vec::new(),
        };
        let dir = c.cadena(dir_ini, usize::MAX);
        for e in dir.chunks_exact(128) {
            let largo = (u16_en(e, 64).unwrap_or(0) as usize).min(64);
            let nombre: String = char::decode_utf16(
                e[..largo.saturating_sub(2)]
                    .chunks_exact(2)
                    .map(|p| u16::from_le_bytes([p[0], p[1]])),
            )
            .map(|r| r.unwrap_or('\u{FFFD}'))
            .collect();
            let mut tamano = u32_en(e, 120).unwrap_or(0) as u64;
            if tam_sector == 4096 {
                tamano |= (u32_en(e, 124).unwrap_or(0) as u64) << 32;
            }
            c.entradas.push(Entrada {
                nombre,
                tipo: e[66],
                izquierdo: u32_en(e, 68).unwrap_or(SIN_ENTRADA),
                derecho: u32_en(e, 72).unwrap_or(SIN_ENTRADA),
                hijo: u32_en(e, 76).unwrap_or(SIN_ENTRADA),
                sector: u32_en(e, 116).unwrap_or(SIN_ENTRADA),
                tamano,
            });
        }
        if c.entradas.is_empty() {
            return Err(ErrorLectura::Danado(
                "el archivo compuesto no tiene directorio".into(),
            ));
        }
        let mf = c.cadena(minifat_ini, usize::MAX);
        c.minifat = mf
            .chunks_exact(4)
            .map(|p| u32::from_le_bytes([p[0], p[1], p[2], p[3]]))
            .collect();
        let (s0, t0) = (c.entradas[0].sector, c.entradas[0].tamano);
        c.miniflujo = c.cadena(s0, (t0 as usize).min(MAX_FLUJO));
        Ok(c)
    }

    fn sector_de(datos: &[u8], tam: usize, n: u32) -> &[u8] {
        let ini = (n as usize).saturating_add(1).saturating_mul(tam);
        trozo(datos, ini, tam)
    }

    /// Concatena una cadena de sectores normales, hasta `limite` bytes.
    fn cadena(&self, inicio: u32, limite: usize) -> Vec<u8> {
        let mut salida = Vec::new();
        let mut s = inicio;
        let mut pasos = 0usize;
        // Mas pasos que entradas tiene la FAT es un ciclo.
        while s < FIN_DE_CADENA
            && (s as usize) < self.fat.len()
            && pasos <= self.fat.len()
            && salida.len() < limite
        {
            let sec = Self::sector_de(self.datos, self.tam_sector, s);
            salida.extend_from_slice(sec);
            if sec.len() < self.tam_sector {
                break; // archivo cortado
            }
            s = self.fat[s as usize];
            pasos += 1;
        }
        salida.truncate(limite);
        salida
    }

    fn minicadena(&self, inicio: u32, limite: usize) -> Vec<u8> {
        let mut salida = Vec::new();
        let mut s = inicio;
        let mut pasos = 0usize;
        while s < FIN_DE_CADENA
            && (s as usize) < self.minifat.len()
            && pasos <= self.minifat.len()
            && salida.len() < limite
        {
            let sec = trozo(&self.miniflujo, s as usize * 64, 64);
            salida.extend_from_slice(sec);
            if sec.len() < 64 {
                break;
            }
            s = self.minifat[s as usize];
            pasos += 1;
        }
        salida.truncate(limite);
        salida
    }

    pub fn raiz(&self) -> Carpeta {
        Carpeta(0)
    }

    /// Los indices de las entradas contenidas en una carpeta (se recorre el arbol entero).
    fn contenido(&self, c: Carpeta) -> Vec<usize> {
        let mut salida = Vec::new();
        let mut vistos = HashSet::new();
        let mut pila = vec![self.entradas[c.0].hijo];
        while let Some(i) = pila.pop() {
            let i = i as usize;
            if i >= self.entradas.len() || !vistos.insert(i) {
                continue;
            }
            salida.push(i);
            pila.push(self.entradas[i].izquierdo);
            pila.push(self.entradas[i].derecho);
        }
        salida
    }

    pub fn carpeta(&self, en: Carpeta, nombre: &str) -> Option<Carpeta> {
        self.contenido(en)
            .into_iter()
            .find(|&i| self.entradas[i].tipo == 1 && self.entradas[i].nombre == nombre)
            .map(Carpeta)
    }

    /// El contenido de un flujo; `None` si no existe.
    pub fn flujo(&self, en: Carpeta, nombre: &str) -> Option<Vec<u8>> {
        let i = self
            .contenido(en)
            .into_iter()
            .find(|&i| self.entradas[i].tipo == 2 && self.entradas[i].nombre == nombre)?;
        let e = &self.entradas[i];
        let t = (e.tamano.min(MAX_FLUJO as u64) as usize)
            .min(self.datos.len().max(self.miniflujo.len()));
        Some(if e.tamano < self.umbral_mini {
            self.minicadena(e.sector, t)
        } else {
            self.cadena(e.sector, t)
        })
    }

    /// Un flujo que puede faltar: ausente = vacio.
    pub fn flujo_o_vacio(&self, en: Option<Carpeta>, nombre: &str) -> Vec<u8> {
        en.and_then(|c| self.flujo(c, nombre)).unwrap_or_default()
    }
}
