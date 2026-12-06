//! **El almacenamiento compuesto de Microsoft** (OLE, «Compound File Binary», especificación pública [MS-CFB]): un
//! sistema de archivos dentro de un archivo, con sus carpetas y sus flujos. Lo usan los `.rtd` de Robot. Lector
//! propio, mínimo y defensivo: un archivo roto da `None` o listas vacías, nunca un pánico ni un bucle sin fin.

/// Un flujo o una carpeta del almacenamiento.
#[derive(Debug, Clone, PartialEq)]
pub struct Entrada {
    /// La ruta desde la raíz, con `/` («/RV6STR/NDCOR»; los caracteres de control del nombre, fuera).
    pub ruta: String,
    pub carpeta: bool,
    pub largo: u64,
    inicio: u32,
}

/// Un almacenamiento abierto (sobre los bytes del archivo).
pub struct Cfb<'a> {
    b: &'a [u8],
    sector: usize,
    mini: usize,
    corte: u64,
    fat: Vec<u32>,
    minifat: Vec<u32>,
    raiz_inicio: u32,
    raiz_largo: u64,
    pub entradas: Vec<Entrada>,
}

const FIN: u32 = 0xFFFF_FFFA;

/// Si los bytes empiezan como un almacenamiento compuesto.
pub fn es(b: &[u8]) -> bool {
    b.starts_with(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1])
}

fn u16_en(b: &[u8], p: usize) -> Option<u16> {
    b.get(p..p + 2).map(|x| u16::from_le_bytes([x[0], x[1]]))
}
fn u32_en(b: &[u8], p: usize) -> Option<u32> {
    b.get(p..p + 4)
        .map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]))
}

