//! **La zona UTM sin preguntar** (29-nov-2026, el dueño: «no reconoce la
//! zona automaticamente; tengo que escribirla»). Un este y un norte de UTM
//! no dicen en que zona estan (el mismo par vale en las 60, y en los dos
//! hemisferios). Android parte de UTM 19S y deja cambiarla por archivo; en
//! el PC se mira, por orden:
//!
//! 1. **la elegida para este archivo** (viaja con su avance);
//! 2. **la que dice el archivo** (`# UTM84-19S` en la cabecera, o la del
//!    proyecto);
//! 3. **donde esta el PC**: su ubicacion (si Windows la da), su pais o su
//!    zona horaria. Con ese sitio de referencia se prueban la zona de su
//!    longitud y las dos de al lado, en los dos hemisferios, y se queda la
//!    que pone los puntos mas cerca del sitio, **si cae cerca de verdad**
//!    ([`Referencia::radio_km`]): unos puntos que no estan en esa region no
//!    se fuerzan a ninguna zona.
//!
//! Si nada vale, `None`, y la ventana pregunta (y recuerda la respuesta en
//! el archivo).

use pindesk_geom::civil::teselas::parece_utm;
use pindesk_geom::civil::utm::zona_de;
use pindesk_geom::civil::{Datum, Sistema};

/// De donde salio la zona.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum De {
    /// La elegida para este archivo.
    Archivo,
    /// La que dice el archivo (o su proyecto).
    Metadatos,
    /// La ubicacion del PC.
    Ubicacion,
    /// El pais de la configuracion regional.
    Pais,
    /// La zona horaria del PC.
    ZonaHoraria,
}

/// Donde se espera que esten los puntos: unos sitios (latitud, longitud) y
/// hasta que distancia de el mas cercano.
#[derive(Debug, Clone, PartialEq)]
pub struct Referencia {
    pub sitios: Vec<[f64; 2]>,
    pub radio_km: f64,
}

/// Lo que se sabe para deducir la zona.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Pistas {
    /// La elegida para este archivo (`Some(None)`: «sin sistema» a
    /// proposito: no se deduce nada).
    pub elegida: Option<Option<Sistema>>,
    /// La del archivo o su proyecto.
    pub del_archivo: Option<Sistema>,
    /// Latitud y longitud del PC (Windows.Devices.Geolocation).
    pub ubicacion: Option<[f64; 2]>,
    /// El pais de la configuracion regional (ISO 3166, «PE»).
    pub pais: Option<String>,
    /// La zona horaria (el nombre de Windows, «SA Pacific Standard Time»,
    /// o el de IANA, «America/Lima»).
    pub zona_horaria: Option<String>,
}

/// La zona deducida y de donde salio.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Deducida {
    pub sistema: Sistema,
    pub de: De,
}

/// Lo que se acepta de la ubicacion del PC: una obra puede estar lejos de
/// la oficina, pero no en otro continente.
pub const RADIO_UBICACION_KM: f64 = 1500.0;
/// Lo de un pais o una zona horaria, desde la mas cercana de sus ciudades:
/// las ciudades dicen donde hay tierra y gente (un par de este y norte en la
/// zona de al lado cae a menudo en el mar, lejos de todas).
pub const RADIO_REGION_KM: f64 = 700.0;

/// **La zona de estos puntos** (`centro`: este y norte del centro de lo
/// dibujado). `None` si no se sabe: hay que preguntar.
pub fn deducir(centro: (f64, f64), p: &Pistas) -> Option<Deducida> {
    match p.elegida {
        Some(Some(s)) => {
            return Some(Deducida {
                sistema: s,
                de: De::Archivo,
            });
        }
        // «Sin sistema», elegido a proposito.
        Some(None) => return None,
        None => {}
    }
    if let Some(s) = p.del_archivo {
        return Some(Deducida {
            sistema: s,
            de: De::Metadatos,
        });
    }
    let referencias = [
        (
            p.ubicacion.map(|g| Referencia {
                sitios: vec![g],
                radio_km: RADIO_UBICACION_KM,
            }),
            De::Ubicacion,
        ),
        (p.pais.as_deref().and_then(de_pais), De::Pais),
        (
            p.zona_horaria.as_deref().and_then(de_zona_horaria),
            De::ZonaHoraria,
        ),
    ];
    referencias.into_iter().find_map(|(r, de)| {
        let s = la_mas_cercana(centro, &r?)?;
        Some(Deducida { sistema: s, de })
    })
}

