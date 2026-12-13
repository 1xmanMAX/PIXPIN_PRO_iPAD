//! Quien es este equipo: su id, su nombre y su codigo de aparato.
//!
//! El mismo fichero y el mismo formato que PinDesk Android
//! (`sincro/Identidad.kt`, `IdentidadEnDisco`): `sincro/identidad.json` bajo
//! la raiz de datos. Android lo dejo escrito para «llevarlo tal cual a la
//! version de escritorio», y es lo que hace que un proyecto nacido aqui
//! lleve el codigo de este equipo (`K7Q2`) como el de cualquier telefono.
//!
//! El id se crea al azar la primera vez y no cambia nunca: renombrar el
//! equipo no puede cambiar los codigos de lo que ya viajo.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use pindesk_sistema::campana::Campana;
use serde::{Deserialize, Serialize};

use crate::codigos;

/// El tipo que pone este equipo en su ficha (`quitar_aparatos::TIPO_PC`).
const TIPO_PC: &str = pindesk_sincro::quitar_aparatos::TIPO_PC;

/// Un aparato (`Aparato` de Android).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Aparato {
    /// Al azar al instalar. Nunca se ensena.
    pub id: String,
    /// El que pone el usuario. Es lo que se ve al sincronizar.
    pub nombre: String,
    /// La letra dentro de un grupo, o nada.
    pub letra: Option<String>,
    /// Cuando entro al grupo (milisegundos desde 1970).
    pub desde: i64,
    /// Que es (dic-2026, Android `Aparato.tipo`): `"movil"`, `"tableta"` o
    /// `"pc"`. Este equipo pone `"pc"` en su ficha ([`Identidad::leer_o_crear`]).
    /// Solo se ensena en la lista de «Aparatos del grupo».
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tipo: Option<String>,
    #[serde(flatten)]
    pub resto: serde_json::Map<String, serde_json::Value>,
}

impl Aparato {
    /// Los cuatro signos fijos de este aparato (`Aparato.codigo`).
    pub fn codigo(&self) -> String {
        codigos::de_aparato(&self.id)
    }
}

/// `Identidad` de Android: este aparato, el grupo y sus miembros.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Identidad {
    pub yo: Aparato,
    /// El codigo del grupo tal como se teclea, o nada.
    pub codigo: Option<String>,
    pub miembros: Vec<Aparato>,
    /// **Los aparatos que se quitaron del grupo** (dic-2026, Android
    /// `Identidad.bajas`, el mismo formato): viajan en cada saludo para que
    /// todos los olviden. Ver `pindesk_sincro::quitar_aparatos`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bajas: Vec<pindesk_sincro::mensajes::Baja>,
    #[serde(flatten)]
    pub resto: serde_json::Map<String, serde_json::Value>,
}

pub fn ruta(raiz: &Path) -> PathBuf {
    raiz.join("sincro").join("identidad.json")
}

/// Suena cada vez que este proceso guarda una identidad
/// ([`Identidad::guardar`]), sea de la raiz que sea.
static CAMPANA: Campana = Campana::nueva();

/// **El numero de la identidad en este proceso**: sube con cada
/// [`Identidad::guardar`]. Quien la tiene leida no la relee mientras no
/// cambie (los hilos de la sincronizacion la miraban cada medio segundo).
pub fn version() -> u64 {
    CAMPANA.version()
}

/// Que avise a `f` cada vez que se guarde una identidad (corre en el hilo
/// que guarda: corta). Devuelve el numero para [`dejar_de_oir`].
pub fn al_cambiar(f: impl Fn() + Send + 'static) -> u64 {
    CAMPANA.oir(f)
}

/// Ya no avisa a quien se apunto con [`al_cambiar`].
pub fn dejar_de_oir(id: u64) {
    CAMPANA.dejar(id)
}

/// Espera hasta que cambie la [`version`] (ya no es `desde`) o pase `tope`.
/// Devuelve la de ahora.
pub fn esperar_cambio(desde: u64, tope: std::time::Duration) -> u64 {
    CAMPANA.esperar(desde, tope)
}

/// La fecha y el tamano del fichero: lo que escribe otro programa (el
/// plugin, una copia a mano) no toca la [`version`], pero si esto.
type Sello = (Option<SystemTime>, u64);

fn sello(raiz: &Path) -> Option<Sello> {
    std::fs::metadata(ruta(raiz))
        .ok()
        .map(|m| (m.modified().ok(), m.len()))
}

