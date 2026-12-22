//! **Cuanto tardo cada fase de una vuelta** (sincro rapida). Puerto de
//! `sincro/MedidasDeLaVuelta.kt` de Android 0.288.0, con sus mismos archivos:
//! `sincro/ultima-vuelta.json` y las [GUARDADAS] ultimas en
//! `sincro/vueltas.jsonl`. **Sin datos personales**: ni nombres de chats, ni
//! de aparatos, ni rutas; solo numeros. Sincronizar ensena la ultima.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::resumenes::Cuentas;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fase {
    Saludo,
    Catalogo,
    Inventario,
    Diferencias,
    Aplicar,
    Archivos,
    Cerrar,
}

impl Fase {
    pub const TODAS: [Fase; 7] = [
        Fase::Saludo,
        Fase::Catalogo,
        Fase::Inventario,
        Fase::Diferencias,
        Fase::Aplicar,
        Fase::Archivos,
        Fase::Cerrar,
    ];

    pub fn clave(self) -> &'static str {
        match self {
            Fase::Saludo => "saludo",
            Fase::Catalogo => "catalogo",
            Fase::Inventario => "inventario",
            Fase::Diferencias => "diferencias",
            Fase::Aplicar => "aplicar",
            Fase::Archivos => "archivos",
            Fase::Cerrar => "cerrar",
        }
    }
}

/// El cronometro de una vuelta. Siempre hay como mucho una fase en marcha:
/// lo que se mide dentro de otra se le descuenta a la de fuera.
#[derive(Debug, Clone)]
pub struct Medidas {
    empezo: Instant,
    fases: [Duration; 7],
    dentro: Option<Fase>,
    desde: Instant,
    pub chats: u32,
    pub quietos: u32,
    pub parciales: u32,
    pub enteros: u32,
    pub huecos: u32,
}

impl Medidas {
    /// Desde `empezo` (el saludo, que va antes de que haya sesion).
    pub fn desde(empezo: Instant) -> Medidas {
        let mut m = Medidas {
            empezo,
            fases: Default::default(),
            dentro: None,
            desde: Instant::now(),
            chats: 0,
            quietos: 0,
            parciales: 0,
            enteros: 0,
            huecos: 0,
        };
        m.fases[Fase::Saludo as usize] = empezo.elapsed();
        m
    }

    /// Pasa a `fase` (o a ninguna) y devuelve la que habia, para volver a
    /// ella. Si por un error no se vuelve, lo que siga se cuenta en esta.
    pub fn pasar(&mut self, fase: Option<Fase>) -> Option<Fase> {
        let ahora = Instant::now();
        if let Some(f) = self.dentro {
            self.fases[f as usize] += ahora - self.desde;
        }
        self.desde = ahora;
        std::mem::replace(&mut self.dentro, fase)
    }

    /// Quita del total un rato que no es de la vuelta (el usuario eligiendo).
    pub fn descontar(&mut self, rato: Duration) {
        self.empezo += rato;
    }

    pub fn ms(&self, f: Fase) -> i64 {
        self.fases[f as usize].as_millis() as i64
    }