/// La distancia entre dos sitios, en km (gran circulo).
pub fn distancia_km(a: [f64; 2], b: [f64; 2]) -> f64 {
    let (la1, la2) = (a[0].to_radians(), b[0].to_radians());
    let dla = la2 - la1;
    let dlo = (b[1] - a[1]).to_radians();
    let h = (dla / 2.0).sin().powi(2) + la1.cos() * la2.cos() * (dlo / 2.0).sin().powi(2);
    2.0 * 6371.0 * h.sqrt().clamp(0.0, 1.0).asin()
}

/// **La zona que pone `centro` mas cerca de `r`**: la de la longitud de
/// cada sitio y las de al lado, en los dos hemisferios, en WGS84 (como
/// Android). `None` si ninguna lo deja dentro de su radio (o las
/// coordenadas no son UTM).
pub fn la_mas_cercana(centro: (f64, f64), r: &Referencia) -> Option<Sistema> {
    let (este, norte) = centro;
    let mut zonas: Vec<u8> = Vec::new();
    for g in &r.sitios {
        let z = i32::from(zona_de(g[1]));
        for dz in [0, -1, 1] {
            let zona = ((z - 1 + dz).rem_euclid(60) + 1) as u8;
            if !zonas.contains(&zona) {
                zonas.push(zona);
            }
        }
    }
    let mut mejor: Option<(Sistema, f64)> = None;
    for zona in zonas {
        for sur in [true, false] {
            if !parece_utm(este, norte, sur) {
                continue;
            }
            let s = Sistema {
                datum: Datum::Wgs84,
                zona,
                sur,
            };
            let g = s.a_geograficas(este, norte);
            if !g.iter().all(|v| v.is_finite()) {
                continue;
            }
            let d = r
                .sitios
                .iter()
                .map(|x| distancia_km(g, *x))
                .fold(f64::MAX, f64::min);
            if mejor.is_none_or(|(_, m)| d < m) {
                mejor = Some((s, d));
            }
        }
    }
    mejor.filter(|(_, d)| *d <= r.radio_km).map(|(s, _)| s)
}

/// Las ciudades de un pais (ISO 3166 de dos letras).
pub fn de_pais(codigo: &str) -> Option<Referencia> {
    de_paises(&[codigo.trim().to_ascii_uppercase().as_str()])
}

fn de_paises(codigos: &[&str]) -> Option<Referencia> {
    let sitios: Vec<[f64; 2]> = codigos
        .iter()
        .filter_map(|c| PAISES.iter().find(|(k, _)| k == c))
        .flat_map(|(_, v)| v.iter().map(|&(la, lo)| [la, lo]))
        .collect();
    (!sitios.is_empty()).then_some(Referencia {
        sitios,
        radio_km: RADIO_REGION_KM,
    })
}

/// Las ciudades de los paises de una zona horaria (el nombre de Windows o
/// el de IANA).
pub fn de_zona_horaria(nombre: &str) -> Option<Referencia> {
    let n = nombre.trim();
    let (_, paises) = ZONAS_HORARIAS
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(n))
        .or_else(|| {
            // «America/Argentina/Cordoba»: por lo que empieza.
            ZONAS_HORARIAS
                .iter()
                .find(|(k, _)| k.ends_with('/') && n.starts_with(k))
        })?;
    de_paises(paises)
}

