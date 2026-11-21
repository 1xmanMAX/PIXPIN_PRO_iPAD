//! **Las unidades del archivo**: la de fuerza, la de longitud y la de temperatura, como las escribe el programa
//! («Kip, in, F», `UNITS "N" "MM" "C"`, `UNIT METER KN`, `LENgth=m Force=kN`), y cuánto es la de longitud en
//! metros. Se dicen como las escribe el archivo, normalizadas («kN», «m», «kgf», «cm», «kip», «in»).

#[derive(Debug, Clone, PartialEq)]
pub struct Unidades {
    /// «kN», «N», «kgf», «tonf», «kip», «lb»… (vacío si el archivo no la dice).
    pub fuerza: String,
    /// «m», «cm», «mm», «in», «ft» (vacío si el archivo no la dice).
    pub longitud: String,
    /// «C» o «F», si la dice.
    pub temperatura: Option<String>,
    /// Cuántos metros es una unidad de longitud del archivo (1 si no se sabe).
    pub a_metros: f64,
    /// Si las dijo el archivo (si no, se toman metros).
    pub declaradas: bool,
}

impl Unidades {
    pub fn desconocidas() -> Unidades {
        Unidades {
            fuerza: String::new(),
            longitud: String::new(),
            temperatura: None,
            a_metros: 1.0,
            declaradas: false,
        }
    }

    /// Con una fuerza y una longitud ya normalizadas.
    pub fn de(fuerza: &str, longitud: &str) -> Unidades {
        let a_metros = metros_de(longitud).unwrap_or(1.0);
        Unidades {
            fuerza: fuerza.into(),
            longitud: longitud.into(),
            temperatura: None,
            a_metros,
            declaradas: !longitud.is_empty(),
        }
    }

    /// «kN, m» (o «kip, in, F»): para decirlas.
    pub fn texto(&self) -> String {
        let mut v: Vec<&str> = Vec::new();
        if !self.fuerza.is_empty() {
            v.push(&self.fuerza);
        }
        if !self.longitud.is_empty() {
            v.push(&self.longitud);
        }
        if let Some(t) = self.temperatura.as_deref() {
            v.push(t);
        }
        v.join(", ")
    }

    /// La unidad de longitud para escribir junto a una medida (o «» si no se sabe).
    pub fn l(&self) -> &str {
        &self.longitud
    }

    /// Aplica una palabra suelta: si es una unidad de fuerza, de longitud o de temperatura, la toma. Devuelve si la
    /// reconoció.
    pub fn tomar(&mut self, palabra: &str) -> bool {
        if let Some(l) = longitud(palabra) {
            self.longitud = l.into();
            self.a_metros = metros_de(l).unwrap_or(1.0);
            self.declaradas = true;
            true
        } else if let Some(f) = fuerza(palabra) {
            self.fuerza = f.into();
            true
        } else {
            match palabra.trim().to_ascii_uppercase().as_str() {
                "C" | "CELSIUS" => {
                    self.temperatura = Some("C".into());
                    true
                }
                "F" | "FAHRENHEIT" => {
                    self.temperatura = Some("F".into());
                    true
                }
                _ => false,
            }
        }
    }

    /// Las de un texto con varias, separadas por comas, espacios o comillas («Kip, in, F»; `"N"  "MM"  "C"`).
    pub fn de_texto(texto: &str) -> Unidades {
        let mut u = Unidades::desconocidas();
        for p in texto
            .split(|c: char| c == ',' || c == '"' || c == '\'' || c.is_whitespace())
            .filter(|p| !p.is_empty())
        {
            u.tomar(p);
        }
        u
    }
}

/// Una unidad de longitud, normalizada.
pub fn longitud(p: &str) -> Option<&'static str> {
    Some(
        match p.trim().trim_end_matches('.').to_ascii_lowercase().as_str() {
            "m" | "meter" | "meters" | "metre" | "metres" | "mete" | "metro" | "metros" | "mtr" => {
                "m"
            }
            "cm" | "cms" | "centimeter" | "centimeters" | "centimetre" | "centimetres" | "cent" => {
                "cm"
            }
            "mm" | "mms" | "millimeter" | "millimeters" | "millimetre" | "millimetres"
            | "mmeter" => "mm",
            "in" | "inch" | "inches" | "inche" | "inc" => "in",
            "ft" | "feet" | "foot" | "fee" => "ft",
            "km" | "kilometer" | "kilometers" => "km",
            "dm" | "decimeter" | "decimeters" | "dme" => "dm",
            _ => return None,
        },
    )
}

/// Una unidad de fuerza, normalizada.
pub fn fuerza(p: &str) -> Option<&'static str> {
    Some(
        match p.trim().trim_end_matches('.').to_ascii_lowercase().as_str() {
            "kn" | "kns" | "kilonewton" | "kilonewtons" => "kN",
            "n" | "newton" | "newtons" | "newt" | "nw" => "N",
            "mn" | "mns" | "meganewton" | "meganewtons" => "MN",
            "kgf" | "kg" | "kgs" | "kilogram" | "kilograms" | "kilo" => "kgf",
            "tonf" | "ton" | "tf" | "t" | "mton" | "mtons" | "mtf" | "metric_ton" | "tonne"
            | "tonnes" => "tonf",
            "kip" | "kips" | "k" => "kip",
            "lb" | "lbs" | "lbf" | "pound" | "pounds" | "poun" => "lb",
            "dan" | "dn" | "dns" | "decanewton" | "decanewtons" => "daN",
            _ => return None,
        },
    )
}

/// Cuántos metros es una unidad de longitud normalizada.
pub fn metros_de(l: &str) -> Option<f64> {
    Some(match l {
        "m" => 1.0,
        "cm" => 0.01,
        "mm" => 0.001,
        "in" => 0.0254,
        "ft" => 0.3048,
        "km" => 1000.0,
        "dm" => 0.1,
        _ => return None,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_de_csi_y_las_de_staad() {
        let u = Unidades::de_texto("Kip, in, F");
        assert_eq!(
            (
                u.fuerza.as_str(),
                u.longitud.as_str(),
                u.temperatura.as_deref()
            ),
            ("kip", "in", Some("F"))
        );
        assert!((u.a_metros - 0.0254).abs() < 1e-12);
        let u = Unidades::de_texto("\"N\"  \"MM\"  \"C\"");
        assert_eq!(u.texto(), "N, mm, C");
        let u = Unidades::de_texto("tonf, m, C");
        assert_eq!(u.texto(), "tonf, m, C");
        let u = Unidades::de_texto("Kgf, cm, C");
        assert_eq!(u.texto(), "kgf, cm, C");
        assert!((u.a_metros - 0.01).abs() < 1e-12);
        let mut u = Unidades::desconocidas();
        assert!(u.tomar("METER") && u.tomar("KN"));
        assert_eq!(u.texto(), "kN, m");
    }
}
