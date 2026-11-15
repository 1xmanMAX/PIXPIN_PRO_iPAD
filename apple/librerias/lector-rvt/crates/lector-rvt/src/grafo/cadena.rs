//! Los registros de una particion: dos por elemento.
//!
//! Medido aqui sobre las muestras de 2016 a 2027 (la cadena de cabeceras la
//! describieron antes STE1200, jakobhirn-bit y puzzbobb en la discusion #112
//! de rvt-rs y en sus RE-35, RE-136 y RE-140; el cuerpo y la forma comun de
//! los dos son medida propia). Cada registro es
//!
//! ```text
//! id      u32 (2016-2023) o u64 (2024+)   el ElementId
//! [suma]  u32                              solo en los cuerpos (¿suma de comprobacion?)
//! tam     u32                              bytes del objeto
//! objeto  tam bytes: u16 etiqueta de su clase y sus campos (ver `objeto`)
//! eco     u32                              tam otra vez
//! ```
//!
//! Una particion descomprimida es: la cadena de **cabeceras** (objetos
//! `ElementHeader`: categoria, clase, caja, padres) de los elementos del
//! documento, un preambulo corto, la cadena de **cuerpos** (el objeto del
//! elemento: `FamilyInstance`, `SWall`, `Level`…) y luego, por cada familia
//! cargada, otra vez cabeceras y cuerpos de su propio documento (con ids que
//! no estan en `Global/ElemTable`). [`recorrer`] encuentra todos y numera los
//! documentos.
//!
//! Lo que rvt-rs llama «la cola de 16 bytes con una bandera `0` o
//! `0x0100_0000`» son en realidad los ultimos campos del objeto
//! `ElementHeader` (tres mapas vacios y un bool) y el eco.

/// El ancho de los ids.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum Sobre {
    /// Revit 2016-2023: ids de 32 bits.
    Bits32,
    /// Revit 2024+: ids de 64 bits.
    Bits64,
}

impl Sobre {
    /// El sobre que usa una version (el ano).
    pub fn de_version(version: u32) -> Self {
        if version >= 2024 || version == 0 {
            Sobre::Bits64
        } else {
            Sobre::Bits32
        }
    }
    /// Bytes de un ElementId.
    pub fn ancho_id(self) -> usize {
        match self {
            Sobre::Bits32 => 4,
            Sobre::Bits64 => 8,
        }
    }
    /// Donde esta la etiqueta en una cabecera.
    pub fn en_etiqueta(self) -> usize {
        self.ancho_id() + 4
    }
}

/// Que registro es.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum Clase {
    /// Un `ElementHeader`.
    Cabecera,
    /// El objeto del elemento.
    Cuerpo,
}

/// Un registro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Tramo {
    pub clase: Clase,
    /// El ElementId.
    pub id: u64,
    /// La suma de los cuerpos.
    pub suma: u32,
    /// Donde empieza el registro.
    pub inicio: usize,
    /// Donde empieza el objeto (su etiqueta).
    pub objeto: usize,
    /// Donde termina el objeto (y esta el eco).
    pub fin: usize,
    /// La etiqueta de la clase del objeto.
    pub etiqueta: u16,
    /// Documento: 0 el del archivo, 1… las familias cargadas.
    pub documento: u16,
}

impl Tramo {
    /// Donde empieza el siguiente registro.
    pub fn siguiente(&self) -> usize {
        self.fin + 4
    }
}

fn u16_en(d: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes(
        d.get(i..i.checked_add(2)?)?.try_into().ok()?,
    ))
}
fn u32_en(d: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        d.get(i..i.checked_add(4)?)?.try_into().ok()?,
    ))
}
fn u64_en(d: &[u8], i: usize) -> Option<u64> {
    Some(u64::from_le_bytes(
        d.get(i..i.checked_add(8)?)?.try_into().ok()?,
    ))
}

/// Lo que hace falta para reconocer registros.
#[derive(Debug, Clone, Copy)]
pub struct Reglas {
    pub sobre: Sobre,
    /// La etiqueta de `ElementHeader`.
    pub cabecera: u16,
    /// La etiqueta mas alta del esquema.
    pub max_etiqueta: u16,
}