/// Las ciudades de cada pais (latitud, longitud): donde hay obras.
const PAISES: &[(&str, &[(f64, f64)])] = &[
    // Sudamerica.
    (
        "PE",
        &[
            (-12.05, -77.04), // Lima
            (-16.40, -71.54), // Arequipa
            (-8.11, -79.03),  // Trujillo
            (-6.77, -79.84),  // Chiclayo
            (-5.19, -80.63),  // Piura
            (-13.53, -71.97), // Cusco
            (-3.75, -73.25),  // Iquitos
            (-12.07, -75.21), // Huancayo
            (-15.84, -70.02), // Puno
            (-18.01, -70.25), // Tacna
            (-8.38, -74.55),  // Pucallpa
            (-7.16, -78.51),  // Cajamarca
        ],
    ),
    (
        "CL",
        &[
            (-18.48, -70.31), // Arica
            (-20.21, -70.15), // Iquique
            (-23.65, -70.40), // Antofagasta
            (-22.46, -68.93), // Calama
            (-27.37, -70.33), // Copiapo
            (-29.90, -71.25), // La Serena
            (-33.05, -71.62), // Valparaiso
            (-33.45, -70.66), // Santiago
            (-35.43, -71.66), // Talca
            (-36.83, -73.05), // Concepcion
            (-38.74, -72.60), // Temuco
            (-41.47, -72.94), // Puerto Montt
            (-45.57, -72.07), // Coyhaique
            (-53.16, -70.91), // Punta Arenas
        ],
    ),
    (
        "BO",
        &[
            (-16.50, -68.15), // La Paz
            (-17.78, -63.18), // Santa Cruz
            (-17.39, -66.16), // Cochabamba
            (-19.04, -65.26), // Sucre
            (-17.97, -67.11), // Oruro
            (-19.58, -65.75), // Potosi
            (-21.53, -64.73), // Tarija
            (-14.83, -64.90), // Trinidad
            (-11.03, -68.77), // Cobija
        ],
    ),
    (
        "AR",
        &[
            (-34.60, -58.38), // Buenos Aires
            (-31.42, -64.18), // Cordoba
            (-32.95, -60.65), // Rosario
            (-32.89, -68.84), // Mendoza
            (-26.82, -65.22), // Tucuman
            (-24.78, -65.41), // Salta
            (-38.95, -68.06), // Neuquen
            (-38.72, -62.27), // Bahia Blanca
            (-45.86, -67.48), // Comodoro Rivadavia
            (-51.62, -69.22), // Rio Gallegos
            (-54.80, -68.30), // Ushuaia
            (-27.37, -55.90), // Posadas
            (-27.45, -58.99), // Resistencia
        ],
    ),
    (
        "CO",
        &[
            (4.71, -74.07),  // Bogota
            (6.24, -75.58),  // Medellin
            (3.45, -76.53),  // Cali
            (10.96, -74.80), // Barranquilla
            (10.39, -75.48), // Cartagena
            (7.12, -73.12),  // Bucaramanga
            (7.89, -72.50),  // Cucuta
            (1.21, -77.28),  // Pasto
            (4.14, -73.63),  // Villavicencio
            (-4.21, -69.94), // Leticia
        ],
    ),
    (
        "EC",
        &[
            (-0.18, -78.47), // Quito
            (-2.17, -79.92), // Guayaquil
            (-2.90, -79.00), // Cuenca
            (0.97, -79.65),  // Esmeraldas
            (-0.95, -80.73), // Manta
            (-4.00, -79.20), // Loja
            (0.09, -76.89),  // Lago Agrio
        ],
    ),
    (
        "VE",
        &[
            (10.48, -66.90), // Caracas
            (10.65, -71.64), // Maracaibo
            (10.16, -68.01), // Valencia
            (8.35, -62.64),  // Ciudad Guayana
            (8.59, -71.14),  // Merida
            (5.66, -67.62),  // Puerto Ayacucho
        ],
    ),
    (
        "BR",
        &[
            (-23.55, -46.63), // Sao Paulo
            (-22.91, -43.17), // Rio de Janeiro
            (-15.79, -47.88), // Brasilia
            (-12.97, -38.50), // Salvador
            (-3.73, -38.53),  // Fortaleza
            (-19.92, -43.94), // Belo Horizonte
            (-3.12, -60.02),  // Manaus
            (-25.43, -49.27), // Curitiba
            (-8.05, -34.88),  // Recife
            (-30.03, -51.23), // Porto Alegre
            (-1.46, -48.50),  // Belem
            (-15.60, -56.10), // Cuiaba
            (-20.47, -54.62), // Campo Grande
            (-8.76, -63.90),  // Porto Velho
            (-9.97, -67.81),  // Rio Branco
            (2.82, -60.67),   // Boa Vista
            (-10.18, -48.33), // Palmas
            (-5.09, -42.80),  // Teresina
        ],
    ),
    (
        "PY",
        &[
            (-25.26, -57.58), // Asuncion
            (-25.51, -54.61), // Ciudad del Este
            (-27.33, -55.87), // Encarnacion
            (-22.35, -60.03), // Filadelfia
        ],
    ),
    (
        "UY",
        &[
            (-34.90, -56.16), // Montevideo
            (-31.38, -57.96), // Salto
            (-30.90, -55.55), // Rivera
        ],
    ),
    // Centroamerica, el Caribe y Mexico.
    (
        "MX",
        &[
            (19.43, -99.13),  // Ciudad de Mexico
            (20.67, -103.35), // Guadalajara
            (25.69, -100.32), // Monterrey
            (32.51, -117.04), // Tijuana
            (20.97, -89.62),  // Merida
            (21.16, -86.85),  // Cancun
            (28.63, -106.07), // Chihuahua
            (29.07, -110.96), // Hermosillo
            (17.07, -96.73),  // Oaxaca
            (19.17, -96.13),  // Veracruz
            (24.81, -107.39), // Culiacan
            (24.14, -110.31), // La Paz
            (16.75, -93.12),  // Tuxtla Gutierrez
        ],
    ),
    ("GT", &[(14.63, -90.51), (15.47, -90.38), (14.84, -91.52)]),
    ("HN", &[(14.07, -87.19), (15.50, -88.03)]),
    ("SV", &[(13.69, -89.22)]),
    ("NI", &[(12.11, -86.24), (12.43, -86.88)]),
    ("CR", &[(9.93, -84.08), (10.63, -85.44)]),
    ("PA", &[(8.98, -79.52), (8.43, -82.43)]),
    ("CU", &[(23.11, -82.37), (20.02, -75.82)]),
    ("DO", &[(18.49, -69.93), (19.45, -70.70)]),
    ("PR", &[(18.47, -66.11)]),
    // Norteamerica.
    (
        "US",
        &[
            (40.71, -74.01),  // Nueva York
            (34.05, -118.24), // Los Angeles
            (41.88, -87.63),  // Chicago
            (29.76, -95.37),  // Houston
            (33.45, -112.07), // Phoenix
            (39.74, -104.99), // Denver
            (47.61, -122.33), // Seattle
            (25.76, -80.19),  // Miami
            (33.75, -84.39),  // Atlanta
            (37.77, -122.42), // San Francisco
            (40.76, -111.89), // Salt Lake City
            (39.10, -94.58),  // Kansas City
            (44.98, -93.27),  // Minneapolis
            (61.22, -149.90), // Anchorage
            (21.31, -157.86), // Honolulu
        ],
    ),
    (
        "CA",
        &[
            (43.65, -79.38),  // Toronto
            (45.50, -73.57),  // Montreal
            (49.28, -123.12), // Vancouver
            (51.05, -114.07), // Calgary
            (49.90, -97.14),  // Winnipeg
            (44.65, -63.57),  // Halifax
            (62.45, -114.37), // Yellowknife
        ],
    ),
    // Europa.
    (
        "ES",
        &[
            (40.42, -3.70),  // Madrid
            (41.39, 2.17),   // Barcelona
            (37.39, -5.98),  // Sevilla
            (39.47, -0.38),  // Valencia
            (43.26, -2.93),  // Bilbao
            (43.36, -8.41),  // A Coruña
            (28.12, -15.44), // Las Palmas
            (39.57, 2.65),   // Palma
        ],
    ),
    (
        "PT",
        &[
            (38.72, -9.14),
            (41.15, -8.61),
            (37.02, -7.93),
            (32.65, -16.91),
        ],
    ),
    (
        "FR",
        &[
            (48.86, 2.35),
            (45.76, 4.84),
            (43.30, 5.37),
            (44.84, -0.58),
            (50.63, 3.06),
            (48.57, 7.75),
        ],
    ),
    (
        "DE",
        &[(52.52, 13.40), (48.14, 11.58), (53.55, 9.99), (50.94, 6.96)],
    ),
    (
        "IT",
        &[
            (41.90, 12.50),
            (45.46, 9.19),
            (40.85, 14.27),
            (38.12, 13.36),
            (39.22, 9.11),
        ],
    ),
    (
        "GB",
        &[
            (51.51, -0.13),
            (53.48, -2.24),
            (55.95, -3.19),
            (54.60, -5.93),
        ],
    ),
    ("IE", &[(53.35, -6.26), (51.90, -8.47)]),
    ("NL", &[(52.37, 4.90)]),
    ("BE", &[(50.85, 4.35)]),
    ("CH", &[(46.95, 7.45), (47.37, 8.54)]),
    ("AT", &[(48.21, 16.37), (47.27, 11.39)]),
    ("PL", &[(52.23, 21.01), (50.06, 19.94), (54.35, 18.65)]),
    (
        "RU",
        &[
            (55.76, 37.62),
            (59.93, 30.36),
            (56.84, 60.61),
            (55.01, 82.93),
            (43.12, 131.89),
        ],
    ),
    (
        "TR",
        &[
            (41.01, 28.98),
            (39.93, 32.86),
            (38.42, 27.14),
            (39.90, 41.27),
        ],
    ),
    // Asia, Africa y Oceania.
    (
        "CN",
        &[
            (39.90, 116.41),
            (31.23, 121.47),
            (23.13, 113.26),
            (30.57, 104.07),
            (34.34, 108.94),
            (43.83, 87.62),
            (45.80, 126.53),
            (25.04, 102.71),
        ],
    ),
    (
        "IN",
        &[
            (28.61, 77.21),
            (19.08, 72.88),
            (12.97, 77.59),
            (22.57, 88.36),
            (13.08, 80.27),
            (26.14, 91.74),
        ],
    ),
    (
        "JP",
        &[
            (35.68, 139.69),
            (34.69, 135.50),
            (43.06, 141.35),
            (33.59, 130.40),
        ],
    ),
    ("KR", &[(37.57, 126.98), (35.18, 129.08)]),
    (
        "ID",
        &[
            (-6.21, 106.85),
            (-7.25, 112.75),
            (3.60, 98.67),
            (-5.15, 119.43),
            (-1.27, 116.83),
            (-2.53, 140.72),
        ],
    ),
    ("PH", &[(14.60, 120.98), (10.32, 123.89), (7.19, 125.46)]),
    ("SA", &[(24.71, 46.68), (21.49, 39.19), (26.43, 50.10)]),
    ("AE", &[(25.20, 55.27), (24.45, 54.38)]),
    ("EG", &[(30.04, 31.24), (31.20, 29.92), (25.69, 32.64)]),
    ("MA", &[(33.57, -7.59), (34.02, -6.84), (31.63, -8.01)]),
    ("ZA", &[(-26.20, 28.05), (-33.92, 18.42), (-29.86, 31.02)]),
    ("NG", &[(6.52, 3.38), (9.08, 7.40), (12.00, 8.52)]),
    ("KE", &[(-1.29, 36.82), (-4.04, 39.67)]),
    (
        "AU",
        &[
            (-33.87, 151.21),
            (-37.81, 144.96),
            (-27.47, 153.03),
            (-31.95, 115.86),
            (-34.93, 138.60),
            (-12.46, 130.84),
            (-42.88, 147.33),
        ],
    ),
    (
        "NZ",
        &[(-36.85, 174.76), (-41.29, 174.78), (-43.53, 172.64)],
    ),
];

