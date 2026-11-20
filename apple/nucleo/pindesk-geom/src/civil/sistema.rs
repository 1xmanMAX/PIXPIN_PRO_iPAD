//! **El sistema de coordenadas de un plano** (Android 0.236,
//! `planos/civil/SistemaDeCoordenadas.kt`): un datum y una zona UTM. Es lo
//! que hace falta para pasar el este y el norte del dibujo a latitud y
//! longitud («Abrir en el mapa»).
//!
//! Sale del propio DWG (su GEODATA, con el codigo de CS-MAP que pone Civil
//! 3D: `UTM84-19S`, `SIRGAS2000.UTM-19S`, `PSAD56.UTM-18S`...), de una
//! GeoTIFF (su codigo EPSG) o lo elige el usuario de una lista corta: los
//! datums que se usan en Latinoamerica y Europa, cada uno con sus 120 zonas.
//! Se guarda por su [`Sistema::id`] (el de CS-MAP), como en Android: los
//! ajustes del plano viajan entre los dos.

use super::utm::{self, Elipsoide};

/// Los datums de la lista, con su elipsoide y la traslacion a WGS84 (m).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Datum {
    Wgs84,
    Sirgas2000,
    SirgasChile,
    Psad56,
    Sad69,
    Etrs89,
    Ed50,
    Nad83,
    Nad27,
}

impl Datum {
    pub const TODOS: [Datum; 9] = [
        Datum::Wgs84,
        Datum::Sirgas2000,
        Datum::SirgasChile,
        Datum::Psad56,
        Datum::Sad69,
        Datum::Etrs89,
        Datum::Ed50,
        Datum::Nad83,
        Datum::Nad27,
    ];

    /// Su codigo en CS-MAP (y en los ajustes del plano).
    pub fn id(self) -> &'static str {
        match self {
            Datum::Wgs84 => "WGS84",
            Datum::Sirgas2000 => "SIRGAS2000",
            Datum::SirgasChile => "SIRGAS-Chile",
            Datum::Psad56 => "PSAD56",
            Datum::Sad69 => "SAD69",
            Datum::Etrs89 => "ETRS89",
            Datum::Ed50 => "ED50",
            Datum::Nad83 => "NAD83",
            Datum::Nad27 => "NAD27",
        }
    }

    /// Lo que se lee en la lista.
    pub fn nombre(self) -> &'static str {
        match self {
            Datum::Wgs84 => "WGS 84",
            Datum::Sirgas2000 => "SIRGAS 2000",
            Datum::SirgasChile => "SIRGAS-Chile",
            Datum::Psad56 => "PSAD 56",
            Datum::Sad69 => "SAD 69",
            Datum::Etrs89 => "ETRS 89",
            Datum::Ed50 => "ED 50",
            Datum::Nad83 => "NAD 83",
            Datum::Nad27 => "NAD 27",
        }
    }

    pub fn elipsoide(self) -> Elipsoide {
        match self {
            Datum::Wgs84 => utm::WGS84,
            Datum::Sirgas2000 | Datum::SirgasChile | Datum::Etrs89 | Datum::Nad83 => utm::GRS80,
            Datum::Psad56 | Datum::Ed50 => utm::INTERNACIONAL_1924,
            Datum::Sad69 => utm::GRS67,
            Datum::Nad27 => utm::CLARKE_1866,
        }
    }

    /// La traslacion a WGS84, en metros.
    pub fn traslacion(self) -> [f64; 3] {
        match self {
            Datum::Psad56 => [-288.0, 175.0, -376.0],
            Datum::Sad69 => [-57.0, 1.0, -41.0],
            Datum::Ed50 => [-87.0, -98.0, -121.0],
            Datum::Nad27 => [-8.0, 160.0, 176.0],
            _ => [0.0; 3],
        }
    }
}

/// Un datum y una zona UTM.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Sistema {
    pub datum: Datum,
    pub zona: u8,
    pub sur: bool,
}

impl Sistema {
    /// El codigo de CS-MAP: `WGS84.UTM-19S`.
    pub fn id(&self) -> String {
        format!(
            "{}.UTM-{}{}",
            self.datum.id(),
            self.zona,
            if self.sur { "S" } else { "N" }
        )
    }

    /// «WGS 84 / UTM zona 19S» (`palabra_zona`, en el idioma).
    pub fn nombre(&self, palabra_zona: &str) -> String {
        format!(
            "{} / UTM {palabra_zona} {}{}",
            self.datum.nombre(),
            self.zona,
            if self.sur { "S" } else { "N" }
        )
    }