fn leer_id(d: &[u8], en: usize, s: Sobre) -> Option<u64> {
    match s {
        Sobre::Bits32 => u32_en(d, en).map(u64::from),
        Sobre::Bits64 => u64_en(d, en),
    }
}

/// Un registro de la forma `k` en `en`, si el eco cuadra.
pub fn registro_en(d: &[u8], en: usize, k: Clase, r: &Reglas) -> Option<Tramo> {
    let w = r.sobre.ancho_id();
    let (suma, en_tam) = match k {
        Clase::Cabecera => (0, en.checked_add(w)?),
        Clase::Cuerpo => (u32_en(d, en.checked_add(w)?)?, en + w + 4),
    };
    let tam = u32_en(d, en_tam)? as usize;
    if tam < 2 {
        return None;
    }
    let objeto = en_tam + 4;
    let etiqueta = u16_en(d, objeto)?;
    match k {
        Clase::Cabecera if etiqueta != r.cabecera => return None,
        Clase::Cuerpo if etiqueta == r.cabecera || etiqueta < 12 || etiqueta > r.max_etiqueta => {
            return None;
        }
        _ => {}
    }
    let fin = objeto.checked_add(tam)?;
    if u32_en(d, fin)? as usize != tam {
        return None;
    }
    let id = leer_id(d, en, r.sobre)?;
    // Un id de 64 bits que no cabe en 32 no es un ElementId de estos archivos.
    if id > u64::from(u32::MAX) {
        return None;
    }
    Some(Tramo {
        clase: k,
        id,
        suma,
        inicio: en,
        objeto,
        fin,
        etiqueta,
        documento: 0,
    })
}

fn cualquiera_en(d: &[u8], en: usize, r: &Reglas) -> Option<Tramo> {
    registro_en(d, en, Clase::Cabecera, r).or_else(|| registro_en(d, en, Clase::Cuerpo, r))
}

/// Recorre todos los registros de una particion descomprimida. Tras un corte
/// busca el siguiente registro que encadena con otro (o termina el flujo),
/// para no tomar bytes sueltos por un registro. `max` limita los registros.
pub fn recorrer(d: &[u8], r: &Reglas, max: usize) -> Vec<Tramo> {
    let mut out: Vec<Tramo> = Vec::new();
    let mut en = 0usize;
    let mut documento = 0u16;
    let mut hubo_cuerpos = false;
    while en < d.len() && out.len() < max {
        let t = match cualquiera_en(d, en, r) {
            Some(t) => Some(t),
            None => buscar(d, en + 1, r),
        };
        let Some(mut t) = t else { break };
        match t.clase {
            Clase::Cabecera if hubo_cuerpos => {
                documento = documento.saturating_add(1);
                hubo_cuerpos = false;
            }
            Clase::Cuerpo => hubo_cuerpos = true,
            _ => {}
        }
        t.documento = documento;
        en = t.siguiente();
        out.push(t);
    }
    out
}

/// El siguiente registro desde `desde` que encadena con otro o llega justo
/// al final.
fn buscar(d: &[u8], desde: usize, r: &Reglas) -> Option<Tramo> {
    let mut i = desde;
    while i + 12 <= d.len() {
        if let Some(t) = cualquiera_en(d, i, r) {
            let sig = t.siguiente();
            if sig == d.len() || cualquiera_en(d, sig, r).is_some() {
                return Some(t);
            }
        }
        i += 1;
    }
    None
}

/// Lo que se sabe de un registro cuando todavia no esta todo el flujo.
enum Visto {
    Si(Tramo),
    No,
    /// Hacen falta mas bytes para saberlo; si ya se leyo el tamano, donde
    /// terminaria.
    Falta(Option<usize>),
}