/// Los paises de cada zona horaria: los nombres de Windows
/// (`TimeZoneKeyName`) y, para el Mac, los de IANA (los que acaban en `/`
/// valen por lo que empiezan).
const ZONAS_HORARIAS: &[(&str, &[&str])] = &[
    // Sudamerica.
    ("SA Pacific Standard Time", &["PE", "CO", "EC", "PA"]),
    ("Pacific SA Standard Time", &["CL"]),
    ("Magallanes Standard Time", &["CL"]),
    ("SA Western Standard Time", &["BO", "DO", "PR"]),
    ("Argentina Standard Time", &["AR"]),
    ("E. South America Standard Time", &["BR"]),
    ("Central Brazilian Standard Time", &["BR"]),
    ("Tocantins Standard Time", &["BR"]),
    ("Bahia Standard Time", &["BR"]),
    ("SA Eastern Standard Time", &["BR"]),
    ("Venezuela Standard Time", &["VE"]),
    ("Paraguay Standard Time", &["PY"]),
    ("Montevideo Standard Time", &["UY"]),
    ("America/Lima", &["PE"]),
    ("America/Bogota", &["CO"]),
    ("America/Guayaquil", &["EC"]),
    ("America/Santiago", &["CL"]),
    ("America/Punta_Arenas", &["CL"]),
    ("America/La_Paz", &["BO"]),
    ("America/Argentina/", &["AR"]),
    ("America/Sao_Paulo", &["BR"]),
    ("America/Manaus", &["BR"]),
    ("America/Caracas", &["VE"]),
    ("America/Asuncion", &["PY"]),
    ("America/Montevideo", &["UY"]),
    // Centroamerica, el Caribe y Mexico.
    (
        "Central America Standard Time",
        &["GT", "HN", "SV", "NI", "CR"],
    ),
    ("Central Standard Time (Mexico)", &["MX"]),
    ("Mountain Standard Time (Mexico)", &["MX"]),
    ("Pacific Standard Time (Mexico)", &["MX"]),
    ("Eastern Standard Time (Mexico)", &["MX"]),
    ("Cuba Standard Time", &["CU"]),
    ("America/Mexico_City", &["MX"]),
    ("America/Monterrey", &["MX"]),
    ("America/Tijuana", &["MX"]),
    ("America/Cancun", &["MX"]),
    // Norteamerica.
    ("Eastern Standard Time", &["US", "CA"]),
    ("Central Standard Time", &["US", "CA"]),
    ("Mountain Standard Time", &["US", "CA"]),
    ("US Mountain Standard Time", &["US"]),
    ("Pacific Standard Time", &["US", "CA"]),
    ("Alaskan Standard Time", &["US"]),
    ("Hawaiian Standard Time", &["US"]),
    // Europa.
    ("Romance Standard Time", &["ES", "FR", "BE"]),
    ("W. Europe Standard Time", &["DE", "IT", "NL", "CH", "AT"]),
    ("GMT Standard Time", &["GB", "IE", "PT"]),
    ("Central European Standard Time", &["PL"]),
    ("Russian Standard Time", &["RU"]),
    ("Turkey Standard Time", &["TR"]),
    ("Europe/Madrid", &["ES"]),
    ("Atlantic/Canary", &["ES"]),
    ("Europe/Lisbon", &["PT"]),
    ("Europe/Paris", &["FR"]),
    ("Europe/Berlin", &["DE"]),
    ("Europe/Rome", &["IT"]),
    ("Europe/London", &["GB"]),
    // Asia, Africa y Oceania.
    ("China Standard Time", &["CN"]),
    ("India Standard Time", &["IN"]),
    ("Tokyo Standard Time", &["JP"]),
    ("Korea Standard Time", &["KR"]),
    ("SE Asia Standard Time", &["ID"]),
    ("Singapore Standard Time", &["PH"]),
    ("Arab Standard Time", &["SA"]),
    ("Arabian Standard Time", &["AE"]),
    ("Egypt Standard Time", &["EG"]),
    ("Morocco Standard Time", &["MA"]),
    ("South Africa Standard Time", &["ZA"]),
    ("E. Africa Standard Time", &["KE"]),
    ("W. Central Africa Standard Time", &["NG"]),
    ("AUS Eastern Standard Time", &["AU"]),
    ("E. Australia Standard Time", &["AU"]),
    ("Cen. Australia Standard Time", &["AU"]),
    ("AUS Central Standard Time", &["AU"]),
    ("W. Australia Standard Time", &["AU"]),
    ("Tasmania Standard Time", &["AU"]),
    ("New Zealand Standard Time", &["NZ"]),
];

