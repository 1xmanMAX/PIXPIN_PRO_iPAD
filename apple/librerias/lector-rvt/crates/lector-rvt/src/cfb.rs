//! El contenedor: un archivo compuesto de Microsoft (OLE2 / CFB).
//!
//! Escrito desde la especificacion publica [MS-CFB] (Microsoft Open
//! Specifications, «Compound File Binary File Format»), sin copiar codigo de
//! ninguna implementacion. Solo lectura. Pensado para entradas hostiles: cada
//! numero de sector se comprueba, las cadenas no pueden dar vueltas, el arbol
//! del directorio no puede repetir nodos y todo tamano tiene tope.
//!
//! El acceso es perezoso: al abrir solo se leen la cabecera, la FAT, la mini
//! FAT y el directorio; cada flujo se lee cuando se pide y en tramos contiguos
//! (una lectura por tramo de sectores seguidos, no una por sector).

use crate::error::{Error, Resultado};
use std::io::{Read, Seek, SeekFrom};

/// La firma de los primeros 8 bytes ([MS-CFB] 2.2).
pub const FIRMA: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];

const MAXREGSECT: u32 = 0xFFFF_FFFA;
const FIN_DE_CADENA: u32 = 0xFFFF_FFFE;
const SIN_FLUJO: u32 = 0xFFFF_FFFF;
const TAM_ENTRADA: usize = 128;

/// De donde salen los bytes: memoria o un archivo abierto.
pub trait Origen: Send {
    /// Largo total en bytes.
    fn largo(&self) -> u64;
    /// Llena `buf` con los bytes que empiezan en `pos`.
    fn leer_en(&mut self, pos: u64, buf: &mut [u8]) -> std::io::Result<()>;
}

impl<T: Origen + ?Sized> Origen for Box<T> {
    fn largo(&self) -> u64 {
        (**self).largo()
    }
    fn leer_en(&mut self, pos: u64, buf: &mut [u8]) -> std::io::Result<()> {
        (**self).leer_en(pos, buf)
    }
}

/// Bytes en memoria.
pub struct OrigenMemoria(pub Vec<u8>);

impl Origen for OrigenMemoria {
    fn largo(&self) -> u64 {
        self.0.len() as u64
    }
    fn leer_en(&mut self, pos: u64, buf: &mut [u8]) -> std::io::Result<()> {
        let ini = usize::try_from(pos).map_err(|_| std::io::ErrorKind::UnexpectedEof)?;
        let fin = ini
            .checked_add(buf.len())
            .ok_or(std::io::ErrorKind::UnexpectedEof)?;
        let src = self
            .0
            .get(ini..fin)
            .ok_or(std::io::ErrorKind::UnexpectedEof)?;
        buf.copy_from_slice(src);
        Ok(())
    }
}

/// Un archivo del disco: solo se leen los sectores que se piden.
pub struct OrigenArchivo {
    archivo: std::fs::File,
    largo: u64,
}

impl OrigenArchivo {
    pub fn abrir(ruta: &std::path::Path) -> std::io::Result<Self> {
        let archivo = std::fs::File::open(ruta)?;
        let largo = archivo.metadata()?.len();
        Ok(Self { archivo, largo })
    }
}

impl Origen for OrigenArchivo {
    fn largo(&self) -> u64 {
        self.largo
    }
    fn leer_en(&mut self, pos: u64, buf: &mut [u8]) -> std::io::Result<()> {
        self.archivo.seek(SeekFrom::Start(pos))?;
        self.archivo.read_exact(buf)
    }
}

/// Un flujo abierto para leerlo de a trozos (ver [`Cfb::abrir_trozos`]).
#[derive(Debug, Clone)]
pub struct Trozos {
    sectores: Vec<u32>,
    tam: u64,
    leido: u64,
    chico: Option<Vec<u8>>,
}

impl Trozos {
    /// Bytes del flujo entero.
    pub fn tam(&self) -> u64 {
        self.tam
    }
    /// Si ya se leyo todo.
    pub fn terminado(&self) -> bool {
        self.leido >= self.tam
    }
}

