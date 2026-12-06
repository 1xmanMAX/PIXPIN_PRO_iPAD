//! **Donde esta este equipo**, para lo que se pone en un mapa sin decir
//! donde (29-nov-2026: la zona UTM de un archivo de puntos que no la trae,
//! `pindesk_replanteo::zona`). Tres pistas, de la mas fina a la mas gruesa:
//!
//! - [`ubicacion`]: la latitud y la longitud que da Windows
//!   (`Windows.Devices.Geolocation`), solo si el usuario se lo permite a las
//!   apps de escritorio; si no, `None` sin preguntar nada mas. Bloquea hasta
//!   `espera`: se llama desde un hilo de fondo.
//! - [`pais`]: el de la configuracion regional (ISO 3166, «PE»).
//! - [`zona_horaria`]: el nombre de Windows («SA Pacific Standard Time») o,
//!   fuera de Windows, el de IANA («America/Lima»).

use std::time::Duration;

/// El pais de la configuracion regional del usuario, en dos letras.
#[cfg(windows)]
pub fn pais() -> Option<String> {
    use windows::Win32::Globalization::GetUserDefaultGeoName;
    let mut b = [0u16; 16];
    // SAFETY: buffer propio de tamano conocido.
    let n = unsafe { GetUserDefaultGeoName(&mut b) };
    if n <= 1 {
        return None;
    }
    dos_letras(&String::from_utf16_lossy(&b[..n as usize - 1]))
}

/// Lo mismo sin Windows: la region de `LC_ALL`, `LC_MESSAGES` o `LANG`
/// (`es_PE.UTF-8` → «PE»).
#[cfg(not(windows))]
pub fn pais() -> Option<String> {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|v| std::env::var(v).ok())
        .find_map(|t| pais_de_etiqueta(&t))
}

/// El pais de una etiqueta de idioma: `es-PE`, `es_PE.UTF-8` → «PE».
pub fn pais_de_etiqueta(etiqueta: &str) -> Option<String> {
    let t = etiqueta.split(['.', '@']).next().unwrap_or("");
    t.split(['-', '_']).skip(1).find_map(dos_letras)
}

fn dos_letras(t: &str) -> Option<String> {
    let t = t.trim();
    (t.len() == 2 && t.chars().all(|c| c.is_ascii_alphabetic())).then(|| t.to_ascii_uppercase())
}

/// La zona horaria de Windows (`TimeZoneKeyName`).
#[cfg(windows)]
pub fn zona_horaria() -> Option<String> {
    use windows::Win32::System::Time::{
        DYNAMIC_TIME_ZONE_INFORMATION, GetDynamicTimeZoneInformation,
    };
    let mut z = DYNAMIC_TIME_ZONE_INFORMATION::default();
    // SAFETY: estructura propia que la llamada rellena.
    let r = unsafe { GetDynamicTimeZoneInformation(&mut z) };
    if r == u32::MAX {
        return None;
    }
    let fin = z
        .TimeZoneKeyName
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(z.TimeZoneKeyName.len());
    let t = String::from_utf16_lossy(&z.TimeZoneKeyName[..fin]);
    (!t.trim().is_empty()).then(|| t.trim().to_string())
}

/// Lo mismo sin Windows: `TZ` o a donde apunta `/etc/localtime`
/// (`.../zoneinfo/America/Lima` → «America/Lima»).
#[cfg(not(windows))]
pub fn zona_horaria() -> Option<String> {
    if let Ok(t) = std::env::var("TZ")
        && let Some(n) = iana_de(t.trim_start_matches(':'))
    {
        return Some(n);
    }
    let destino = std::fs::read_link("/etc/localtime").ok()?;
    iana_de(&destino.to_string_lossy())
}

/// El nombre de IANA de una ruta de `zoneinfo` (o el nombre tal cual).
pub fn iana_de(t: &str) -> Option<String> {
    let n = match t.find("zoneinfo/") {
        Some(i) => &t[i + "zoneinfo/".len()..],
        None => t,
    };
    (n.contains('/') && !n.starts_with('/')).then(|| n.to_string())
}

/// **La latitud y la longitud de este equipo**, si Windows la sabe y deja
/// verla (Configuracion → Privacidad → Ubicacion, «Permitir que las apps de
/// escritorio accedan a tu ubicacion»). Espera como mucho `espera`.
#[cfg(windows)]
pub fn ubicacion(espera: Duration) -> Option<[f64; 2]> {
    use windows::Devices::Geolocation::Geolocator;
    use windows::Foundation::TimeSpan;
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
    // SAFETY: este hilo entra en el apartamento de varios hilos; se sale al
    // terminar (solo si se entro).
    let entro = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
    let r = (|| -> windows::core::Result<[f64; 2]> {
        let g = Geolocator::new()?;
        // Una de hace menos de una hora vale (la de la red o el wifi).
        let hora = TimeSpan {
            Duration: 36_000_000_000,
        };
        let plazo = TimeSpan {
            Duration: (espera.as_millis() as i64).saturating_mul(10_000),
        };
        let p = g
            .GetGeopositionAsyncWithAgeAndTimeout(hora, plazo)?
            .join()?;
        let b = p.Coordinate()?.Point()?.Position()?;
        Ok([b.Latitude, b.Longitude])
    })();
    if entro {
        // SAFETY: empareja el CoInitializeEx que salio bien.
        unsafe { CoUninitialize() };
    }
    r.ok()
        .filter(|[la, lo]| (-90.0..=90.0).contains(la) && (-180.0..=180.0).contains(lo))
}

/// Sin Windows no se pregunta: la app de Apple pasara la suya.
#[cfg(not(windows))]
pub fn ubicacion(_espera: Duration) -> Option<[f64; 2]> {
    None
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_pais_y_la_zona_de_las_etiquetas() {
        assert_eq!(pais_de_etiqueta("es-PE").as_deref(), Some("PE"));
        assert_eq!(pais_de_etiqueta("es_CL.UTF-8").as_deref(), Some("CL"));
        assert_eq!(pais_de_etiqueta("zh-Hans-CN").as_deref(), Some("CN"));
        // Caso negativo: sin region no se inventa.
        assert_eq!(pais_de_etiqueta("es"), None);
        assert_eq!(pais_de_etiqueta("C.UTF-8"), None);
        assert_eq!(
            iana_de("/usr/share/zoneinfo/America/Lima").as_deref(),
            Some("America/Lima")
        );
        assert_eq!(
            iana_de("America/Santiago").as_deref(),
            Some("America/Santiago")
        );
        assert_eq!(iana_de("UTC"), None);
    }
}