#[cfg(test)]
mod pruebas {
    use super::*;
    use pindesk_geom::civil::teselas;

    /// Arequipa (Peru), en UTM 19S WGS84: 229 650 E, 8 185 450 N.
    const AREQUIPA: (f64, f64) = (229_650.0, 8_185_450.0);
    const UTM_19S: Sistema = Sistema {
        datum: Datum::Wgs84,
        zona: 19,
        sur: true,
    };

    #[test]
    fn de_utm_19s_a_latitud_longitud_y_a_la_tesela() {
        // Un punto conocido de la zona 19S: Arequipa, Peru (-16.3989,
        // -71.5369).
        let g = UTM_19S.a_geograficas(AREQUIPA.0, AREQUIPA.1);
        assert!((g[0] + 16.3989).abs() < 0.01, "{g:?}");
        assert!((g[1] + 71.5369).abs() < 0.01, "{g:?}");
        // Y su tesela de Esri a nivel 15: la columna sale de la longitud
        // y la fila de la latitud (`tile/{z}/{y}/{x}`).
        let z = 15;
        let (x, y) = (teselas::x(g[1], z).floor(), teselas::y(g[0], z).floor());
        assert_eq!((x, y), (9873.0, 17897.0));
        let url = teselas::esri::url(&teselas::Tesela {
            z,
            x: x as u32,
            y: y as u32,
        });
        assert!(
            url.ends_with("/tile/15/17897/9873?blankTile=false"),
            "{url}"
        );
        // La vuelta: de la tesela a la latitud y longitud cae en Arequipa.
        let lon = teselas::lon(x + 0.5, z);
        let lat = teselas::lat(y + 0.5, z);
        assert!(distancia_km([lat, lon], g) < 1.0);
        // La Paz (Bolivia), tambien 19S: 594 000 E, 8 175 000 N.
        let lp = UTM_19S.a_geograficas(594_000.0, 8_175_000.0);
        assert!(
            (lp[0] + 16.50).abs() < 0.02 && (lp[1] + 68.12).abs() < 0.02,
            "{lp:?}"
        );
        // Caso negativo: con el hemisferio equivocado (19N) caeria en el
        // Artico, y esa es la tesela que no tiene nada que ver.
        let mal = Sistema {
            sur: false,
            ..UTM_19S
        }
        .a_geograficas(AREQUIPA.0, AREQUIPA.1);
        assert!(mal[0] > 70.0, "{mal:?}");
    }

