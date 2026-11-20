//! **Donde cae cada pixel de una imagen** (Android 0.236,
//! `planos/civil/Georreferencia.kt` y lo geografico de `LectorTiff.kt`): la
//! afin de siempre de los SIG, de la esquina de un pixel (columna, fila; la
//! `(0, 0)` es la esquina de arriba a la izquierda) a coordenadas del mundo:
//!
//! ```text
//! X = a·col + b·fila + c        Y = d·col + e·fila + f
//! ```
//!
//! Sale de un world file (`.jgw`, `.pgw`, `.tfw`, `.wld`..., que dan el
//! centro del primer pixel), de las etiquetas de una GeoTIFF o del marco de
//! una IMAGE del plano. Los pixeles de la GeoTIFF los lee Windows (WIC); aqui
//! solo sus etiquetas, con todo tamano acotado (archivo no confiable).

/// La afin de una imagen (ver el modulo).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Georreferencia {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub e: f64,
    pub f: f64,
}

impl Georreferencia {
    pub fn x(&self, col: f64, fila: f64) -> f64 {
        self.a * col + self.b * fila + self.c
    }

    pub fn y(&self, col: f64, fila: f64) -> f64 {
        self.d * col + self.e * fila + self.f
    }

    /// Las cuatro esquinas de una imagen de `ancho` x `alto` pixeles:
    /// arriba-izquierda, arriba-derecha, abajo-derecha, abajo-izquierda.
    pub fn esquinas(&self, ancho: u32, alto: u32) -> [[f64; 2]; 4] {
        let (w, h) = (ancho as f64, alto as f64);
        [
            [self.x(0.0, 0.0), self.y(0.0, 0.0)],
            [self.x(w, 0.0), self.y(w, 0.0)],
            [self.x(w, h), self.y(w, h)],
            [self.x(0.0, h), self.y(0.0, h)],
        ]
    }

    /// La misma imagen con `factor` veces menos pixeles por lado.
    pub fn reducida(&self, factor: f64) -> Georreferencia {
        Georreferencia {
            a: self.a * factor,
            b: self.b * factor,
            d: self.d * factor,
            e: self.e * factor,
            ..*self
        }
    }

    pub fn valida(&self) -> bool {
        [self.a, self.b, self.c, self.d, self.e, self.f]
            .iter()
            .all(|v| v.is_finite())
            && (self.a * self.e - self.b * self.d).abs() > 1e-30
    }

    fn si_valida(self) -> Option<Georreferencia> {
        self.valida().then_some(self)
    }

    /// Un world file: seis numeros, uno por linea (A, D, B, E, C, F), con la
    /// x e y del **centro** del pixel de arriba a la izquierda. Acepta la
    /// coma decimal (algunos programas en espanol la escriben).
    pub fn de_world_file(texto: &str) -> Option<Georreferencia> {
        let mut n = Vec::with_capacity(6);
        for l in texto
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .take(6)
        {
            n.push(l.replace(',', ".").parse::<f64>().ok()?);
        }
        let [a, d, b, e, c, f] = <[f64; 6]>::try_from(n).ok()?;
        // Del centro del primer pixel a su esquina: medio pixel atras.
        Georreferencia {
            a,
            b,
            c: c - 0.5 * a - 0.5 * b,
            d,
            e,
            f: f - 0.5 * d - 0.5 * e,
        }
        .si_valida()
    }

    /// La de una IMAGE del plano: `esquina` es la de abajo a la izquierda y
    /// `u` y `v` lo que mide un pixel a lo ancho y a lo alto en el dibujo,
    /// para una imagen de `ancho_dwg` x `alto_dwg` pixeles. Otra imagen del
    /// mismo sitio con otros pixeles se estira al mismo marco.
    pub fn de_imagen_del_plano(
        esquina: [f64; 2],
        u: [f64; 2],
        v: [f64; 2],
        tamano_dwg: [f64; 2],
        ancho: u32,
        alto: u32,
    ) -> Georreferencia {
        let su = tamano_dwg[0] / ancho.max(1) as f64;
        let sv = tamano_dwg[1] / alto.max(1) as f64;
        // La fila 0 es la de arriba: arriba-izquierda = esquina + v·alto.
        Georreferencia {
            a: u[0] * su,
            b: -v[0] * sv,
            c: esquina[0] + v[0] * tamano_dwg[1],
            d: u[1] * su,
            e: -v[1] * sv,
            f: esquina[1] + v[1] * tamano_dwg[1],
        }
    }