impl<'a> Cfb<'a> {
    /// **Abre** el almacenamiento: su tabla de sectores, la de los mini sectores y el directorio.
    pub fn abrir(b: &'a [u8]) -> Option<Cfb<'a>> {
        if !es(b) || b.len() < 512 {
            return None;
        }
        let sector = 1usize << u16_en(b, 30)?.min(16);
        let mini = 1usize << u16_en(b, 32)?.min(16);
        if !(512..=4096).contains(&sector) || mini > sector {
            return None;
        }
        let nfat = u32_en(b, 44)? as usize;
        let dir0 = u32_en(b, 48)?;
        let corte = u32_en(b, 56)? as u64;
        let minifat0 = u32_en(b, 60)?;
        let mut difat0 = u32_en(b, 68)?;
        let mut ndifat = u32_en(b, 72)?;
        let mut difat: Vec<u32> = (0..109).filter_map(|k| u32_en(b, 76 + 4 * k)).collect();
        let n_sectores = b.len() / sector;
        let mut vueltas = 0;
        while ndifat > 0 && difat0 < FIN && vueltas < n_sectores {
            let o = (difat0 as usize + 1) * sector;
            let v: Vec<u32> = (0..sector / 4)
                .filter_map(|k| u32_en(b, o + 4 * k))
                .collect();
            if v.len() != sector / 4 {
                break;
            }
            difat.extend_from_slice(&v[..v.len() - 1]);
            difat0 = v[v.len() - 1];
            ndifat -= 1;
            vueltas += 1;
        }
        let mut fat = Vec::new();
        for &s in difat.iter().take(nfat.min(n_sectores + 1)) {
            if s >= FIN {
                continue;
            }
            let o = (s as usize + 1) * sector;
            for k in 0..sector / 4 {
                fat.push(u32_en(b, o + 4 * k).unwrap_or(0xFFFF_FFFF));
            }
        }
        let mut c = Cfb {
            b,
            sector,
            mini,
            corte,
            fat,
            minifat: Vec::new(),
            raiz_inicio: FIN,
            raiz_largo: 0,
            entradas: Vec::new(),
        };
        let mf = c.cadena(minifat0, usize::MAX);
        c.minifat = mf
            .chunks_exact(4)
            .map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]))
            .collect();
        let dir = c.cadena(dir0, 64 * 1024 * 1024);
        c.directorio(&dir);
        Some(c)
    }

    fn sectores(&self, mut s: u32) -> Vec<u32> {
        let mut v = Vec::new();
        while s < FIN && v.len() <= self.fat.len() {
            v.push(s);
            s = *self.fat.get(s as usize).unwrap_or(&0xFFFF_FFFF);
        }
        v
    }

    fn cadena(&self, s: u32, tope: usize) -> Vec<u8> {
        let mut v = Vec::new();
        for x in self.sectores(s) {
            let o = (x as usize + 1) * self.sector;
            match self.b.get(o..o + self.sector) {
                Some(t) => v.extend_from_slice(t),
                None => break,
            }
            if v.len() >= tope {
                break;
            }
        }
        v.truncate(tope);
        v
    }

    fn directorio(&mut self, d: &[u8]) {
        struct E {
            nombre: String,
            tipo: u8,
            izq: u32,
            der: u32,
            hijo: u32,
            inicio: u32,
            largo: u64,
        }
        let es_: Vec<E> = d
            .chunks_exact(128)
            .map(|e| {
                let nl = (u16::from_le_bytes([e[64], e[65]]) as usize).min(64);
                let utf16: Vec<u16> = e[..nl.saturating_sub(2)]
                    .chunks_exact(2)
                    .map(|x| u16::from_le_bytes([x[0], x[1]]))
                    .collect();
                let nombre: String = String::from_utf16_lossy(&utf16)
                    .chars()
                    .filter(|c| !c.is_control())
                    .collect();
                E {
                    nombre,
                    tipo: e[66],
                    izq: u32::from_le_bytes([e[68], e[69], e[70], e[71]]),
                    der: u32::from_le_bytes([e[72], e[73], e[74], e[75]]),
                    hijo: u32::from_le_bytes([e[76], e[77], e[78], e[79]]),
                    inicio: u32::from_le_bytes([e[116], e[117], e[118], e[119]]),
                    largo: u64::from_le_bytes([
                        e[120], e[121], e[122], e[123], e[124], e[125], e[126], e[127],
                    ]),
                }
            })
            .collect();
        let Some(raiz) = es_.first() else { return };
        self.raiz_inicio = raiz.inicio;
        self.raiz_largo = raiz.largo;
        // Recorre el árbol (con una pila y un tope de visitas: un directorio roto puede tener ciclos).
        let mut pila: Vec<(u32, String)> = vec![(raiz.hijo, String::new())];
        let mut vistas = vec![false; es_.len()];
        while let Some((i, pre)) = pila.pop() {
            let Some(e) = es_.get(i as usize) else {
                continue;
            };
            if vistas[i as usize] {
                continue;
            }
            vistas[i as usize] = true;
            pila.push((e.izq, pre.clone()));
            pila.push((e.der, pre.clone()));
            let ruta = format!("{pre}/{}", e.nombre);
            if e.tipo == 1 || e.tipo == 5 {
                pila.push((e.hijo, ruta.clone()));
            }
            if e.tipo == 1 || e.tipo == 2 {
                self.entradas.push(Entrada {
                    ruta,
                    carpeta: e.tipo == 1,
                    largo: e.largo,
                    inicio: e.inicio,
                });
            }
        }
        self.entradas.sort_by(|a, b| a.ruta.cmp(&b.ruta));
    }

    /// **Los bytes de un flujo** por su ruta («/RV6STR/NDCOR»; sin distinguir mayúsculas), hasta `tope`.
    pub fn leer(&self, ruta: &str, tope: usize) -> Option<Vec<u8>> {
        let e = self
            .entradas
            .iter()
            .find(|e| !e.carpeta && e.ruta.eq_ignore_ascii_case(ruta))?;
        let largo = (e.largo as usize).min(tope);
        if e.largo >= self.corte {
            let mut v = self.cadena(e.inicio, largo);
            v.truncate(largo);
            return Some(v);
        }
        // Un flujo pequeño: en los mini sectores, dentro del flujo de la raíz.
        let raiz = self.cadena(self.raiz_inicio, self.raiz_largo as usize);
        let mut v = Vec::new();
        let mut s = e.inicio;
        let mut vueltas = 0;
        while s < FIN && v.len() < largo && vueltas <= self.minifat.len() {
            let o = s as usize * self.mini;
            v.extend_from_slice(raiz.get(o..o + self.mini)?);
            s = *self.minifat.get(s as usize).unwrap_or(&0xFFFF_FFFF);
            vueltas += 1;
        }
        v.truncate(largo);
        Some(v)
    }
}