/// Como [`registro_en`], con los bytes que haya: lo que con el flujo entero
/// seria un registro, aqui es `Si` solo si ya esta entero; `No` solo si lo
/// que hay ya lo descarta.
fn registro_visto(d: &[u8], en: usize, k: Clase, r: &Reglas) -> Visto {
    let w = r.sobre.ancho_id();
    let Some(en_tam) = en.checked_add(match k {
        Clase::Cabecera => w,
        Clase::Cuerpo => w + 4,
    }) else {
        return Visto::No;
    };
    let Some(tam) = u32_en(d, en_tam) else {
        return Visto::Falta(None);
    };
    let tam = tam as usize;
    if tam < 2 {
        return Visto::No;
    }
    // El id ya esta (va antes del tamano).
    if leer_id(d, en, r.sobre).is_none_or(|id| id > u64::from(u32::MAX)) {
        return Visto::No;
    }
    let objeto = en_tam + 4;
    let Some(fin) = objeto.checked_add(tam) else {
        return Visto::No;
    };
    let Some(etiqueta) = u16_en(d, objeto) else {
        return Visto::Falta(Some(fin));
    };
    match k {
        Clase::Cabecera if etiqueta != r.cabecera => return Visto::No,
        Clase::Cuerpo if etiqueta == r.cabecera || etiqueta < 12 || etiqueta > r.max_etiqueta => {
            return Visto::No;
        }
        _ => {}
    }
    if u32_en(d, fin).is_none() {
        return Visto::Falta(Some(fin));
    }
    match registro_en(d, en, k, r) {
        Some(t) => Visto::Si(t),
        None => Visto::No,
    }
}

/// Un registro mas grande que esto no se espera: lo que diga medir mas
/// (bytes que no son un registro, leidos como si lo fueran) es basura.
const MAX_ESPERA: usize = 64 * 1024 * 1024;
/// Y una cabecera (`ElementHeader`: unos cientos de bytes), mas que esto.
const MAX_ESPERA_CABECERA: usize = 4 * 1024 * 1024;

/// Como `cualquiera_en`, con los bytes que haya. Una cabecera gana a un
/// cuerpo: mientras no se sepa si es cabecera, no se sabe nada.
///
/// Lo que diria medir mas de lo que mide un registro no lo es (`No`, sin
/// esperar a tener esos bytes). Pasa de verdad: un cuerpo cuyo objeto mide
/// justo lo que vale la etiqueta de `ElementHeader` se lee, como cabecera,
/// con su suma de comprobacion por tamano (gigas) y la etiqueta correcta;
/// no por eso deja de ser un cuerpo.
fn cualquiera_visto(d: &[u8], en: usize, r: &Reglas) -> Visto {
    let de_mas = |v: &Visto, tope: usize| matches!(v, Visto::Falta(Some(fin)) if fin.saturating_sub(en) > tope);
    let cabecera = registro_visto(d, en, Clase::Cabecera, r);
    if !matches!(cabecera, Visto::No) && !de_mas(&cabecera, MAX_ESPERA_CABECERA) {
        return cabecera;
    }
    let cuerpo = registro_visto(d, en, Clase::Cuerpo, r);
    if de_mas(&cuerpo, MAX_ESPERA) {
        return Visto::No;
    }
    cuerpo
}

/// **Donde termina el documento del archivo**, mirando el flujo mientras se
/// descomprime. Una particion trae primero el documento (cabeceras y
/// cuerpos) y detras, uno tras otro, los de las familias cargadas, que
/// nadie lee y que suelen ser la mitad de los bytes: sabiendo donde empieza
/// el segundo documento se deja de descomprimir ahi.
///
/// Sigue la misma cadena que [`recorrer`] y da el principio de la primera
/// cabecera que viene despues de un cuerpo (lo que `recorrer` numera como
/// documento 1). Con los bytes que hay hasta el corte, `recorrer` da los
/// mismos registros del documento 0 que con el flujo entero. Si algo no
/// cuadra (un registro que no termina de llegar), no da corte y se
/// descomprime todo, como siempre.
#[derive(Debug, Clone, Default)]
pub struct Frontera {
    c: Caminante,
}

impl Frontera {
    /// Con lo descomprimido hasta ahora (`d` crece de una llamada a otra):
    /// donde empieza el segundo documento, si ya se llego.
    pub fn avanzar(&mut self, d: &[u8], r: &Reglas) -> Option<usize> {
        loop {
            let t = self.c.siguiente(d, r)?;
            if t.documento > 0 {
                return Some(t.inicio);
            }
        }
    }
}

