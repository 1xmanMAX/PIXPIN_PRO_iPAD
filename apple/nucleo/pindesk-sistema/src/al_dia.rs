//! **Lo abierto y lo pintado de un archivo, al dia con el archivo** (Android
//! `40b700b0`, `pdf/ArchivoAlDia.kt`, 13-dic-2026; el usuario: «con un Word
//! lo edito y todo pero al final cuando lo abro en PinDesk dice que se edito
//! pero no veo nada de lo editado»).
//!
//! Word, Excel, Paint o cualquier otra aplicacion («Editar en…», «Abrir con
//! otra aplicacion») guarda **encima del mismo archivo**. Lo que PinDesk
//! guarda en memoria de un archivo mientras vive (la miniatura del chat, el
//! documento abierto en un visor) iba solo por la ruta: sin mirar el
//! archivo, se seguia ensenando lo de antes.
//!
//! Una sola utilidad para todos los visores, como en Android:
//!
//! - [`Sello`]: **fecha y peso** del archivo, sin leerlo (un `stat`).
//! - [`al_dia`]: **antes de abrir** una ruta se apunta su sello; si no es el
//!   de la ultima vez, lo guardado de ella se suelta ([`olvidar`]).
//! - [`olvidar`]: quien sabe que cambio (la vuelta de «Editar en…», que
//!   compara la huella) lo dice. Corren los que se apuntaron con
//!   [`al_soltar`] (las memorias de todo el proceso) y queda en la lista de
//!   [`Olvidos`], que miran las memorias de cada ventana (las miniaturas)
//!   cuando les viene bien.
//! - [`Vigia`]: **un visor abierto** sobre una ruta; [`Vigia::cambio`] dice
//!   si el archivo es otro desde que se abrio, para volver a abrirlo con lo
//!   nuevo.
//!
//! Solo mira fecha y peso: barato, se puede llamar en cada apertura. Dos
//! guardados con el mismo peso en el mismo tic del reloj no se distinguen;
//! para eso esta [`olvidar`], que llama quien compara la huella.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

/// **Fecha y peso** de un archivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Sello {
    pub peso: u64,
    pub fecha: Option<SystemTime>,
}

impl Sello {
    /// El de `ruta`, o `None` si no es un archivo (no esta, es una carpeta).
    pub fn de(ruta: &Path) -> Option<Sello> {
        let m = std::fs::metadata(ruta)
            .ok()
            .filter(std::fs::Metadata::is_file)?;
        Some(Sello {
            peso: m.len(),
            fecha: m.modified().ok(),
        })
    }
}

/// **Los sellos con que se abrio cada ruta** (la logica de [`al_dia`], sin
/// disco, para probarla).
#[derive(Debug, Default)]
pub struct Vistos {
    mapa: HashMap<PathBuf, Sello>,
}

impl Vistos {
    /// Se va a abrir `ruta` con `sello`: se apunta y dice si cambio desde la
    /// ultima vez (la primera vez no cuenta: no habia nada guardado).
    pub fn apuntar(&mut self, ruta: &Path, sello: Option<Sello>) -> bool {
        let Some(s) = sello else { return false };
        match self.mapa.insert(ruta.to_path_buf(), s) {
            Some(antes) => antes != s,
            None => false,
        }
    }

    pub fn quitar(&mut self, ruta: &Path) {
        self.mapa.remove(ruta);
    }
}

/// Las rutas olvidadas, con su numero, para [`Olvidos`]. Las mas viejas se
/// caen: quien se quedo atras de [`TOPE_DE_OLVIDOS`] lo suelta todo.
#[derive(Debug, Default)]
struct Lista {
    siguiente: u64,
    rutas: VecDeque<(u64, PathBuf)>,
}

/// Cuantas olvidadas se recuerdan para las memorias de cada ventana.
pub const TOPE_DE_OLVIDOS: usize = 256;

struct Estado {
    vistos: Vistos,
    lista: Lista,
    soltadores: Vec<fn(&Path)>,
}

static ESTADO: Mutex<Option<Estado>> = Mutex::new(None);

fn con_estado<T>(f: impl FnOnce(&mut Estado) -> T) -> T {
    let mut g = ESTADO.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(|| Estado {
        vistos: Vistos::default(),
        lista: Lista::default(),
        soltadores: Vec::new(),
    }))
}

/// **Antes de abrir `ruta`**: se apunta su sello y, si no es el de la ultima
/// vez que se abrio en este proceso, lo guardado de ella se suelta. Devuelve
/// si se solto algo.
pub fn al_dia(ruta: &Path) -> bool {
    let sello = Sello::de(ruta);
    let cambio = con_estado(|e| e.vistos.apuntar(ruta, sello));
    if cambio {
        soltar(ruta);
    }
    cambio
}

/// **`ruta` cambio** (lo dice quien lo sabe: la vuelta de «Editar en…», un
/// visor que lo vio cambiar): lo guardado de ella ya no vale.
pub fn olvidar(ruta: &Path) {
    con_estado(|e| e.vistos.quitar(ruta));
    soltar(ruta);
}

