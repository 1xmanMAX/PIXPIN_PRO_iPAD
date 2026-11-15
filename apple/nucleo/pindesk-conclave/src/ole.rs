//! **Un archivo compuesto de OLE** (MS-CFB): el «sistema de archivos dentro
//! de un archivo» de los `.xls`/`.doc` antiguos y del envoltorio de un Office
//! moderno con contrasena. Puerto de `conclave/CompuestoOle.kt`.
//!
//! Solo para leer flujos y, en [`CompuestoOle::con_flujo`], volver a
//! escribir uno **del mismo tamano en los mismos sectores** (asi se deja un
//! `.xls` descifrado sin rehacer el archivo entero).
//!
//! Escrito desde la especificacion publica ([MS-CFB]); cualquier cadena de
//! sectores que se salga del archivo o de vueltas es un archivo roto y da
//! `None`, nunca un cuelgue.

use crate::cripto::{le16, le32};

/// La firma de un compuesto.
pub const FIRMA: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];

const FIN: i32 = -2;

#[derive(Clone, Debug)]
pub struct Entrada {
    pub nombre: String,
    pub tipo: u8,
    pub inicio: i32,
    pub tamano: u64,
}

pub struct CompuestoOle<'a> {
    bytes: &'a [u8],
    sector: usize,
    corte_mini: u64,
    fat: Vec<i32>,
    mini_fat: Vec<i32>,
    /// Donde empieza cada sector del miniflujo dentro del archivo.
    sitios_mini: Vec<usize>,
    pub entradas: Vec<Entrada>,
}

/// Si `cabeza` empieza por la firma de un compuesto.
pub fn es(cabeza: &[u8]) -> bool {
    cabeza.len() >= 8 && cabeza[..8] == FIRMA
}