    /// La de una GeoTIFF: con `ModelTransformation` (16 numeros por filas),
    /// o con un `ModelTiepoint` y su `ModelPixelScale`. `en_el_punto`:
    /// `RasterPixelIsPoint` (la referencia es el centro del pixel).
    pub fn de_geotiff(g: &EtiquetasGeo) -> Option<Georreferencia> {
        let medio = if g.en_el_punto() { 0.5 } else { 0.0 };
        if let Some(t) = g.transformacion.as_deref().filter(|t| t.len() >= 16) {
            return Georreferencia {
                a: t[0],
                b: t[1],
                c: t[3] - medio * (t[0] + t[1]),
                d: t[4],
                e: t[5],
                f: t[7] - medio * (t[4] + t[5]),
            }
            .si_valida();
        }
        let escala = g.escala.as_deref().filter(|e| e.len() >= 2)?;
        let enlace = g.enlace.as_deref().filter(|e| e.len() >= 6)?;
        let (i, j, x, y) = (enlace[0], enlace[1], enlace[3], enlace[4]);
        let (sx, sy) = (escala[0], escala[1]);
        Georreferencia {
            a: sx,
            b: 0.0,
            c: x - (i + medio) * sx,
            d: 0.0,
            e: -sy,
            f: y + (j + medio) * sy,
        }
        .si_valida()
    }
}

/// Las extensiones de world file de una imagen: `foto.jpg` → `jgw`, `jpgw`,
/// `wld`.
pub fn extensiones_de_world_file(imagen: &str) -> Vec<String> {
    let ext = imagen
        .rsplit_once('.')
        .map(|(_, e)| e.to_lowercase())
        .unwrap_or_default();
    let c: Vec<char> = ext.chars().collect();
    let mut v = Vec::new();
    if let (Some(p), Some(u)) = (c.first(), c.last())
        && c.len() >= 2
    {
        v.push(format!("{p}{u}w"));
        v.push(format!("{ext}w"));
    }
    v.push("wld".to_string());
    v.dedup();
    v
}

/// Lo geografico de la primera pagina de una GeoTIFF (y lo que mide).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EtiquetasGeo {
    pub ancho: u32,
    pub alto: u32,
    pub escala: Option<Vec<f64>>,
    pub enlace: Option<Vec<f64>>,
    pub transformacion: Option<Vec<f64>>,
    pub claves: Option<Vec<u16>>,
}

impl EtiquetasGeo {
    /// El valor de una clave del `GeoKeyDirectory` que va en linea.
    pub fn clave(&self, id: u16) -> Option<u16> {
        let k = self.claves.as_deref()?;
        let n = *k.get(3)? as usize;
        (0..n).find_map(|i| {
            let b = 4 + 4 * i;
            let e = k.get(b..b + 4)?;
            (e[0] == id && e[1] == 0).then_some(e[3])
        })
    }

    /// El codigo EPSG (`ProjectedCSTypeGeoKey`, o el geografico).
    pub fn epsg(&self) -> Option<u32> {
        let vale = |c: u16| (1024..=32766).contains(&c).then_some(c as u32);
        self.clave(3072)
            .and_then(vale)
            .or_else(|| self.clave(2048).and_then(vale))
    }

    /// `RasterPixelIsPoint`.
    pub fn en_el_punto(&self) -> bool {
        self.clave(1025) == Some(2)
    }

    pub fn es_geo(&self) -> bool {
        self.escala.is_some() || self.transformacion.is_some() || self.claves.is_some()
    }
}

/// Quien da los bytes de la TIFF: `(desde, cuantos)` o `None` si se sale.
pub type LeerBytes<'a> = dyn FnMut(u64, usize) -> Option<Vec<u8>> + 'a;