/// **La cadena de registros, mientras el flujo va llegando**: lo mismo que
/// [`recorrer`], de a un registro y con los bytes que haya. Quien lo usa
/// puede ir soltando lo ya recorrido ([`Caminante::correr`]): asi una
/// particion se lee sin tenerla entera descomprimida.
///
/// [`Caminante::siguiente`] da un registro solo cuando ya esta entero y se
/// sabe que lo es (tras un corte de la cadena, cuando encadena con otro);
/// al acabarse el flujo, [`Caminante::resto`] da los que quedan.
#[derive(Debug, Clone, Default)]
pub struct Caminante {
    en: usize,
    hubo_cuerpos: bool,
    documento: u16,
    /// Tras un corte de la cadena: desde donde se busca el siguiente registro.
    buscando: Option<usize>,
}

impl Caminante {
    /// Desde donde hacen falta los bytes: lo de antes ya se recorrio.
    pub fn pendiente(&self) -> usize {
        self.buscando.map_or(self.en, |b| b.max(self.en))
    }

    /// Se quitaron `k` bytes del principio de `d` (`k` no pasa de
    /// [`Caminante::pendiente`]).
    pub fn correr(&mut self, k: usize) {
        self.en = self.en.saturating_sub(k);
        if let Some(b) = self.buscando.as_mut() {
            *b = b.saturating_sub(k);
        }
    }

    fn apuntar(&mut self, t: &mut Tramo) {
        match t.clase {
            Clase::Cabecera if self.hubo_cuerpos => {
                self.documento = self.documento.saturating_add(1);
                self.hubo_cuerpos = false;
            }
            Clase::Cuerpo => self.hubo_cuerpos = true,
            Clase::Cabecera => {}
        }
        t.documento = self.documento;
        self.en = t.siguiente();
    }

    /// El siguiente registro, con lo descomprimido hasta ahora (`d` crece
    /// de una llamada a otra); `None` si hay que esperar mas bytes.
    pub fn siguiente(&mut self, d: &[u8], r: &Reglas) -> Option<Tramo> {
        loop {
            let mut t = match self.buscando {
                None => match cualquiera_visto(d, self.en, r) {
                    Visto::Si(t) => t,
                    Visto::Falta(_) => return None,
                    Visto::No => {
                        self.buscando = Some(self.en + 1);
                        continue;
                    }
                },
                Some(desde) => self.buscar(d, desde, r)?,
            };
            self.buscando = None;
            self.apuntar(&mut t);
            return Some(t);
        }
    }

    /// Los registros que quedan cuando `d` ya es todo lo que hay (el flujo
    /// se acabo): como [`recorrer`] desde donde iba. `max` los limita.
    pub fn resto(&mut self, d: &[u8], r: &Reglas, max: usize) -> Vec<Tramo> {
        let mut out = Vec::new();
        while self.en < d.len() && out.len() < max {
            let t = match self.buscando.take() {
                Some(desde) => buscar(d, desde, r),
                None => match cualquiera_en(d, self.en, r) {
                    Some(t) => Some(t),
                    None => buscar(d, self.en + 1, r),
                },
            };
            let Some(mut t) = t else {
                self.en = d.len();
                break;
            };
            self.apuntar(&mut t);
            out.push(t);
        }
        out
    }