/// Tipo de una entrada del directorio ([MS-CFB] 2.6.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tipo {
    Almacen,
    Flujo,
    Raiz,
}

/// Una entrada del directorio, con su ruta completa (`Global/Latest`).
#[derive(Debug, Clone)]
pub struct Entrada {
    pub ruta: String,
    pub tipo: Tipo,
    inicio: u32,
    pub tam: u64,
}

/// Topes del contenedor.
#[derive(Debug, Clone, Copy)]
pub struct LimitesCfb {
    /// Entradas del directorio como mucho.
    pub max_entradas: usize,
    /// Bytes de un flujo como mucho.
    pub max_flujo: u64,
}

impl Default for LimitesCfb {
    fn default() -> Self {
        Self {
            max_entradas: 200_000,
            max_flujo: 2 * 1024 * 1024 * 1024,
        }
    }
}

/// Un archivo compuesto abierto.
pub struct Cfb<O: Origen> {
    origen: O,
    desplaz: u32,
    tam_sector: u64,
    tam_mini: u64,
    corte_mini: u64,
    fat: Vec<u32>,
    mini_fat: Vec<u32>,
    /// Los sectores del mini flujo (la cadena de la raiz), en orden.
    mini_sectores: Vec<u32>,
    entradas: Vec<Entrada>,
    limites: LimitesCfb,
}

fn u16_en(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}
fn u32_en(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}
fn u64_en(b: &[u8], i: usize) -> u64 {
    let mut a = [0u8; 8];
    a.copy_from_slice(&b[i..i + 8]);
    u64::from_le_bytes(a)
}