/// **Las etiquetas geograficas de la primera pagina** de una TIFF (clasica
/// o BigTIFF). `None` si no es una TIFF. Lee poco: la cabecera, el IFD y los
/// valores de las cuatro etiquetas que importan, cada uno acotado.
pub fn etiquetas_geotiff(tamano: u64, leer: &mut LeerBytes) -> Option<EtiquetasGeo> {
    let cab = leer(0, 16.min(tamano as usize))?;
    if cab.len() < 8 {
        return None;
    }
    let le = match &cab[..2] {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let u16_ = |b: &[u8]| {
        let a = [b[0], b[1]];
        if le {
            u16::from_le_bytes(a)
        } else {
            u16::from_be_bytes(a)
        }
    };
    let u32_ = |b: &[u8]| {
        let a = [b[0], b[1], b[2], b[3]];
        if le {
            u32::from_le_bytes(a)
        } else {
            u32::from_be_bytes(a)
        }
    };
    let u64_ = |b: &[u8]| {
        let mut a = [0u8; 8];
        a.copy_from_slice(&b[..8]);
        if le {
            u64::from_le_bytes(a)
        } else {
            u64::from_be_bytes(a)
        }
    };
    let grande = match u16_(&cab[2..4]) {
        42 => false,
        43 => true,
        _ => return None,
    };
    if grande && cab.len() < 16 {
        return None;
    }
    let ifd = if grande {
        u64_(&cab[8..16])
    } else {
        u32_(&cab[4..8]) as u64
    };
    let ancho_cuenta = if grande { 8 } else { 2 };
    let nb = leer(ifd, ancho_cuenta)?;
    let n = if grande { u64_(&nb) } else { u16_(&nb) as u64 };
    if n == 0 || n > 4096 {
        return None;
    }
    let tam_entrada = if grande { 20 } else { 12 };
    let entradas = leer(ifd + ancho_cuenta as u64, n as usize * tam_entrada)?;
    let mut g = EtiquetasGeo::default();
    for e in entradas.chunks_exact(tam_entrada) {
        let tag = u16_(&e[0..2]);
        let tipo = u16_(&e[2..4]);
        let cuenta = if grande {
            u64_(&e[4..12])
        } else {
            u32_(&e[4..8]) as u64
        };
        let tam_tipo: u64 = match tipo {
            3 => 2,
            4 => 4,
            12 => 8,
            16 => 8,
            _ => continue,
        };
        if !matches!(tag, 256 | 257 | 33550 | 33922 | 34264 | 34735) {
            continue;
        }
        let total = cuenta.saturating_mul(tam_tipo);
        if total == 0 || total > 1 << 20 {
            continue;
        }
        let en_linea = if grande { 8 } else { 4 };
        let valor_en = if grande { 12 } else { 8 };
        let crudo = if total <= en_linea {
            e[valor_en..valor_en + total as usize].to_vec()
        } else {
            let o = if grande {
                u64_(&e[12..20])
            } else {
                u32_(&e[8..12]) as u64
            };
            if o.saturating_add(total) > tamano {
                continue;
            }
            match leer(o, total as usize) {
                Some(b) if b.len() == total as usize => b,
                _ => continue,
            }
        };
        let enteros = |c: &[u8]| -> Vec<u64> {
            c.chunks_exact(tam_tipo as usize)
                .map(|x| match tam_tipo {
                    2 => u16_(x) as u64,
                    4 => u32_(x) as u64,
                    _ => u64_(x),
                })
                .collect()
        };
        let reales =
            |c: &[u8]| -> Vec<f64> { c.chunks_exact(8).map(|x| f64::from_bits(u64_(x))).collect() };
        match (tag, tipo) {
            (256, _) => g.ancho = enteros(&crudo).first().copied().unwrap_or(0) as u32,
            (257, _) => g.alto = enteros(&crudo).first().copied().unwrap_or(0) as u32,
            (33550, 12) => g.escala = Some(reales(&crudo)),
            (33922, 12) => g.enlace = Some(reales(&crudo)),
            (34264, 12) => g.transformacion = Some(reales(&crudo)),
            (34735, 3) => g.claves = Some(enteros(&crudo).into_iter().map(|v| v as u16).collect()),
            _ => {}
        }
    }
    Some(g)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn cerca(p: [f64; 2], x: f64, y: f64) {
        assert!(
            (p[0] - x).abs() < 1e-6 && (p[1] - y).abs() < 1e-6,
            "{p:?} != ({x}, {y})"
        );
    }

    #[test]
    fn un_world_file_da_el_centro_del_primer_pixel() {
        let g = Georreferencia::de_world_file("0.5\n0\n0\n-0.5\n1000.25\n2000.75\n").unwrap();
        let e = g.esquinas(100, 50);
        cerca(e[0], 1000.0, 2001.0);
        cerca(e[2], 1050.0, 1976.0);
        assert_eq!(
            Some(g),
            Georreferencia::de_world_file("0,5\r\n0\r\n\r\n0\r\n-0,5\r\n1000,25\r\n2000,75")
        );
        assert_eq!(Georreferencia::de_world_file("1\n2\n3"), None);
        assert_eq!(Georreferencia::de_world_file("0\n0\n0\n0\n1\n1"), None);
    }

    #[test]
    fn las_extensiones_del_world_file() {
        assert_eq!(
            extensiones_de_world_file("orto.jpg"),
            ["jgw", "jpgw", "wld"]
        );
        assert_eq!(
            extensiones_de_world_file("orto.TIF"),
            ["tfw", "tifw", "wld"]
        );
        assert_eq!(extensiones_de_world_file("orto"), ["wld"]);
    }

    #[test]
    fn la_image_del_plano_con_sus_vectores_u_y_v() {
        // 200 x 100 pixeles en (10, 20), girada 90°: u al norte, v al oeste.
        let g = Georreferencia::de_imagen_del_plano(
            [10.0, 20.0],
            [0.0, 0.1],
            [-0.1, 0.0],
            [200.0, 100.0],
            100,
            50,
        );
        let e = g.esquinas(100, 50);
        cerca(e[0], 0.0, 20.0);
        cerca(e[1], 0.0, 40.0);
        cerca(e[2], 10.0, 40.0);
        cerca(e[3], 10.0, 20.0);
        cerca(g.reducida(4.0).esquinas(25, 13)[0], 0.0, 20.0);
    }

    /// Una GeoTIFF de cabecera (sin pixeles que importen), little-endian.
    fn geotiff(escala: &[f64], enlace: &[f64], epsg: u16) -> Vec<u8> {
        let claves: [u16; 12] = [1, 1, 0, 2, 1024, 0, 1, 1, 3072, 0, 1, epsg];
        let mut extra: Vec<u8> = Vec::new();
        let n = 5u16;
        let inicio_extra = 8 + 2 + n as u32 * 12 + 4;
        let mut ent: Vec<u8> = Vec::new();
        let mut poner = |id: u16, tipo: u16, cuenta: u32, valor: Vec<u8>, ent: &mut Vec<u8>| {
            ent.extend(id.to_le_bytes());
            ent.extend(tipo.to_le_bytes());
            ent.extend(cuenta.to_le_bytes());
            if valor.len() <= 4 {
                let mut v = valor.clone();
                v.resize(4, 0);
                ent.extend(v);
            } else {
                ent.extend((inicio_extra + extra.len() as u32).to_le_bytes());
                extra.extend(valor);
            }
        };
        poner(256, 4, 1, 40u32.to_le_bytes().to_vec(), &mut ent);
        poner(257, 4, 1, 20u32.to_le_bytes().to_vec(), &mut ent);
        let d = |v: &[f64]| v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
        poner(33550, 12, escala.len() as u32, d(escala), &mut ent);
        poner(33922, 12, enlace.len() as u32, d(enlace), &mut ent);
        let k: Vec<u8> = claves.iter().flat_map(|x| x.to_le_bytes()).collect();
        poner(34735, 3, claves.len() as u32, k, &mut ent);
        let mut b = b"II*\0".to_vec();
        b.extend(8u32.to_le_bytes());
        b.extend(n.to_le_bytes());
        b.extend(ent);
        b.extend([0u8; 4]);
        b.extend(extra);
        b
    }

    fn de_memoria(b: &[u8]) -> Option<EtiquetasGeo> {
        let mut leer = |p: u64, n: usize| -> Option<Vec<u8>> {
            let p = usize::try_from(p).ok()?;
            b.get(p..p.checked_add(n)?).map(<[u8]>::to_vec)
        };
        etiquetas_geotiff(b.len() as u64, &mut leer)
    }

    #[test]
    fn una_geotiff_dice_donde_va_y_su_epsg() {
        let b = geotiff(
            &[0.25, 0.25, 0.0],
            &[0.0, 0.0, 0.0, 512_000.0, 6_250_000.0, 0.0],
            32719,
        );
        let g = de_memoria(&b).unwrap();
        assert_eq!((g.ancho, g.alto), (40, 20));
        assert_eq!(g.epsg(), Some(32719));
        let r = Georreferencia::de_geotiff(&g).unwrap();
        cerca(r.esquinas(40, 20)[0], 512_000.0, 6_250_000.0);
        cerca(r.esquinas(40, 20)[2], 512_010.0, 6_249_995.0);
    }

    #[test]
    fn una_tiff_rota_no_tumba_nada() {
        for m in [
            Vec::new(),
            b"II*\0".to_vec(),
            b"MM\0*\0\0\0\x08\xff\xff".to_vec(),
            vec![0x49u8; 64],
            b"II+\0\x08\0\0\0".to_vec(),
        ] {
            let g = de_memoria(&m);
            assert!(g.is_none_or(|g| !g.es_geo()), "{m:?}");
        }
    }
}