    /// `[latitud, longitud]` WGS84 en grados de un este y un norte en metros.
    pub fn a_geograficas(&self, este: f64, norte: f64) -> [f64; 2] {
        let el = self.datum.elipsoide();
        let g = utm::a_geograficas(este, norte, self.zona, self.sur, &el);
        utm::a_wgs84(g[0], g[1], &el, self.datum.traslacion())
    }

    /// `[este, norte]` en metros de una latitud y longitud WGS84.
    pub fn de_geograficas(&self, lat: f64, lon: f64) -> [f64; 2] {
        let el = self.datum.elipsoide();
        let g = utm::de_wgs84(lat, lon, &el, self.datum.traslacion());
        utm::a_utm(g[0], g[1], self.zona, self.sur, &el)
    }

    /// Todos los de la lista, por datum y zona, el sur antes que el norte.
    pub fn todos() -> Vec<Sistema> {
        let mut v = Vec::with_capacity(Datum::TODOS.len() * 120);
        for datum in Datum::TODOS {
            for zona in 1..=60 {
                for sur in [true, false] {
                    v.push(Sistema { datum, zona, sur });
                }
            }
        }
        v
    }

    /// De un codigo de CS-MAP (`UTM84-19S`, `WGS84.UTM-19S`,
    /// `SIRGAS2000.UTM-19S`, `PSAD56.UTM-18S`, `UTM83-17`, `UTM27-14`,
    /// `ETRS89.UTM-30N`, `ED50-UTM30`...) o de uno guardado con
    /// [`Sistema::id`]. `None` si no es UTM o no se conoce.
    pub fn de_id(id: &str, datum_dicho: Option<&str>) -> Option<Sistema> {
        let t = id.trim().to_uppercase();
        if t.is_empty() {
            return None;
        }
        let b = t.as_bytes();
        let i = t.find("UTM")?;
        let mut p = i + 3;
        // «84», «83» o «27» pegado a UTM.
        let mut num_datum = "";
        if b.len() >= p + 2 && b[p].is_ascii_digit() && b[p + 1].is_ascii_digit() {
            let par = &t[p..p + 2];
            if matches!(par, "84" | "83" | "27")
                && !(b.len() > p + 2 && b[p + 2].is_ascii_digit())
                && b.get(p + 2)
                    .is_some_and(|c| matches!(c, b'-' | b'_' | b' '))
            {
                num_datum = par;
                p += 2;
            }
        }
        while p < b.len() && matches!(b[p], b'-' | b'_' | b' ') {
            p += 1;
        }
        if t[p..].starts_with("ZONE") {
            p += 4;
            while p < b.len() && matches!(b[p], b'-' | b'_' | b' ') {
                p += 1;
            }
        }
        let ini = p;
        while p < b.len() && b[p].is_ascii_digit() && p - ini < 2 {
            p += 1;
        }
        let zona: u8 = t[ini..p].parse().ok().filter(|z| (1..=60).contains(z))?;
        while p < b.len() && b[p] == b' ' {
            p += 1;
        }
        let sur = b.get(p) == Some(&b'S');
        let antes = format!(
            "{} {}",
            &t[..i],
            datum_dicho.map(str::to_uppercase).unwrap_or_default()
        );
        let datum = match num_datum {
            "84" => Datum::Wgs84,
            "83" => Datum::Nad83,
            "27" => Datum::Nad27,
            _ if ["SIRGAS-CHILE", "SIRGASCHILE", "SIRGAS_CHILE"]
                .iter()
                .any(|k| antes.contains(k)) =>
            {
                Datum::SirgasChile
            }
            _ if antes.contains("SIRGAS") => Datum::Sirgas2000,
            _ if antes.contains("PSAD") => Datum::Psad56,
            _ if antes.contains("SAD69") || antes.contains("SAD-69") => Datum::Sad69,
            _ if antes.contains("ETRS") || antes.contains("ETRF") => Datum::Etrs89,
            _ if antes.contains("ED50") || antes.contains("ED-50") => Datum::Ed50,
            _ if antes.contains("NAD83") => Datum::Nad83,
            _ if antes.contains("NAD27") => Datum::Nad27,
            _ => Datum::Wgs84,
        };
        Some(Sistema { datum, zona, sur })
    }