impl<O: Origen> Cfb<O> {
    /// Abre el contenedor: cabecera, FAT, mini FAT y directorio.
    pub fn abrir(mut origen: O, limites: LimitesCfb) -> Resultado<Self> {
        let largo = origen.largo();
        if largo < 512 {
            return Err(Error::NoEsCfb);
        }
        let mut cab = [0u8; 512];
        origen.leer_en(0, &mut cab)?;
        if cab[..8] != FIRMA {
            return Err(Error::NoEsCfb);
        }
        if u16_en(&cab, 28) != 0xFFFE {
            return Err(Error::CfbRoto("orden de bytes"));
        }
        let mayor = u16_en(&cab, 26);
        let desplaz = u32::from(u16_en(&cab, 30));
        // [MS-CFB] 2.2: version 3 con sectores de 512, version 4 con 4096.
        // Se aceptan las dos combinaciones validas y nada mas.
        match (mayor, desplaz) {
            (3, 9) | (4, 12) => {}
            _ => return Err(Error::CfbRoto("version o tamano de sector")),
        }
        let desplaz_mini = u32::from(u16_en(&cab, 32));
        if desplaz_mini != 6 {
            return Err(Error::CfbRoto("tamano de mini sector"));
        }
        let tam_sector = 1u64 << desplaz;
        let n_sectores_fat = u64::from(u32_en(&cab, 44));
        let primer_dir = u32_en(&cab, 48);
        let corte_mini = u64::from(u32_en(&cab, 56));
        if corte_mini != 4096 {
            return Err(Error::CfbRoto("corte del mini flujo"));
        }
        let primer_mini_fat = u32_en(&cab, 60);
        let n_mini_fat = u64::from(u32_en(&cab, 64));
        let primer_difat = u32_en(&cab, 68);
        let n_difat = u64::from(u32_en(&cab, 72));

        // Cuantos sectores caben en el archivo: ningun contador puede pasarlo.
        let sectores_en_archivo = largo / tam_sector;
        if n_sectores_fat > sectores_en_archivo
            || n_mini_fat > sectores_en_archivo
            || n_difat > sectores_en_archivo
        {
            return Err(Error::CfbRoto("contadores de la cabecera"));
        }

        let mut cfb = Cfb {
            origen,
            desplaz,
            tam_sector,
            tam_mini: 64,
            corte_mini,
            fat: Vec::new(),
            mini_fat: Vec::new(),
            mini_sectores: Vec::new(),
            entradas: Vec::new(),
            limites,
        };

        // La DIFAT: 109 en la cabecera y despues una cadena de sectores.
        let por_sector = (tam_sector / 4) as usize;
        let mut sectores_fat: Vec<u32> = Vec::with_capacity(n_sectores_fat as usize);
        for k in 0..109 {
            if sectores_fat.len() as u64 >= n_sectores_fat {
                break;
            }
            let s = u32_en(&cab, 76 + 4 * k);
            if s > MAXREGSECT {
                break;
            }
            sectores_fat.push(s);
        }
        let mut s = primer_difat;
        let mut vistos = 0u64;
        let mut buf = vec![0u8; tam_sector as usize];
        while (sectores_fat.len() as u64) < n_sectores_fat && s <= MAXREGSECT {
            vistos += 1;
            if vistos > n_difat.max(1) + 1 {
                return Err(Error::CfbRoto("cadena de la DIFAT"));
            }
            cfb.leer_sector(s, &mut buf)?;
            for k in 0..por_sector - 1 {
                if sectores_fat.len() as u64 >= n_sectores_fat {
                    break;
                }
                let f = u32_en(&buf, 4 * k);
                if f <= MAXREGSECT {
                    sectores_fat.push(f);
                }
            }
            s = u32_en(&buf, 4 * (por_sector - 1));
        }

        // La FAT: un u32 por sector. Solo hace falta para los sectores que
        // existen en el archivo; lo de mas alla se recorta.
        let mut fat = Vec::with_capacity(sectores_fat.len() * por_sector);
        for &sf in &sectores_fat {
            cfb.leer_sector(sf, &mut buf)?;
            fat.extend((0..por_sector).map(|k| u32_en(&buf, 4 * k)));
        }
        fat.truncate(sectores_en_archivo as usize);
        cfb.fat = fat;

        // El directorio.
        let dir = cfb.leer_cadena(primer_dir, None)?;
        let n_ent = dir.len() / TAM_ENTRADA;
        if n_ent == 0 {
            return Err(Error::CfbRoto("directorio vacio"));
        }
        if n_ent > cfb.limites.max_entradas {
            return Err(Error::Limite("demasiadas entradas en el directorio"));
        }

        // La mini FAT.
        if n_mini_fat > 0 && primer_mini_fat <= MAXREGSECT {
            let bytes = cfb.leer_cadena(primer_mini_fat, Some(n_mini_fat * tam_sector))?;
            cfb.mini_fat = bytes.chunks_exact(4).map(|c| u32_en(c, 0)).collect();
        }

        cfb.leer_directorio(&dir, mayor)?;
        Ok(cfb)
    }

    fn pos_sector(&self, s: u32) -> Resultado<u64> {
        if s > MAXREGSECT {
            return Err(Error::CfbRoto("sector especial en una cadena"));
        }
        let pos = (u64::from(s) + 1) << self.desplaz;
        if pos >= self.origen.largo() {
            return Err(Error::CfbRoto("sector fuera del archivo"));
        }
        Ok(pos)
    }

    fn leer_sector(&mut self, s: u32, buf: &mut [u8]) -> Resultado<()> {
        let pos = self.pos_sector(s)?;
        let disponible = (self.origen.largo() - pos).min(buf.len() as u64) as usize;
        // El ultimo sector puede venir corto: se rellena con ceros.
        buf[disponible..].fill(0);
        self.origen.leer_en(pos, &mut buf[..disponible])?;
        Ok(())
    }