impl<'a> CompuestoOle<'a> {
    pub fn leer(bytes: &'a [u8]) -> Option<CompuestoOle<'a>> {
        if bytes.len() < 512 || !es(bytes) {
            return None;
        }
        let mut c = CompuestoOle {
            bytes,
            sector: 512,
            corte_mini: 4096,
            fat: Vec::new(),
            mini_fat: Vec::new(),
            sitios_mini: Vec::new(),
            entradas: Vec::new(),
        };
        c.montar()?;
        Some(c)
    }

    fn u32i(&self, p: usize) -> i32 {
        le32(self.bytes, p) as i32
    }

    fn desplazamiento(&self, s: i32) -> usize {
        (s as usize + 1) * self.sector
    }

    fn montar(&mut self) -> Option<()> {
        let shift = le16(self.bytes, 30);
        if shift != 9 && shift != 12 {
            return None;
        }
        self.sector = 1 << shift;
        let n_fat = self.u32i(44);
        let primer_dir = self.u32i(48);
        let corte = le32(self.bytes, 56);
        self.corte_mini = if corte > 0 { corte as u64 } else { 4096 };
        let primer_mini_fat = self.u32i(60);
        let n_mini_fat = self.u32i(64);
        let mut difat = self.u32i(68);
        let n_difat = self.u32i(72);
        if n_fat < 0 || n_fat as usize > self.bytes.len() / self.sector + 1 {
            return None;
        }
        let n_fat = n_fat as usize;

        // Los sectores de la FAT: 109 en la cabecera y el resto en la DIFAT.
        let mut sectores_fat: Vec<i32> = (0..109)
            .map(|i| self.u32i(76 + i * 4))
            .filter(|&s| s >= 0)
            .collect();
        let mut vueltas = 0;
        while difat >= 0 && vueltas <= n_difat && sectores_fat.len() < n_fat {
            vueltas += 1;
            let base = self.desplazamiento(difat);
            if base + self.sector > self.bytes.len() {
                return None;
            }
            let por_sector = self.sector / 4 - 1;
            for i in 0..por_sector {
                let s = self.u32i(base + i * 4);
                if s >= 0 {
                    sectores_fat.push(s);
                }
            }
            difat = self.u32i(base + por_sector * 4);
        }
        let por_sector = self.sector / 4;
        let mut fat = Vec::with_capacity(sectores_fat.len().min(n_fat) * por_sector);
        for &s in sectores_fat.iter().take(n_fat) {
            let base = self.desplazamiento(s);
            if base + self.sector > self.bytes.len() {
                return None;
            }
            for i in 0..por_sector {
                fat.push(self.u32i(base + i * 4));
            }
        }
        self.fat = fat;

        let limite = self.bytes.len() / self.sector + 1;
        let dir = cadena(&self.fat, primer_dir, limite)?;
        let mut lista = Vec::new();
        for s in dir {
            let base = self.desplazamiento(s);
            for e in 0..self.sector / 128 {
                let p = base + e * 128;
                if p + 128 > self.bytes.len() {
                    break;
                }
                let largo = (le16(self.bytes, p + 64) as usize).min(64);
                let unidades: Vec<u16> = self.bytes[p..p + largo.saturating_sub(2)]
                    .chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .collect();
                let tipo = self.bytes[p + 66];
                let mut tam = le32(self.bytes, p + 120) as u64;
                if self.sector == 4096 {
                    tam |= (le32(self.bytes, p + 124) as u64) << 32;
                }
                lista.push(Entrada {
                    nombre: String::from_utf16_lossy(&unidades),
                    tipo,
                    inicio: self.u32i(p + 116),
                    tamano: tam,
                });
            }
        }
        let raiz = lista.iter().find(|e| e.tipo == 5)?.clone();
        self.entradas = lista;
        if n_mini_fat > 0 && primer_mini_fat >= 0 {
            let mf = cadena(&self.fat, primer_mini_fat, limite)?;
            let mut mini = Vec::with_capacity(mf.len() * por_sector);
            for s in mf {
                let base = self.desplazamiento(s);
                for i in 0..por_sector {
                    mini.push(self.u32i(base + i * 4));
                }
            }
            self.mini_fat = mini;
        }
        if raiz.inicio >= 0 && raiz.tamano > 0 {
            let contenedor = cadena(&self.fat, raiz.inicio, limite)?;
            let por_sector_mini = self.sector / 64;
            self.sitios_mini = (0..contenedor.len() * por_sector_mini)
                .map(|i| {
                    self.desplazamiento(contenedor[i / por_sector_mini])
                        + (i % por_sector_mini) * 64
                })
                .collect();
        }
        Some(())
    }

    /// La entrada de flujo `nombre` (sin distinguir mayusculas), este donde
    /// este en el arbol.
    pub fn entrada(&self, nombre: &str) -> Option<&Entrada> {
        self.entradas
            .iter()
            .find(|e| e.tipo == 2 && e.nombre.to_lowercase() == nombre.to_lowercase())
    }

    /// Los trozos del archivo (desplazamiento, largo) donde esta `e`, en orden.
    fn trozos(&self, e: &Entrada) -> Option<Vec<(usize, usize)>> {
        if e.tamano > i32::MAX as u64 {
            return None;
        }
        let mut falta = e.tamano as usize;
        let mut out = Vec::new();
        if falta == 0 {
            return Some(out);
        }
        if e.tamano < self.corte_mini {
            for s in cadena(&self.mini_fat, e.inicio, self.sitios_mini.len())? {
                if falta == 0 {
                    break;
                }
                let p = *self.sitios_mini.get(s as usize)?;
                let n = falta.min(64);
                out.push((p, n));
                falta -= n;
            }
        } else {
            for s in cadena(&self.fat, e.inicio, self.bytes.len() / self.sector + 1)? {
                if falta == 0 {
                    break;
                }
                let n = falta.min(self.sector);
                out.push((self.desplazamiento(s), n));
                falta -= n;
            }
        }
        if falta > 0 || out.iter().any(|&(p, n)| p + n > self.bytes.len()) {
            return None;
        }
        Some(out)
    }

    /// Los bytes del flujo `nombre`, o `None` si no esta o esta roto.
    pub fn flujo(&self, nombre: &str) -> Option<Vec<u8>> {
        let e = self.entrada(nombre)?;
        let mut out = Vec::with_capacity(e.tamano as usize);
        for (p, n) in self.trozos(e)? {
            out.extend_from_slice(&self.bytes[p..p + n]);
        }
        Some(out)
    }

    /// Una copia del archivo con el flujo `nombre` cambiado por `datos`, que
    /// miden lo mismo.
    pub fn con_flujo(&self, nombre: &str, datos: &[u8]) -> Option<Vec<u8>> {
        let e = self.entrada(nombre)?;
        if e.tamano != datos.len() as u64 {
            return None;
        }
        let mut out = self.bytes.to_vec();
        let mut k = 0;
        for (p, n) in self.trozos(e)? {
            out[p..p + n].copy_from_slice(&datos[k..k + n]);
            k += n;
        }
        Some(out)
    }
}

/// La cadena de sectores desde `inicio`, o `None` si se sale o da vueltas.
fn cadena(tabla: &[i32], inicio: i32, limite: usize) -> Option<Vec<i32>> {
    let mut out = Vec::new();
    let mut s = inicio;
    while s != FIN {
        if s < 0 || s as usize >= tabla.len() || out.len() > limite {
            return None;
        }
        out.push(s);
        s = tabla[s as usize];
    }
    Some(out)
}