    /// De un codigo EPSG (el de una GeoTIFF): los UTM de los datums de la lista.
    pub fn de_epsg(codigo: u32) -> Option<Sistema> {
        let s = |datum, zona: u32, sur| {
            Some(Sistema {
                datum,
                zona: zona as u8,
                sur,
            })
        };
        match codigo {
            32601..=32660 => s(Datum::Wgs84, codigo - 32600, false),
            32701..=32760 => s(Datum::Wgs84, codigo - 32700, true),
            // SIRGAS 2000: 31965-31976 son las 11N-22N; 31977-31985, las 17S-25S.
            31965..=31976 => s(Datum::Sirgas2000, codigo - 31954, false),
            31977..=31985 => s(Datum::Sirgas2000, codigo - 31960, true),
            // PSAD56: 24817-24821 las 17N-21N; 24877-24882 las 17S-22S.
            24817..=24821 => s(Datum::Psad56, codigo - 24800, false),
            24877..=24882 => s(Datum::Psad56, codigo - 24860, true),
            // SAD69: 29168-29172 las 18N-22N; 29187-29195 las 17S-25S.
            29168..=29172 => s(Datum::Sad69, codigo - 29150, false),
            29187..=29195 => s(Datum::Sad69, codigo - 29170, true),
            25828..=25838 => s(Datum::Etrs89, codigo - 25800, false),
            23028..=23038 => s(Datum::Ed50, codigo - 23000, false),
            26901..=26923 => s(Datum::Nad83, codigo - 26900, false),
            26701..=26722 => s(Datum::Nad27, codigo - 26700, false),
            _ => None,
        }
    }
}

/// Metros por unidad del dibujo segun `$INSUNITS` (0, sin unidades: metros).
pub fn metros_por_unidad(insunits: i32) -> f64 {
    match insunits {
        1 => 0.0254,
        2 => 0.3048,
        3 => 1609.344,
        4 => 0.001,
        5 => 0.01,
        6 => 1.0,
        7 => 1000.0,
        8 => 0.000_000_025_4,
        9 => 0.000_025_4,
        10 => 0.9144,
        14 => 0.1,
        15 => 10.0,
        16 => 100.0,
        21 => 1200.0 / 3937.0,
        _ => 1.0,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn s(datum: Datum, zona: u8, sur: bool) -> Option<Sistema> {
        Some(Sistema { datum, zona, sur })
    }

    #[test]
    fn un_sistema_de_la_lista_pasa_a_geograficas_y_vuelve() {
        let si = Sistema {
            datum: Datum::Sirgas2000,
            zona: 23,
            sur: true,
        };
        let en = si.de_geograficas(-23.5505, -46.6333);
        let g = si.a_geograficas(en[0], en[1]);
        assert!((g[0] + 23.5505).abs() < 1e-7 && (g[1] + 46.6333).abs() < 1e-7);
    }

    #[test]
    fn los_codigos_de_cs_map_y_epsg() {
        assert_eq!(Sistema::de_id("UTM84-19S", None), s(Datum::Wgs84, 19, true));
        assert_eq!(
            Sistema::de_id("SIRGAS2000.UTM-19S", None),
            s(Datum::Sirgas2000, 19, true)
        );
        assert_eq!(
            Sistema::de_id("PSAD56.UTM-18S", None).map(|x| x.datum),
            Some(Datum::Psad56)
        );
        assert_eq!(Sistema::de_id("UTM83-17", None), s(Datum::Nad83, 17, false));
        assert_eq!(
            Sistema::de_id("ED50-UTM30", None).map(|x| x.datum),
            Some(Datum::Ed50)
        );
        assert_eq!(
            Sistema::de_id("SIRGAS-Chile.UTM-19S", None).map(|x| x.datum),
            Some(Datum::SirgasChile)
        );
        assert_eq!(
            Sistema::de_id("UTM-19S", Some("PSAD56")),
            s(Datum::Psad56, 19, true)
        );
        for (i, x) in Sistema::todos().iter().enumerate() {
            if i % 37 == 0 {
                assert_eq!(Sistema::de_id(&x.id(), None), Some(*x), "{}", x.id());
            }
        }
        assert_eq!(Sistema::de_id("LL84", None), None);
        assert_eq!(Sistema::de_id("", None), None);
        assert_eq!(Sistema::de_epsg(32719), s(Datum::Wgs84, 19, true));
        assert_eq!(Sistema::de_epsg(31983), s(Datum::Sirgas2000, 23, true));
        assert_eq!(Sistema::de_epsg(25830), s(Datum::Etrs89, 30, false));
        assert_eq!(Sistema::de_epsg(4326), None);
        assert_eq!(Sistema::todos().len(), Datum::TODOS.len() * 120);
    }

    #[test]
    fn las_unidades_del_dibujo() {
        assert_eq!(metros_por_unidad(6), 1.0);
        assert_eq!(metros_por_unidad(4), 0.001);
        assert_eq!(metros_por_unidad(0), 1.0);
    }
}