    /// Los sectores de una cadena de la FAT, comprobando que no da vueltas.
    fn cadena(&self, inicio: u32, max: Option<u64>) -> Resultado<Vec<u32>> {
        let mut v = Vec::new();
        let mut s = inicio;
        let tope = self.fat.len() as u64;
        while s != FIN_DE_CADENA {
            if s > MAXREGSECT || u64::from(s) >= tope {
                if s == SIN_FLUJO && v.is_empty() {
                    break;
                }
                return Err(Error::CfbRoto("sector invalido en una cadena"));
            }
            if v.len() as u64 >= tope {
                return Err(Error::CfbRoto("una cadena da vueltas"));
            }
            v.push(s);
            if let Some(m) = max
                && v.len() as u64 * self.tam_sector >= m
            {
                break;
            }
            s = self.fat[s as usize];
        }
        Ok(v)
    }

    /// Lee los sectores dados, juntando los seguidos en una sola lectura.
    fn leer_sectores(&mut self, sectores: &[u32], tam: u64) -> Resultado<Vec<u8>> {
        let tam = usize::try_from(tam).map_err(|_| Error::Limite("flujo demasiado grande"))?;
        let mut out = vec![0u8; tam];
        let ts = self.tam_sector as usize;
        let mut i = 0;
        let mut escrito = 0usize;
        while i < sectores.len() && escrito < tam {
            let mut j = i + 1;
            while j < sectores.len() && sectores[j] == sectores[j - 1].wrapping_add(1) {
                j += 1;
            }
            let pos = self.pos_sector(sectores[i])?;
            let quiere = ((j - i) * ts).min(tam - escrito);
            let hay = (self.origen.largo() - pos) as usize;
            if quiere > hay {
                return Err(Error::CfbRoto("el flujo pasa del final del archivo"));
            }
            self.origen
                .leer_en(pos, &mut out[escrito..escrito + quiere])?;
            escrito += quiere;
            i = j;
        }
        if escrito < tam {
            return Err(Error::CfbRoto("cadena mas corta que el flujo"));
        }
        Ok(out)
    }

    /// Una cadena entera (o hasta `tam` bytes) como bytes.
    fn leer_cadena(&mut self, inicio: u32, tam: Option<u64>) -> Resultado<Vec<u8>> {
        let sectores = self.cadena(inicio, tam)?;
        let total = sectores.len() as u64 * self.tam_sector;
        let tam = tam.map_or(total, |t| t.min(total));
        if tam > self.limites.max_flujo {
            return Err(Error::Limite("flujo demasiado grande"));
        }
        self.leer_sectores(&sectores, tam)
    }