/// **La identidad de una raiz, leida solo cuando cambia**: por la
/// [`version`] del proceso o por la fecha y el tamano del fichero (lo de
/// otro programa). Mirar si cambio cuesta un `stat`; leer y entender el
/// JSON, mucho mas.
pub struct Leida {
    raiz: PathBuf,
    nombre: String,
    vista: Option<(u64, Option<Sello>)>,
    valor: Option<Identidad>,
}

impl Leida {
    /// Sin leer aun: la primera [`Leida::al_dia`] lee.
    pub fn nueva(raiz: &Path, nombre_por_omision: &str) -> Leida {
        Leida {
            raiz: raiz.to_path_buf(),
            nombre: nombre_por_omision.to_string(),
            vista: None,
            valor: None,
        }
    }

    /// Si cambio desde la ultima lectura (o no se leyo nunca).
    pub fn cambio(&self) -> bool {
        self.vista
            .is_none_or(|(v, s)| v != version() || s != sello(&self.raiz))
    }

    /// La identidad de ahora, releida solo si [`Leida::cambio`]. `None` si
    /// no se pudo leer ni crear (el disco no deja). El `bool` dice si se
    /// releyo.
    pub fn al_dia(&mut self) -> (Option<&Identidad>, bool) {
        if !self.cambio() {
            return (self.valor.as_ref(), false);
        }
        // El numero ANTES de leer: si alguien guarda mientras, la proxima
        // vez se relee.
        let v = version();
        // (Si la crea, la guarda y sube el numero: se relee una vez mas.)
        self.valor = Identidad::leer_o_crear(&self.raiz, &self.nombre).ok();
        self.vista = Some((v, sello(&self.raiz)));
        (self.valor.as_ref(), true)
    }
}