/// **Las propiedades de resumen** (el flujo `SummaryInformation`, [MS-OLEPS]): título, asunto, autor, palabras
/// clave, comentarios, plantilla, último autor, programa… como (nombre en español, valor). Solo los textos.
pub fn resumen(c: &Cfb) -> Vec<(String, String)> {
    let Some(d) = c.leer("/SummaryInformation", 1 << 20) else {
        return Vec::new();
    };
    let mut v = Vec::new();
    let Some(off) = u32_en(&d, 44) else { return v };
    let off = off as usize;
    let Some(n) = u32_en(&d, off + 4) else {
        return v;
    };
    // El juego de caracteres (propiedad 1): 1200 es UTF-16; si no, se toma Latin-1/UTF-8.
    let mut pares: Vec<(u32, usize)> = Vec::new();
    for k in 0..(n as usize).min(64) {
        if let (Some(id), Some(o)) = (u32_en(&d, off + 8 + 8 * k), u32_en(&d, off + 12 + 8 * k)) {
            pares.push((id, off + o as usize));
        }
    }
    for (id, p) in pares {
        let nombre = match id {
            2 => "Título",
            3 => "Asunto",
            4 => "Autor",
            5 => "Palabras clave",
            6 => "Comentarios",
            7 => "Plantilla",
            8 => "Guardado por",
            18 => "Programa",
            _ => continue,
        };
        let Some(tipo) = u32_en(&d, p) else { continue };
        let Some(largo) = u32_en(&d, p + 4) else {
            continue;
        };
        let largo = (largo as usize).min(64 * 1024);
        let t = match tipo & 0xFFFF {
            0x1E => d.get(p + 8..p + 8 + largo).map(|x| {
                let x: Vec<u8> = x.iter().copied().take_while(|c| *c != 0).collect();
                String::from_utf8(x.clone())
                    .unwrap_or_else(|_| x.iter().map(|&c| c as char).collect())
            }),
            0x1F => d.get(p + 8..p + 8 + 2 * largo).map(|x| {
                let u: Vec<u16> = x
                    .chunks_exact(2)
                    .map(|y| u16::from_le_bytes([y[0], y[1]]))
                    .take_while(|c| *c != 0)
                    .collect();
                String::from_utf16_lossy(&u)
            }),
            _ => None,
        };
        if let Some(t) = t.map(|s| s.trim().to_string())
            && !t.is_empty()
        {
            v.push((nombre.to_string(), t));
        }
    }
    v
}