    fn leer_directorio(&mut self, dir: &[u8], mayor: u16) -> Resultado<()> {
        struct Cruda {
            nombre: String,
            tipo: u8,
            izq: u32,
            der: u32,
            hijo: u32,
            inicio: u32,
            tam: u64,
        }
        let crudas: Vec<Cruda> = dir
            .chunks_exact(TAM_ENTRADA)
            .map(|e| {
                let largo = (u16_en(e, 64) as usize).min(64);
                let unidades: Vec<u16> = e[..largo.saturating_sub(2)]
                    .chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .collect();
                let nombre = String::from_utf16_lossy(&unidades);
                let mut tam = u64_en(e, 120);
                if mayor == 3 {
                    // [MS-CFB] 2.6.3: en la version 3 la mitad alta puede traer basura.
                    tam &= 0xFFFF_FFFF;
                }
                Cruda {
                    nombre,
                    tipo: e[66],
                    izq: u32_en(e, 68),
                    der: u32_en(e, 72),
                    hijo: u32_en(e, 76),
                    inicio: u32_en(e, 116),
                    tam,
                }
            })
            .collect();
        let raiz = &crudas[0];
        if raiz.tipo != 5 {
            return Err(Error::CfbRoto("la primera entrada no es la raiz"));
        }
        // El mini flujo vive en la cadena de la raiz.
        let tam_mini_flujo = raiz.tam;
        if tam_mini_flujo > 0 {
            self.mini_sectores = self.cadena(raiz.inicio, Some(tam_mini_flujo))?;
            if (self.mini_sectores.len() as u64) * self.tam_sector < tam_mini_flujo {
                return Err(Error::CfbRoto("mini flujo mas corto que lo declarado"));
            }
        }
        self.entradas.push(Entrada {
            ruta: String::new(),
            tipo: Tipo::Raiz,
            inicio: raiz.inicio,
            tam: raiz.tam,
        });
        // Recorrido del arbol (rojo-negro) sin recursion y sin repetir nodos.
        let mut visto = vec![false; crudas.len()];
        visto[0] = true;
        let mut pila: Vec<(u32, String)> = vec![(raiz.hijo, String::new())];
        while let Some((id, padre)) = pila.pop() {
            if id == SIN_FLUJO {
                continue;
            }
            let i = id as usize;
            if i >= crudas.len() || visto[i] {
                // Un arbol con ciclos o con hijos fuera de rango: se ignora la rama.
                continue;
            }
            visto[i] = true;
            let c = &crudas[i];
            pila.push((c.izq, padre.clone()));
            pila.push((c.der, padre.clone()));
            let ruta = if padre.is_empty() {
                c.nombre.clone()
            } else {
                format!("{padre}/{}", c.nombre)
            };
            match c.tipo {
                1 => {
                    pila.push((c.hijo, ruta.clone()));
                    self.entradas.push(Entrada {
                        ruta,
                        tipo: Tipo::Almacen,
                        inicio: 0,
                        tam: 0,
                    });
                }
                2 => self.entradas.push(Entrada {
                    ruta,
                    tipo: Tipo::Flujo,
                    inicio: c.inicio,
                    tam: c.tam,
                }),
                _ => {}
            }
        }
        self.entradas.sort_by(|a, b| a.ruta.cmp(&b.ruta));
        Ok(())
    }

    /// Todas las entradas (almacenes y flujos), ordenadas por ruta.
    pub fn entradas(&self) -> &[Entrada] {
        &self.entradas
    }

    /// Busca un flujo por su ruta (`Global/Latest`). Sin distinguir
    /// mayusculas si no esta tal cual, como pide [MS-CFB].
    pub fn buscar(&self, ruta: &str) -> Option<&Entrada> {
        let flujo = |e: &&Entrada| e.tipo == Tipo::Flujo;
        self.entradas
            .binary_search_by(|e| e.ruta.as_str().cmp(ruta))
            .ok()
            .map(|i| &self.entradas[i])
            .filter(flujo)
            .or_else(|| {
                self.entradas
                    .iter()
                    .filter(flujo)
                    .find(|e| e.ruta.eq_ignore_ascii_case(ruta))
            })
    }

    /// Lee un flujo entero (hasta `max` bytes; si es mas grande, error).
    pub fn leer(&mut self, ruta: &str, max: u64) -> Resultado<Vec<u8>> {
        let e = self
            .buscar(ruta)
            .ok_or_else(|| Error::SinFlujo(ruta.to_string()))?
            .clone();
        self.leer_entrada(&e, max)
    }

    /// Abre un flujo para leerlo **de a trozos** ([`Cfb::leer_trozo`]): asi
    /// quien lo descomprime no tiene que tener guardado entero un flujo de
    /// cien megas (una particion). Los mismos topes que [`Cfb::leer`].
    pub fn abrir_trozos(&mut self, ruta: &str, max: u64) -> Resultado<Trozos> {
        let e = self
            .buscar(ruta)
            .ok_or_else(|| Error::SinFlujo(ruta.to_string()))?
            .clone();
        if e.tam > max.min(self.limites.max_flujo) {
            return Err(Error::Limite("flujo mas grande que el tope"));
        }
        if e.tam < self.corte_mini {
            // Un flujo chico (del mini flujo): entero, que son 4 KB como mucho.
            let chico = self.leer_entrada(&e, max)?;
            return Ok(Trozos {
                sectores: Vec::new(),
                tam: e.tam,
                leido: 0,
                chico: Some(chico),
            });
        }
        let sectores = self.cadena(e.inicio, Some(e.tam))?;
        if (sectores.len() as u64).saturating_mul(self.tam_sector) < e.tam {
            return Err(Error::CfbRoto("cadena mas corta que el flujo"));
        }
        Ok(Trozos {
            sectores,
            tam: e.tam,
            leido: 0,
            chico: None,
        })
    }

