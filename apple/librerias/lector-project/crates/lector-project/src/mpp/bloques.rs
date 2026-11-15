//! Los bloques de datos de una tabla de MPP9/12/14: datos variables (VarMeta + Var2Data) y datos
//! fijos (FixedMeta + FixedData, Fixed2Meta + Fixed2Data).

use std::collections::{HashMap, HashSet};

use crate::bytes::{i32_en, trozo, u32_en};

/// Datos variables: bloques de bytes identificados por (ID unico del registro, clave).
#[derive(Debug, Default)]
pub struct Variables {
    datos: Vec<u8>,
    indice: HashMap<(i32, u16), u32>,
    uids: HashSet<i32>,
}

impl Variables {
    pub fn leer(meta: &[u8], datos: Vec<u8>, mpp9: bool) -> Variables {
        let tam = if mpp9 { 8 } else { 12 };
        let anunciadas = u32_en(meta, 8).unwrap_or(0) as usize;
        let n = anunciadas.min(meta.len().saturating_sub(24) / tam);
        let mut indice = HashMap::with_capacity(n);
        let mut uids = HashSet::new();
        for i in 0..n {
            let e = trozo(meta, 24 + i * tam, tam);
            let (uid, clave, off) = if mpp9 {
                let v = u32_en(e, 0).unwrap_or(0);
                (
                    (v & 0x00FF_FFFF) as i32,
                    (v >> 24) as u16,
                    u32_en(e, 4).unwrap_or(u32::MAX),
                )
            } else {
                (
                    i32_en(e, 0).unwrap_or(0),
                    crate::bytes::u16_en(e, 8).unwrap_or(0),
                    u32_en(e, 4).unwrap_or(u32::MAX),
                )
            };
            // Si se repite el par, vale la ultima entrada.
            indice.insert((uid, clave), off);
            uids.insert(uid);
        }
        Variables {
            datos,
            indice,
            uids,
        }
    }

    /// Si el registro tiene algun dato variable.
    pub fn tiene(&self, uid: i32) -> bool {
        self.uids.contains(&uid)
    }

    pub fn bloque(&self, uid: i32, clave: u16) -> Option<&[u8]> {
        let off = *self.indice.get(&(uid, clave))? as usize;
        let t = i32_en(&self.datos, off)?;
        if t < 0 {
            return None;
        }
        self.datos.get(off + 4..(off + 4).checked_add(t as usize)?)
    }
}

/// Datos fijos de una tabla: el flujo meta (con elementos de tamano fijo) y el de registros.
#[derive(Debug, Default)]
pub struct Fijos {
    meta: Vec<u8>,
    tam_elemento: usize,
    pub datos: Vec<u8>,
    /// Todos los offsets validos del meta, ordenados, para saber donde acaba cada registro.
    offsets: Vec<usize>,
}

impl Fijos {
    pub fn leer(meta: Vec<u8>, tam_elemento: usize, datos: Vec<u8>) -> Fijos {
        let mut f = Fijos {
            meta,
            tam_elemento: tam_elemento.max(8),
            datos,
            offsets: Vec::new(),
        };
        let mut offs: Vec<usize> = (0..f.cantidad()).filter_map(|i| f.offset(i)).collect();
        offs.sort_unstable();
        offs.dedup();
        f.offsets = offs;
        f
    }

    /// Para los Fixed2Meta de MPP14, cuyo tamano de elemento varia: el candidato que divide
    /// exactamente y, si hay varios, el que da tantos elementos como `esperados`.
    pub fn elegir_tamano(largo_meta: usize, candidatos: &[usize], esperados: usize) -> usize {
        let cuerpo = largo_meta.saturating_sub(16);
        let exactos: Vec<usize> = candidatos
            .iter()
            .copied()
            .filter(|&c| cuerpo % c == 0)
            .collect();
        exactos
            .iter()
            .copied()
            .find(|&c| cuerpo / c == esperados)
            .or(exactos.first().copied())
            .unwrap_or(candidatos[0])
    }

    /// El numero real de elementos sale del tamano del flujo: el contador de la cabecera no es fiable.
    pub fn cantidad(&self) -> usize {
        self.meta.len().saturating_sub(16) / self.tam_elemento
    }

    pub fn elemento(&self, i: usize) -> &[u8] {
        trozo(&self.meta, 16 + i * self.tam_elemento, self.tam_elemento)
    }

    pub fn indicadores(&self, i: usize) -> u32 {
        u32_en(self.elemento(i), 0).unwrap_or(0)
    }

    /// Offset del registro en el flujo de datos, si cae dentro.
    pub fn offset(&self, i: usize) -> Option<usize> {
        let o = u32_en(self.elemento(i), 4)? as usize;
        (o < self.datos.len()).then_some(o)
    }

    /// El registro del elemento `i`: desde su offset hasta el del registro que le sigue fisicamente.
    pub fn registro(&self, i: usize) -> Option<&[u8]> {
        let o = self.offset(i)?;
        let p = self.offsets.partition_point(|&x| x <= o);
        let fin = self.offsets.get(p).copied().unwrap_or(self.datos.len());
        Some(&self.datos[o..fin])
    }
}

/// El «cifrado» de los archivos con contrasena: XOR de cada byte con una mascara fija.
pub fn descifrar(mut b: Vec<u8>, mascara: u8) -> Vec<u8> {
    if mascara != 0 {
        for x in &mut b {
            *x ^= mascara;
        }
    }
    b
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn xor() {
        // Codigo 29 -> mascara 0xFF - 29 = 0xE2.
        assert_eq!(descifrar(vec![0x26], 0xFF - 29), vec![0xC4]);
    }

    #[test]
    fn variables_mpp12() {
        let mut meta = vec![0u8; 24];
        meta[8] = 2;
        meta.extend([5, 0, 0, 0, 0, 0, 0, 0, 14, 0, 0, 0]);
        meta.extend([5, 0, 0, 0, 200, 0, 0, 0, 15, 0, 0, 0]); // offset fuera
        let datos = vec![2, 0, 0, 0, b'a', b'b'];
        let v = Variables::leer(&meta, datos, false);
        assert_eq!(v.bloque(5, 14), Some(&b"ab"[..]));
        assert_eq!(v.bloque(5, 15), None);
        assert!(v.tiene(5) && !v.tiene(6));
    }

    #[test]
    fn tamano_de_fixed2() {
        assert_eq!(
            Fijos::elegir_tamano(16 + 93 * 5, &[92, 93, 94, 95, 96], 5),
            93
        );
        assert_eq!(Fijos::elegir_tamano(16 + 92 * 93, &[92, 93], 92), 93);
    }
}