#[cfg(test)]
pub(crate) mod sintetico {
    /// **Un almacenamiento compuesto inventado**, con sectores de 512 bytes y unos flujos (los de menos de 4096
    /// bytes, en mini sectores de 64): para las pruebas.
    pub fn hacer(flujos: &[(&str, Vec<u8>)]) -> Vec<u8> {
        const S: usize = 512;
        // Sectores: 0 = FAT, 1.. = directorio, luego el flujo de la raíz (mini sectores), la minifat y los grandes.
        let mut grandes: Vec<(usize, Vec<u8>)> = Vec::new();
        let mut mini: Vec<u8> = Vec::new();
        let mut minifat: Vec<u32> = Vec::new();
        let mut entradas: Vec<(String, u8, u32, u64)> = Vec::new(); // nombre, tipo, inicio, largo
        for (n, d) in flujos {
            if d.len() < 4096 {
                let inicio = (mini.len() / 64) as u32;
                let k = d.len().div_ceil(64).max(1);
                for i in 0..k {
                    minifat.push(if i + 1 == k {
                        0xFFFF_FFFE
                    } else {
                        inicio + i as u32 + 1
                    });
                }
                let mut x = d.clone();
                x.resize(k * 64, 0);
                mini.extend(x);
                entradas.push((n.to_string(), 2, inicio, d.len() as u64));
            } else {
                grandes.push((entradas.len(), d.clone()));
                entradas.push((n.to_string(), 2, 0, d.len() as u64));
            }
        }
        let n_dir = (entradas.len() + 1).div_ceil(4);
        let mut sectores: Vec<Vec<u8>> = Vec::new();
        let mut fat: Vec<u32> = vec![0xFFFF_FFFD]; // el sector 0 es de la FAT
        sectores.push(Vec::new());
        let cadena = |sectores: &mut Vec<Vec<u8>>, fat: &mut Vec<u32>, datos: &[u8]| -> u32 {
            let k = datos.len().div_ceil(S).max(1);
            let inicio = sectores.len() as u32;
            for i in 0..k {
                let mut x = datos
                    .get(i * S..((i + 1) * S).min(datos.len()))
                    .unwrap_or(&[])
                    .to_vec();
                x.resize(S, 0);
                sectores.push(x);
                fat.push(if i + 1 == k {
                    0xFFFF_FFFE
                } else {
                    inicio + i as u32 + 1
                });
            }
            inicio
        };
        let dir0 = sectores.len() as u32;
        for _ in 0..n_dir {
            sectores.push(vec![0; S]);
            let k = sectores.len() as u32;
            fat.push(k);
        }
        let ultimo = fat.len() - 1;
        fat[ultimo] = 0xFFFF_FFFE;
        let raiz0 = cadena(&mut sectores, &mut fat, &mini);
        let mf: Vec<u8> = minifat.iter().flat_map(|x| x.to_le_bytes()).collect();
        let minifat0 = cadena(&mut sectores, &mut fat, &mf);
        for (k, d) in &grandes {
            let s = cadena(&mut sectores, &mut fat, d);
            entradas[*k].2 = s;
        }
        assert!(fat.len() <= S / 4, "sintético demasiado grande");
        let mut f = fat
            .iter()
            .flat_map(|x| x.to_le_bytes())
            .collect::<Vec<u8>>();
        f.resize(S, 0xFF);
        sectores[0] = f;
        // El directorio: la raíz (hijo = 1) y las entradas encadenadas a la derecha.
        let mut dir = vec![0u8; n_dir * S];
        let mut poner =
            |i: usize, nombre: &str, tipo: u8, der: u32, hijo: u32, inicio: u32, largo: u64| {
                let e = &mut dir[i * 128..(i + 1) * 128];
                let u: Vec<u16> = nombre.encode_utf16().collect();
                for (k, c) in u.iter().enumerate().take(31) {
                    e[2 * k..2 * k + 2].copy_from_slice(&c.to_le_bytes());
                }
                e[64..66].copy_from_slice(&(((u.len().min(31) + 1) * 2) as u16).to_le_bytes());
                e[66] = tipo;
                e[68..72].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
                e[72..76].copy_from_slice(&der.to_le_bytes());
                e[76..80].copy_from_slice(&hijo.to_le_bytes());
                e[116..120].copy_from_slice(&inicio.to_le_bytes());
                e[120..128].copy_from_slice(&largo.to_le_bytes());
            };
        poner(
            0,
            "Root Entry",
            5,
            0xFFFF_FFFF,
            if entradas.is_empty() { 0xFFFF_FFFF } else { 1 },
            raiz0,
            mini.len() as u64,
        );
        for (k, (n, t, ini, l)) in entradas.iter().enumerate() {
            let der = if k + 1 < entradas.len() {
                k as u32 + 2
            } else {
                0xFFFF_FFFF
            };
            poner(k + 1, n, *t, der, 0xFFFF_FFFF, *ini, *l);
        }
        for i in 0..n_dir {
            sectores[dir0 as usize + i] = dir[i * S..(i + 1) * S].to_vec();
        }
        let mut h = vec![0u8; S];
        h[..8].copy_from_slice(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]);
        h[24..26].copy_from_slice(&0x3Eu16.to_le_bytes());
        h[26..28].copy_from_slice(&3u16.to_le_bytes());
        h[28..30].copy_from_slice(&0xFFFEu16.to_le_bytes());
        h[30..32].copy_from_slice(&9u16.to_le_bytes());
        h[32..34].copy_from_slice(&6u16.to_le_bytes());
        h[44..48].copy_from_slice(&1u32.to_le_bytes());
        h[48..52].copy_from_slice(&dir0.to_le_bytes());
        h[56..60].copy_from_slice(&4096u32.to_le_bytes());
        h[60..64].copy_from_slice(&minifat0.to_le_bytes());
        h[64..68].copy_from_slice(&(minifat.len().div_ceil(S / 4) as u32).to_le_bytes());
        h[68..72].copy_from_slice(&0xFFFF_FFFEu32.to_le_bytes());
        for k in 0..109 {
            h[76 + 4 * k..80 + 4 * k]
                .copy_from_slice(&if k == 0 { 0u32 } else { 0xFFFF_FFFF }.to_le_bytes());
        }
        let mut v = h;
        for s in sectores {
            v.extend(s);
        }
        v
    }

    /// Un `SummaryInformation` con unas propiedades de texto (código 1252).
    pub fn resumen(props: &[(u32, &str)]) -> Vec<u8> {
        let mut cuerpo: Vec<u8> = Vec::new();
        let mut tabla: Vec<(u32, u32)> = Vec::new();
        let cab = 8 + 8 * props.len() as u32;
        for (id, t) in props {
            tabla.push((*id, cab + cuerpo.len() as u32));
            cuerpo.extend(0x1Eu32.to_le_bytes());
            let mut x = t.as_bytes().to_vec();
            x.push(0);
            cuerpo.extend((x.len() as u32).to_le_bytes());
            while x.len() % 4 != 0 {
                x.push(0);
            }
            cuerpo.extend(x);
        }
        let mut sec = Vec::new();
        sec.extend((cab + cuerpo.len() as u32).to_le_bytes());
        sec.extend((props.len() as u32).to_le_bytes());
        for (id, o) in tabla {
            sec.extend(id.to_le_bytes());
            sec.extend(o.to_le_bytes());
        }
        sec.extend(cuerpo);
        let mut v = vec![0xFE, 0xFF, 0, 0, 6, 2, 2, 0];
        v.extend([0u8; 16]);
        v.extend(1u32.to_le_bytes());
        v.extend([
            0xE0, 0x85, 0x9F, 0xF2, 0xF9, 0x4F, 0x68, 0x10, 0xAB, 0x91, 0x08, 0x00, 0x2B, 0x27,
            0xB3, 0xD9,
        ]);
        v.extend(48u32.to_le_bytes());
        v.extend(sec);
        v
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_almacenamiento_inventado() {
        let grande: Vec<u8> = (0..6000u32).map(|i| (i % 251) as u8).collect();
        let f = sintetico::hacer(&[
            (
                "\u{5}SummaryInformation",
                sintetico::resumen(&[(2, "Nave"), (4, "Alguien")]),
            ),
            ("NDCOR", vec![1, 2, 3]),
            ("GRANDE", grande.clone()),
        ]);
        let c = Cfb::abrir(&f).unwrap();
        assert_eq!(c.leer("/NDCOR", 100).unwrap(), vec![1, 2, 3]);
        assert_eq!(c.leer("/grande", usize::MAX).unwrap(), grande);
        let r = resumen(&c);
        assert!(
            r.contains(&("Título".to_string(), "Nave".to_string())),
            "{r:?}"
        );
        // Roto: ni cae ni se cuelga.
        for corte in [0, 100, 600, 1500, f.len() - 10] {
            if let Some(c) = Cfb::abrir(&f[..corte]) {
                let _ = c.leer("/GRANDE", usize::MAX);
                let _ = resumen(&c);
            }
        }
        let mut basura = f.clone();
        for k in (512..basura.len()).step_by(7) {
            basura[k] ^= 0x5A;
        }
        if let Some(c) = Cfb::abrir(&basura) {
            for e in c.entradas.clone() {
                let _ = c.leer(&e.ruta, 1 << 20);
            }
        }
    }
}