fn soltar(ruta: &Path) {
    let soltadores = con_estado(|e| {
        let l = &mut e.lista;
        l.rutas.push_back((l.siguiente, ruta.to_path_buf()));
        l.siguiente += 1;
        while l.rutas.len() > TOPE_DE_OLVIDOS {
            l.rutas.pop_front();
        }
        e.soltadores.clone()
    });
    // Fuera del cerrojo: un soltador puede tardar o mirar el disco.
    for s in soltadores {
        s(ruta);
    }
}

/// **Apunta una memoria de todo el proceso** que guarda cosas por ruta: se
/// le llama con cada ruta que cambia. Una vez (las repetidas no cuentan).
pub fn al_soltar(soltador: fn(&Path)) {
    con_estado(|e| {
        if !e.soltadores.contains(&soltador) {
            e.soltadores.push(soltador);
        }
    });
}

/// Lo que una memoria de ventana tiene que soltar ([`Olvidos::nuevos`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Nuevos {
    /// Nada desde la ultima vez.
    Nada,
    /// Estas rutas.
    Rutas(Vec<PathBuf>),
    /// Se quedo atras de la lista: todo.
    Todo,
}

/// **Lo olvidado que una memoria de ventana aun no vio** (las miniaturas del
/// chat, que viven en su ventana y no se pueden apuntar con [`al_soltar`]).
#[derive(Debug, Clone)]
pub struct Olvidos {
    visto: u64,
}

impl Default for Olvidos {
    fn default() -> Self {
        Olvidos::desde_ahora()
    }
}

impl Olvidos {
    /// Solo lo que se olvide de aqui en adelante.
    pub fn desde_ahora() -> Olvidos {
        Olvidos {
            visto: con_estado(|e| e.lista.siguiente),
        }
    }

    /// Lo olvidado desde la ultima vez que se pregunto. Barato si no hay
    /// nada (un cerrojo y una comparacion).
    pub fn nuevos(&mut self) -> Nuevos {
        con_estado(|e| nuevos_de(&e.lista, &mut self.visto))
    }
}

fn nuevos_de(l: &Lista, visto: &mut u64) -> Nuevos {
    if *visto >= l.siguiente {
        return Nuevos::Nada;
    }
    let primero = l.rutas.front().map_or(l.siguiente, |(n, _)| *n);
    let r = if *visto < primero {
        Nuevos::Todo
    } else {
        Nuevos::Rutas(
            l.rutas
                .iter()
                .filter(|(n, _)| *n >= *visto)
                .map(|(_, r)| r.clone())
                .collect(),
        )
    };
    *visto = l.siguiente;
    r
}

/// **Un visor abierto sobre una ruta**: su sello al abrirlo. [`Vigia::cambio`]
/// dice si el archivo es otro; entonces lo de antes ya esta olvidado y el
/// visor se vuelve a abrir con lo nuevo.
#[derive(Debug, Clone)]
pub struct Vigia {
    ruta: PathBuf,
    sello: Option<Sello>,
    mirado: Option<Instant>,
}

impl Vigia {
    pub fn nueva(ruta: &Path) -> Vigia {
        Vigia::con_sello(ruta, Sello::de(ruta))
    }

    /// Con un sello dado (las pruebas).
    pub fn con_sello(ruta: &Path, sello: Option<Sello>) -> Vigia {
        Vigia {
            ruta: ruta.to_path_buf(),
            sello,
            mirado: None,
        }
    }

    pub fn ruta(&self) -> &Path {
        &self.ruta
    }

    /// Si el archivo cambio desde que se abrio (o desde el ultimo cambio
    /// visto). Un `stat`. Un archivo que deja de estar (se esta escribiendo:
    /// algunas aplicaciones borran y vuelven a crear) no cuenta todavia.
    pub fn cambio(&mut self) -> bool {
        let ahora = Sello::de(&self.ruta);
        let cambio = self.comparar(ahora);
        if cambio {
            olvidar(&self.ruta);
        }
        cambio
    }

    /// Como [`Vigia::cambio`], pero mirando el disco como mucho cada `cada`,
    /// o ya si `avisado` (la vigia de la carpeta dijo que algo cambio).
    pub fn cambio_cada(&mut self, ahora: Instant, cada: Duration, avisado: bool) -> bool {
        let toca = avisado
            || self
                .mirado
                .is_none_or(|t| ahora.saturating_duration_since(t) >= cada);
        if !toca {
            return false;
        }
        self.mirado = Some(ahora);
        self.cambio()
    }

    /// La cuenta de [`Vigia::cambio`] con el sello ya leido.
    pub fn comparar(&mut self, ahora: Option<Sello>) -> bool {
        let Some(ahora) = ahora else { return false };
        let antes = self.sello.replace(ahora);
        antes.is_some_and(|a| a != ahora)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn sello(peso: u64, segundos: u64) -> Option<Sello> {
        Some(Sello {
            peso,
            fecha: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(segundos)),
        })
    }