    /// Como `buscar`, con los bytes que haya: `None` si hay que esperar
    /// (y se acuerda de por donde iba).
    fn buscar(&mut self, d: &[u8], desde: usize, r: &Reglas) -> Option<Tramo> {
        let mut i = desde;
        loop {
            self.buscando = Some(i);
            match cualquiera_visto(d, i, r) {
                Visto::Si(t) => match cualquiera_visto(d, t.siguiente(), r) {
                    Visto::Si(_) => return Some(t),
                    Visto::Falta(_) => return None,
                    Visto::No => {}
                },
                Visto::Falta(_) => return None,
                Visto::No => {}
            }
            i += 1;
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// La frontera, dando el flujo de a `paso` bytes: el corte es donde
    /// `recorrer` empieza el documento 1, y con lo de antes del corte
    /// `recorrer` da los mismos registros del documento 0.
    fn frontera_por_pasos(d: &[u8], r: &Reglas, paso: usize) -> Option<usize> {
        let mut f = Frontera::default();
        let mut hasta = 0;
        while hasta < d.len() {
            hasta = (hasta + paso).min(d.len());
            if let Some(c) = f.avanzar(&d[..hasta], r) {
                return Some(c);
            }
        }
        None
    }

    #[test]
    fn la_frontera_del_documento() {
        let r = Reglas {
            sobre: Sobre::Bits64,
            cabecera: 1439,
            max_etiqueta: 4000,
        };
        // Documento 0 (con su preambulo entre cabeceras y cuerpos) y dos familias.
        let mut d = cab(5, &[1, 2, 3]);
        d.extend(cab(9, &[4; 20]));
        d.extend([0xffu8; 16]);
        d.extend(cue(5, 1894, &[7; 900]));
        d.extend(cue(9, 900, &[0; 3]));
        let fin0 = d.len();
        d.extend(cab(70_000, &[0; 8]));
        d.extend(cue(70_000, 37, &[1]));
        d.extend(cab(70_001, &[0; 8]));
        d.extend(cue(70_001, 37, &[1; 50]));
        let entero = recorrer(&d, &r, 1000);
        let del_0: Vec<Tramo> = entero
            .iter()
            .copied()
            .filter(|t| t.documento == 0)
            .collect();
        assert_eq!(del_0.len(), 4);
        for paso in [1, 2, 3, 7, 16, 100, 1000, d.len()] {
            let corte = frontera_por_pasos(&d, &r, paso);
            assert_eq!(corte, Some(fin0), "paso {paso}");
            assert_eq!(recorrer(&d[..fin0], &r, 1000), del_0);
        }
        // Un preambulo que parece el principio de un cuerpo enorme (un
        // tamano de gigas con una etiqueta que vale): no se espera por el.
        let mut e = cab(5, &[1, 2, 3]);
        e.extend(0u64.to_le_bytes());
        e.extend(0u32.to_le_bytes());
        e.extend(0xF000_0000u32.to_le_bytes());
        e.extend(900u16.to_le_bytes());
        e.extend([0u8; 6]);
        e.extend(cue(5, 1894, &[7; 40]));
        e.extend(cue(6, 1894, &[7; 40]));
        let fin_e = e.len();
        e.extend(cab(70_000, &[0; 8]));
        e.extend(cue(70_000, 37, &[1]));
        assert_eq!(
            recorrer(&e, &r, 1000)
                .iter()
                .filter(|t| t.documento == 0)
                .count(),
            3
        );
        for paso in [1, 5, 64, e.len()] {
            assert_eq!(frontera_por_pasos(&e, &r, paso), Some(fin_e), "paso {paso}");
        }
        // Un solo documento, o un flujo cortado a medias: sin corte (y sin panico).
        assert_eq!(frontera_por_pasos(&d[..fin0], &r, 5), None);
        for hasta in 0..d.len() {
            let c = frontera_por_pasos(&d[..hasta], &r, 11);
            assert!(
                c.is_none() || c == Some(fin0),
                "hasta {hasta}: {c:?} fin0 {fin0}"
            );
        }
        assert_eq!(frontera_por_pasos(&[], &r, 1), None);
        assert_eq!(frontera_por_pasos(&[0xAB; 4000], &r, 13), None);
    }

    /// El caminante dando el flujo de a `paso` bytes y soltando lo ya
    /// recorrido: los mismos registros que `recorrer` (con las posiciones
    /// en el flujo entero).
    fn caminar_por_pasos(d: &[u8], r: &Reglas, paso: usize) -> Vec<Tramo> {
        let mut c = Caminante::default();
        let mut v: Vec<u8> = Vec::new();
        let mut base = 0usize;
        let mut out = Vec::new();
        let absoluto = |mut t: Tramo, base: usize| {
            t.inicio += base;
            t.objeto += base;
            t.fin += base;
            t
        };
        for trozo in d.chunks(paso.max(1)) {
            v.extend_from_slice(trozo);
            while let Some(t) = c.siguiente(&v, r) {
                out.push(absoluto(t, base));
            }
            let k = c.pendiente();
            v.drain(..k);
            c.correr(k);
            base += k;
        }
        out.extend(c.resto(&v, r, 1000).into_iter().map(|t| absoluto(t, base)));
        out
    }

    #[test]
    fn el_caminante_da_lo_mismo_que_recorrer() {
        let r = Reglas {
            sobre: Sobre::Bits64,
            cabecera: 1439,
            max_etiqueta: 4000,
        };
        let mut d = cab(5, &[1, 2, 3]);
        d.extend(cab(9, &[4; 20]));
        d.extend([0xffu8; 16]);
        d.extend(cue(5, 1894, &[7; 900]));
        d.extend(cue(5, 37, &[7; 30]));
        d.extend([3u8; 7]);
        d.extend(cue(9, 900, &[0; 3]));
        d.extend(cab(70_000, &[0; 8]));
        d.extend(cue(70_000, 37, &[1]));
        d.extend(cab(70_001, &[0; 8]));
        d.extend(cue(70_001, 37, &[1; 50]));
        // Un cuerpo cuyo objeto mide lo que vale la etiqueta de la cabecera
        // (1439): leido como cabecera, su suma seria un tamano de gigas.
        let mut gemelo = cab(5, &[1, 2, 3]);
        gemelo.extend(cue(5, 1894, &[7; 20]));
        let en_suma = gemelo.len() + 8;
        gemelo.extend(cue(6, 907, &[5; 1437]));
        gemelo[en_suma..en_suma + 4].copy_from_slice(&0xF29A_0001u32.to_le_bytes());
        gemelo.extend(cue(7, 900, &[0; 3]));
        gemelo.extend(cab(70_000, &[0; 8]));
        gemelo.extend(cue(70_000, 37, &[1]));
        assert_eq!(recorrer(&gemelo, &r, 1000).len(), 6);
        let casos: Vec<Vec<u8>> = vec![
            d.clone(),
            gemelo,
            // Basura al final, un registro cortado, y nada.
            [d.clone(), vec![9u8; 33]].concat(),
            d[..d.len() - 5].to_vec(),
            Vec::new(),
            vec![0xAB; 3000],
        ];
        for caso in &casos {
            let entero = recorrer(caso, &r, 1000);
            for paso in [1, 2, 3, 7, 16, 100, 1000, caso.len().max(1)] {
                assert_eq!(caminar_por_pasos(caso, &r, paso), entero, "paso {paso}");
            }
        }
        for hasta in 0..d.len() {
            assert_eq!(
                caminar_por_pasos(&d[..hasta], &r, 11),
                recorrer(&d[..hasta], &r, 1000),
                "hasta {hasta}"
            );
        }
    }

    fn cab(id: u64, cuerpo: &[u8]) -> Vec<u8> {
        let mut obj = 1439u16.to_le_bytes().to_vec();
        obj.extend(cuerpo);
        let mut v = id.to_le_bytes().to_vec();
        v.extend((obj.len() as u32).to_le_bytes());
        v.extend(&obj);
        v.extend((obj.len() as u32).to_le_bytes());
        v
    }
    fn cue(id: u64, etiqueta: u16, cuerpo: &[u8]) -> Vec<u8> {
        let mut obj = etiqueta.to_le_bytes().to_vec();
        obj.extend(cuerpo);
        let mut v = id.to_le_bytes().to_vec();
        v.extend(0xABCDu32.to_le_bytes());
        v.extend((obj.len() as u32).to_le_bytes());
        v.extend(&obj);
        v.extend((obj.len() as u32).to_le_bytes());
        v
    }

    #[test]
    fn cabeceras_cuerpos_y_familias() {
        let r = Reglas {
            sobre: Sobre::Bits64,
            cabecera: 1439,
            max_etiqueta: 4000,
        };
        let mut d = cab(5, &[1, 2, 3]);
        d.extend(cab(9, &[4; 20]));
        d.extend([0xffu8; 16]);
        d.extend(cue(5, 1894, &[0; 9]));
        d.extend(cue(9, 900, &[0; 3]));
        d.extend(cab(70_000, &[0; 8]));
        d.extend(cue(70_000, 37, &[1]));
        let t = recorrer(&d, &r, 100);
        let v: Vec<_> = t.iter().map(|x| (x.clase, x.id, x.documento)).collect();
        assert_eq!(
            v,
            vec![
                (Clase::Cabecera, 5, 0),
                (Clase::Cabecera, 9, 0),
                (Clase::Cuerpo, 5, 0),
                (Clase::Cuerpo, 9, 0),
                (Clase::Cabecera, 70_000, 1),
                (Clase::Cuerpo, 70_000, 1),
            ]
        );
        assert_eq!(t[2].etiqueta, 1894);
        assert_eq!(t[2].suma, 0xABCD);
        for corte in 0..d.len() {
            let _ = recorrer(&d[..corte], &r, 100);
        }
    }
}