    /// Agrega a `out` los siguientes bytes del flujo: unos `n` (redondeados
    /// a sectores enteros), o los que queden. Devuelve cuantos; 0 al final.
    pub fn leer_trozo(&mut self, t: &mut Trozos, n: usize, out: &mut Vec<u8>) -> Resultado<usize> {
        let falta = t.tam - t.leido;
        if falta == 0 {
            return Ok(0);
        }
        if let Some(chico) = t.chico.as_ref() {
            out.extend_from_slice(chico);
            t.leido = t.tam;
            return Ok(chico.len());
        }
        let ts = self.tam_sector;
        // Siempre se va por sectores enteros: `leido` es multiplo del sector.
        let primero = (t.leido / ts) as usize;
        let cuantos = (n as u64).div_ceil(ts).max(1) as usize;
        let hasta = primero.saturating_add(cuantos).min(t.sectores.len());
        let quiere = (((hasta - primero) as u64) * ts).min(falta);
        let trozo = self.leer_sectores(&t.sectores[primero..hasta], quiere)?;
        out.extend_from_slice(&trozo);
        t.leido += quiere;
        Ok(trozo.len())
    }

    /// Lee los primeros `n` bytes de un flujo (o menos si es mas corto).
    pub fn leer_inicio(&mut self, ruta: &str, n: u64) -> Resultado<Vec<u8>> {
        let mut e = self
            .buscar(ruta)
            .ok_or_else(|| Error::SinFlujo(ruta.to_string()))?
            .clone();
        e.tam = e.tam.min(n);
        self.leer_entrada(&e, n)
    }

    fn leer_entrada(&mut self, e: &Entrada, max: u64) -> Resultado<Vec<u8>> {
        if e.tam > max.min(self.limites.max_flujo) {
            return Err(Error::Limite("flujo mas grande que el tope"));
        }
        if e.tam == 0 {
            return Ok(Vec::new());
        }
        if e.tam < self.corte_mini {
            return self.leer_mini(e.inicio, e.tam);
        }
        let sectores = self.cadena(e.inicio, Some(e.tam))?;
        self.leer_sectores(&sectores, e.tam)
    }

    /// Un flujo chico: sectores de 64 bytes dentro del mini flujo.
    fn leer_mini(&mut self, inicio: u32, tam: u64) -> Resultado<Vec<u8>> {
        let tope = self.mini_fat.len() as u64;
        let mut out = Vec::with_capacity(tam as usize);
        let mut s = inicio;
        let mut pasos = 0u64;
        let por_sector = self.tam_sector / self.tam_mini;
        let mut buf = [0u8; 64];
        while (out.len() as u64) < tam {
            if s > MAXREGSECT || u64::from(s) >= tope {
                return Err(Error::CfbRoto("mini cadena invalida"));
            }
            pasos += 1;
            if pasos > tope {
                return Err(Error::CfbRoto("una mini cadena da vueltas"));
            }
            let sector_mayor = u64::from(s) / por_sector;
            let dentro = (u64::from(s) % por_sector) * self.tam_mini;
            let real = *self
                .mini_sectores
                .get(sector_mayor as usize)
                .ok_or(Error::CfbRoto("mini sector fuera del mini flujo"))?;
            let pos = self.pos_sector(real)? + dentro;
            let falta = (tam - out.len() as u64).min(64) as usize;
            if pos + falta as u64 > self.origen.largo() {
                return Err(Error::CfbRoto("mini sector fuera del archivo"));
            }
            self.origen.leer_en(pos, &mut buf[..falta])?;
            out.extend_from_slice(&buf[..falta]);
            s = self.mini_fat[s as usize];
        }
        Ok(out)
    }
}