    #[test]
    fn la_zona_por_orden_archivo_metadatos_ubicacion_pais_y_huso() {
        let mut p = Pistas {
            pais: Some("pe".into()),
            zona_horaria: Some("SA Pacific Standard Time".into()),
            ..Default::default()
        };
        // Sin nada guardado: por el pais (Peru), la 19S para Arequipa.
        assert_eq!(
            deducir(AREQUIPA, &p),
            Some(Deducida {
                sistema: UTM_19S,
                de: De::Pais
            })
        );
        // Lima esta en la 18S: los mismos puntos de Lima en su zona.
        let lima = Sistema {
            zona: 18,
            ..UTM_19S
        }
        .de_geograficas(-12.05, -77.04);
        assert_eq!(
            deducir((lima[0], lima[1]), &p).map(|d| d.sistema.zona),
            Some(18)
        );
        // Sin pais, por la zona horaria.
        p.pais = None;
        assert_eq!(deducir(AREQUIPA, &p).map(|d| d.de), Some(De::ZonaHoraria));
        // La ubicacion del PC va antes que el pais y el huso.
        p.ubicacion = Some([-16.4, -71.5]);
        assert_eq!(deducir(AREQUIPA, &p).map(|d| d.de), Some(De::Ubicacion));
        // Lo del archivo, antes que todo eso; y lo elegido, antes aun.
        let psad = Sistema {
            datum: Datum::Psad56,
            ..UTM_19S
        };
        p.del_archivo = Some(psad);
        assert_eq!(deducir(AREQUIPA, &p).map(|d| d.de), Some(De::Metadatos));
        let otra = Sistema {
            zona: 17,
            ..UTM_19S
        };
        p.elegida = Some(Some(otra));
        assert_eq!(deducir(AREQUIPA, &p).map(|d| d.sistema), Some(otra));
        // «Sin sistema» a proposito: no se deduce.
        p.elegida = Some(None);
        assert_eq!(deducir(AREQUIPA, &p), None);
    }