    pub fn registro(&mut self, cuando: i64, cortada: bool, c: Cuentas) -> Registro {
        self.pasar(None);
        Registro {
            cuando,
            total_ms: self.empezo.elapsed().as_millis() as i64,
            fases: Fase::TODAS
                .iter()
                .map(|f| (f.clave().to_string(), self.ms(*f)))
                .collect(),
            chats: self.chats,
            quietos: self.quietos,
            parciales: self.parciales,
            enteros: self.enteros,
            huecos: self.huecos,
            archivos_leidos: c.leidos,
            archivos_recordados: c.recordados,
            bytes_leidos: c.bytes as i64,
            cortada,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Registro {
    pub cuando: i64,
    pub total_ms: i64,
    /// Milisegundos por fase ([Fase::clave]).
    pub fases: BTreeMap<String, i64>,
    pub chats: u32,
    pub quietos: u32,
    pub parciales: u32,
    pub enteros: u32,
    pub huecos: u32,
    pub archivos_leidos: u32,
    pub archivos_recordados: u32,
    pub bytes_leidos: i64,
    /// Se corto (o se detuvo, o cedio el paso) antes de acabar.
    pub cortada: bool,
}

impl Registro {
    pub fn ms(&self, f: Fase) -> i64 {
        self.fases.get(f.clave()).copied().unwrap_or(0)
    }
}

pub const GUARDADAS: usize = 50;
static CERROJO: Mutex<()> = Mutex::new(());

/// Guarda `r` como la ultima vuelta y la anade a la historia corta. Nunca
/// falla y no baja nada al disco: perder esto no cuesta nada.
pub fn guardar(raiz: &Path, r: &Registro) {
    let _uno = CERROJO.lock().unwrap_or_else(|e| e.into_inner());
    let Ok(texto) = serde_json::to_string(r) else {
        return;
    };
    let c = raiz.join("sincro");
    let _ = std::fs::create_dir_all(&c);
    let tmp = c.join("ultima-vuelta.json.tmp");
    if std::fs::write(&tmp, &texto).is_ok() {
        let _ = std::fs::rename(&tmp, c.join("ultima-vuelta.json"));
    }
    let historia = c.join("vueltas.jsonl");
    let mut todo = std::fs::read_to_string(&historia).unwrap_or_default();
    todo.push_str(&texto);
    todo.push('\n');
    let l: Vec<&str> = todo.lines().filter(|l| !l.trim().is_empty()).collect();
    let ultimas = l[l.len().saturating_sub(GUARDADAS)..].join("\n") + "\n";
    let _ = std::fs::write(&historia, ultimas);
}

/// La ultima vuelta medida en este equipo.
pub fn ultima(raiz: &Path) -> Option<Registro> {
    let t = std::fs::read_to_string(raiz.join("sincro").join("ultima-vuelta.json")).ok()?;
    serde_json::from_str(&t).ok()
}

/// Las ultimas vueltas, de la mas vieja a la mas nueva.
pub fn historia(raiz: &Path) -> Vec<Registro> {
    std::fs::read_to_string(raiz.join("sincro").join("vueltas.jsonl"))
        .map(|t| {
            t.lines()
                .filter_map(|l| serde_json::from_str(l).ok())
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lo_de_dentro_se_le_descuenta_a_lo_de_fuera() {
        let mut m = Medidas::desde(Instant::now());
        let espera = || std::thread::sleep(Duration::from_millis(30));
        let fuera = m.pasar(Some(Fase::Diferencias));
        assert_eq!(fuera, None);
        let antes = m.pasar(Some(Fase::Inventario));
        espera();
        espera();
        m.pasar(antes);
        espera();
        m.pasar(fuera);
        let r = m.registro(7, false, Cuentas::default());
        assert!(r.ms(Fase::Inventario) >= 60, "{r:?}");
        assert!(
            r.ms(Fase::Diferencias) >= 30 && r.ms(Fase::Diferencias) < 60,
            "{r:?}"
        );
        assert!(r.total_ms >= 90);
        assert_eq!(r.ms(Fase::Aplicar), 0);
    }

    #[test]
    fn se_guarda_la_ultima_y_solo_las_ultimas() {
        let d = std::env::temp_dir().join(format!("pixpin-medidas-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(ultima(&d), None);
        for i in 0..GUARDADAS as i64 + 7 {
            let r = Registro {
                cuando: i,
                ..Default::default()
            };
            guardar(&d, &r);
        }
        assert_eq!(ultima(&d).unwrap().cuando, GUARDADAS as i64 + 6);
        let h = historia(&d);
        assert_eq!((h.len(), h[0].cuando), (GUARDADAS, 7));
        // Lo que escribe Android se lee igual, con lo que no se conoce.
        std::fs::write(
            d.join("sincro/ultima-vuelta.json"),
            r#"{"cuando":5,"totalMs":1200,"fases":{"saludo":3},"archivosLeidos":2,"cosa":1}"#,
        )
        .unwrap();
        let r = ultima(&d).unwrap();
        assert_eq!(
            (r.total_ms, r.ms(Fase::Saludo), r.archivos_leidos),
            (1200, 3, 2)
        );
        let _ = std::fs::remove_dir_all(&d);
    }
}