    #[test]
    fn la_primera_apertura_no_cuenta_y_la_segunda_con_otro_sello_si() {
        let mut v = Vistos::default();
        let r = Path::new("informe.docx");
        assert!(!v.apuntar(r, sello(100, 1)));
        assert!(
            !v.apuntar(r, sello(100, 1)),
            "el mismo archivo no se suelta"
        );
        assert!(v.apuntar(r, sello(90, 2)), "Word lo guardo mas corto");
        assert!(!v.apuntar(r, sello(90, 2)));
        // Mismo peso, otra fecha: tambien cambio.
        assert!(v.apuntar(r, sello(90, 3)));
    }

    #[test]
    fn caso_negativo_un_archivo_que_no_esta_no_suelta_nada() {
        let mut v = Vistos::default();
        let r = Path::new("no-esta.pdf");
        assert!(!v.apuntar(r, None));
        assert!(!v.apuntar(r, sello(1, 1)));
        assert!(!v.apuntar(r, None));
    }

    #[test]
    fn la_vigia_ve_el_cambio_una_vez_y_no_cuenta_lo_que_falta_a_medias() {
        let mut g = Vigia::con_sello(Path::new("libro.xlsx"), sello(10, 1));
        assert!(!g.comparar(sello(10, 1)));
        // Excel borra y vuelve a crear: un momento sin archivo no es cambio.
        assert!(!g.comparar(None));
        assert!(g.comparar(sello(12, 2)));
        assert!(
            !g.comparar(sello(12, 2)),
            "el mismo cambio no se avisa dos veces"
        );
    }

    #[test]
    fn la_vigia_mira_el_disco_cada_tanto_o_si_la_avisan() {
        let d = std::env::temp_dir().join(format!("pindesk-al-dia-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("nota.md");
        std::fs::write(&f, "uno").unwrap();
        let mut g = Vigia::nueva(&f);
        let t0 = Instant::now();
        let cada = Duration::from_secs(2);
        assert!(!g.cambio_cada(t0, cada, false));
        std::fs::write(&f, "uno y dos").unwrap();
        // Dentro del plazo y sin aviso: no mira.
        assert!(!g.cambio_cada(t0 + Duration::from_millis(500), cada, false));
        // Con aviso de la carpeta: mira y lo ve.
        assert!(g.cambio_cada(t0 + Duration::from_millis(600), cada, true));
        std::fs::write(&f, "uno, dos y tres").unwrap();
        assert!(g.cambio_cada(t0 + Duration::from_secs(3), cada, false));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn los_olvidos_llegan_a_quien_mira_y_quien_se_quedo_atras_lo_suelta_todo() {
        let mut l = Lista::default();
        let mut visto = 0;
        assert_eq!(nuevos_de(&l, &mut visto), Nuevos::Nada);
        for i in 0..3 {
            l.rutas
                .push_back((l.siguiente, PathBuf::from(format!("{i}.png"))));
            l.siguiente += 1;
        }
        assert_eq!(
            nuevos_de(&l, &mut visto),
            Nuevos::Rutas(vec!["0.png".into(), "1.png".into(), "2.png".into()])
        );
        assert_eq!(nuevos_de(&l, &mut visto), Nuevos::Nada);
        // Se cayeron de la lista las que no vio: todo.
        l.rutas.clear();
        l.rutas.push_back((10, "10.png".into()));
        l.siguiente = 11;
        assert_eq!(nuevos_de(&l, &mut visto), Nuevos::Todo);
        assert_eq!(visto, 11);
    }

    #[test]
    fn al_dia_y_olvidar_de_verdad_avisan_a_los_soltadores_y_a_los_olvidos() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static SOLTADAS: AtomicUsize = AtomicUsize::new(0);
        // Solo su archivo: la prueba de la vigia suelta otro a la vez.
        fn contar(r: &Path) {
            if r.ends_with("plano.pdf") {
                SOLTADAS.fetch_add(1, Ordering::SeqCst);
            }
        }
        al_soltar(contar);
        al_soltar(contar);
        let d = std::env::temp_dir().join(format!("pindesk-al-dia-2-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("plano.pdf");
        std::fs::write(&f, "1").unwrap();
        let mut olvidos = Olvidos::desde_ahora();
        let antes = SOLTADAS.load(Ordering::SeqCst);
        assert!(!al_dia(&f));
        std::fs::write(&f, "1234").unwrap();
        assert!(al_dia(&f));
        assert_eq!(
            SOLTADAS.load(Ordering::SeqCst),
            antes + 1,
            "una vez aunque se apunto dos"
        );
        match olvidos.nuevos() {
            Nuevos::Rutas(v) => assert!(v.contains(&f)),
            otro => panic!("{otro:?}"),
        }
        olvidar(&f);
        assert_eq!(SOLTADAS.load(Ordering::SeqCst), antes + 2);
        let _ = std::fs::remove_dir_all(&d);
    }
}