    #[test]
    fn el_hemisferio_y_las_zonas_de_al_lado() {
        // Chile: Santiago en la 19S y Chiloe en la 18S, con el mismo pais.
        let p = Pistas {
            pais: Some("CL".into()),
            ..Default::default()
        };
        let santiago = UTM_19S.de_geograficas(-33.45, -70.66);
        assert_eq!(
            deducir((santiago[0], santiago[1]), &p).map(|d| d.sistema),
            Some(UTM_19S)
        );
        let chiloe = Sistema {
            zona: 18,
            ..UTM_19S
        }
        .de_geograficas(-42.5, -73.9);
        assert_eq!(
            deducir((chiloe[0], chiloe[1]), &p).map(|d| d.sistema.zona),
            Some(18)
        );
        // Ecuador cruza el ecuador: Quito (norte de 0,2° S) va al sur y
        // Esmeraldas (0,96° N) al norte.
        let q = Pistas {
            pais: Some("EC".into()),
            ..Default::default()
        };
        let quito = Sistema {
            zona: 17,
            ..UTM_19S
        }
        .de_geograficas(-0.22, -78.51);
        assert_eq!(
            deducir((quito[0], quito[1]), &q).map(|d| (d.sistema.zona, d.sistema.sur)),
            Some((17, true))
        );
        let esm = Sistema {
            zona: 17,
            sur: false,
            ..UTM_19S
        }
        .de_geograficas(0.96, -79.65);
        assert_eq!(
            deducir((esm[0], esm[1]), &q).map(|d| (d.sistema.zona, d.sistema.sur)),
            Some((17, false))
        );
    }