/// Un UUID v4 en texto, como `UUID.randomUUID()` de Java. La entropia es la
/// de `codigos::nuevo` (claves aleatorias del proceso, hora y contador),
/// pasada por SHA-256.
fn uuid_v4() -> String {
    let a = codigos::sha256(codigos::nuevo().as_bytes());
    let b = codigos::sha256(codigos::nuevo().as_bytes());
    let mut bytes = [0u8; 16];
    bytes[..8].copy_from_slice(&a[..8]);
    bytes[8..].copy_from_slice(&b[..8]);
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let h: String = bytes.iter().map(|x| format!("{x:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &h[0..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..32]
    )
}

impl Identidad {
    /// Lee la identidad de `raiz`, o la crea y la guarda si no hay (o si el
    /// fichero no se entiende: sin identidad no se puede sellar nada).
    pub fn leer_o_crear(raiz: &Path, nombre_por_omision: &str) -> std::io::Result<Identidad> {
        let fichero = ruta(raiz);
        if let Some(i) = std::fs::read_to_string(&fichero)
            .ok()
            .and_then(|t| serde_json::from_str::<Identidad>(&t).ok())
            .filter(|i| !i.yo.id.is_empty())
        {
            return Ok(i.con_tipo_pc(raiz));
        }
        let nueva = Identidad {
            yo: Aparato {
                id: uuid_v4(),
                nombre: nombre_por_omision.to_string(),
                tipo: Some(TIPO_PC.into()),
                ..Default::default()
            },
            ..Default::default()
        };
        nueva.guardar(raiz)?;
        Ok(nueva)
    }

    /// **El tipo de este equipo en su ficha** (dic-2026, Android
    /// `Disco.ponerTipo`): `"pc"`, en `yo` y en su ficha de miembro; viaja
    /// con ella en el proximo saludo. Se guarda una vez (si no se puede, se
    /// sigue: solo se ensena en la lista de los otros aparatos).
    fn con_tipo_pc(mut self, raiz: &Path) -> Identidad {
        if self.yo.tipo.is_some() {
            return self;
        }
        self.yo.tipo = Some(TIPO_PC.into());
        let yo = self.yo.id.clone();
        for m in self.miembros.iter_mut().filter(|m| m.id == yo) {
            m.tipo = Some(TIPO_PC.into());
        }
        let _ = self.guardar(raiz);
        self
    }

    /// Temporal y renombrado, como Android: un corte a mitad no deja un
    /// fichero a medias que haria cambiar de identidad al arrancar.
    pub fn guardar(&self, raiz: &Path) -> std::io::Result<()> {
        let fichero = ruta(raiz);
        let carpeta = fichero.parent().unwrap_or(raiz);
        std::fs::create_dir_all(carpeta)?;
        let tmp = carpeta.join("identidad.json.tmp");
        let texto = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(&tmp, texto)?;
        std::fs::rename(&tmp, &fichero)?;
        CAMPANA.tocar();
        Ok(())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn carpeta(etiqueta: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "pixpin-identidad-{etiqueta}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn la_identidad_se_crea_una_vez_y_despues_se_lee_la_misma() {
        let raiz = carpeta("una-vez");
        let a = Identidad::leer_o_crear(&raiz, "MAXBOOK").unwrap();
        let b = Identidad::leer_o_crear(&raiz, "OTRO NOMBRE").unwrap();
        assert_eq!(a, b, "arrancar otra vez no cambia de identidad");
        assert_eq!(a.yo.nombre, "MAXBOOK");
        assert_eq!(a.yo.codigo().len(), 4);
        assert!(ruta(&raiz).exists());
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn lee_la_identidad_que_escribe_android_y_da_su_mismo_codigo() {
        let raiz = carpeta("android");
        std::fs::create_dir_all(raiz.join("sincro")).unwrap();
        std::fs::write(
            ruta(&raiz),
            r#"{"yo":{"id":"aparato-demo","nombre":"Max phone","letra":"a","desde":5},"codigo":"K7Q2ABCDEF","miembros":[{"id":"x","nombre":"Tablet"}],"futuro":true}"#,
        )
        .unwrap();
        let i = Identidad::leer_o_crear(&raiz, "no se usa").unwrap();
        assert_eq!(i.yo.codigo(), "9FMQ", "el mismo codigo que en el telefono");
        assert_eq!(i.miembros.len(), 1);
        // Guardar no pierde lo que no se entiende.
        i.guardar(&raiz).unwrap();
        let texto = std::fs::read_to_string(ruta(&raiz)).unwrap();
        assert!(texto.contains("futuro"));
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn guardar_sube_la_version_y_avisa() {
        let raiz = carpeta("version");
        let i = Identidad::leer_o_crear(&raiz, "PC").unwrap();
        let antes = version();
        let (tx, rx) = std::sync::mpsc::channel();
        let oido = al_cambiar(move || {
            let _ = tx.send(());
        });
        i.guardar(&raiz).unwrap();
        assert!(version() > antes);
        assert!(rx.try_recv().is_ok(), "avisa al guardar");
        dejar_de_oir(oido);
        // Caso negativo: leer no la toca.
        let v = version();
        let _ = Identidad::leer_o_crear(&raiz, "PC").unwrap();
        assert_eq!(version(), v);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn la_leida_solo_relee_cuando_cambia() {
        let raiz = carpeta("leida");
        let mut l = Leida::nueva(&raiz, "PC");
        let (id, releida) = l.al_dia();
        assert!(releida, "la primera vez lee (y la crea)");
        let yo = id.unwrap().yo.id.clone();
        // Crearla la guardo (y subio el numero): una vez mas y se asienta.
        let _ = l.al_dia();
        // Caso negativo: sin cambios, no relee (si otra prueba a la par no
        // guardo otra identidad, que tambien sube el numero del proceso).
        let v = version();
        let (id, releida) = l.al_dia();
        assert!(!releida || version() != v);
        assert_eq!(id.unwrap().yo.id, yo);
        // Guardada en este proceso: relee y ve lo nuevo.
        let mut nueva = Identidad::leer_o_crear(&raiz, "PC").unwrap();
        nueva.codigo = Some("ABCD2345".into());
        nueva.guardar(&raiz).unwrap();
        let (id, releida) = l.al_dia();
        assert!(releida);
        assert_eq!(id.unwrap().codigo.as_deref(), Some("ABCD2345"));
        // Escrita por otro programa (sin tocar la version): el sello cambia.
        let mut otra = nueva.clone();
        otra.codigo = Some("OTRO-CODIGO-MAS-LARGO".into());
        std::fs::write(ruta(&raiz), serde_json::to_string(&otra).unwrap()).unwrap();
        assert!(l.cambio());
        let (id, _) = l.al_dia();
        assert_eq!(id.unwrap().codigo.as_deref(), Some("OTRO-CODIGO-MAS-LARGO"));
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn el_id_nuevo_es_un_uuid_v4_valido() {
        let u = uuid_v4();
        assert_eq!(u.len(), 36);
        assert_eq!(&u[14..15], "4");
        assert!(matches!(&u[19..20], "8" | "9" | "a" | "b"), "{u}");
        // Caso negativo: dos seguidos no se repiten.
        assert_ne!(uuid_v4(), uuid_v4());
    }
}