    #[test]
    fn lo_que_no_cuadra_no_se_fuerza() {
        // Coordenadas locales (un levantamiento con origen en 1000, 5000).
        let p = Pistas {
            pais: Some("PE".into()),
            ubicacion: Some([-12.0, -77.0]),
            ..Default::default()
        };
        assert_eq!(deducir((1000.0, 5000.0), &p), None);
        // Puntos de España con el PC en Peru: ninguna zona de por alli los
        // deja cerca; hay que preguntar.
        let madrid = Sistema {
            zona: 30,
            sur: false,
            ..UTM_19S
        }
        .de_geograficas(40.42, -3.70);
        assert_eq!(deducir((madrid[0], madrid[1]), &p), None);
        // Sin pistas, tampoco.
        assert_eq!(deducir(AREQUIPA, &Pistas::default()), None);
        // Un pais o un huso que no se conocen no inventan nada.
        assert!(de_pais("XX").is_none() && de_zona_horaria("Marte").is_none());
        // Los de IANA, tambien por lo que empiezan.
        assert!(de_zona_horaria("America/Argentina/Cordoba").is_some());
        assert_eq!(de_zona_horaria("america/lima"), de_pais("PE"));
        // Con el pais de España, si.
        let es = Pistas {
            pais: Some("ES".into()),
            ..Default::default()
        };
        assert_eq!(
            deducir((madrid[0], madrid[1]), &es).map(|d| (d.sistema.zona, d.sistema.sur)),
            Some((30, false))
        );
    }

    #[test]
    fn la_distancia_entre_lima_y_santiago() {
        let d = distancia_km([-12.05, -77.04], [-33.45, -70.66]);
        assert!((2450.0..2500.0).contains(&d), "{d}");
        assert!(distancia_km([10.0, 20.0], [10.0, 20.0]) < 1e-9);
    }
}
