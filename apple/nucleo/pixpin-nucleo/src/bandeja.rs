//! **La bandeja temporal** (Windows 0.25.21, `apps/pindesk/src/bandeja_temporal`):
//! un estante de todo PinDesk donde se guarda lo que se quiere tener a mano
//! para jalarlo a otro sitio. Entra solo (cada captura), soltandolo encima
//! (ficheros, imagenes, textos) y sale arrastrandolo a cualquier app. Lo
//! puro (historial, limites con limpieza, orden, `bandeja.json`) es de
//! `pindesk_bandeja`; la carpeta es `<datos>/bandeja`, la misma que en
//! Windows.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use pindesk_bandeja::{Almacen, Limites, Origen, Tipo};

use crate::{ErrorNucleo, Nucleo};

/// La bandeja abierta (la primera vez se lee, se barre y se limpia).
static ALMACEN: Mutex<Option<Almacen>> = Mutex::new(None);

fn ahora() -> u64 {
    crate::ahora_ms().max(0) as u64
}

fn con<T>(raiz: &Path, f: impl FnOnce(&mut Almacen) -> T) -> T {
    let carpeta = raiz.join("bandeja");
    let mut g = ALMACEN.lock().unwrap_or_else(|e| e.into_inner());
    if g.as_ref().is_none_or(|a| a.carpeta() != carpeta) {
        let mut a = Almacen::abrir(&carpeta);
        if a.barrer() + a.limpiar(ahora(), &Limites::default()) > 0 {
            let _ = a.guardar();
        }
        *g = Some(a);
    }
    f(g.as_mut().expect("abierta"))
}

fn origen(clave: &str) -> Origen {
    match clave {
        "captura" => Origen::Captura,
        "exportado" => Origen::Exportado,
        "marco" => Origen::Marco,
        "archivo" => Origen::Archivo,
        "copiado" => Origen::Copiado,
        _ => Origen::Soltado,
    }
}

/// Un elemento de la bandeja, tal como se ensena.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ElementoBandeja {
    pub id: u64,
    pub nombre: String,
    /// "soltado", "captura", "exportado", "marco" o "archivo" (el texto,
    /// `btemp-origen-<origen>`).
    pub origen: String,
    /// Donde esta: su copia o, si es un enlace, el original.
    pub ruta: String,
    pub enlace: bool,
    pub creado_ms: u64,
    pub usado_ms: u64,
    pub bytes: u64,
    pub fijado: bool,
    /// "imagen", "pdf", "texto", "carpeta", "grupo" u "otro".
    pub tipo: String,
    /// Las primeras palabras de un texto copiado (la fila las ensena).
    pub extracto: Option<String>,
    /// Lo que se suelta o se copia: las piezas de un grupo (una tanda de
    /// capturas) o, si no, solo `ruta`.
    pub rutas: Vec<String>,
}

/// Lo que devuelve guardar algo copiado: su id y si es nuevo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct BandejaGuardado {
    pub id: u64,
    pub nuevo: bool,
}

/// **El circulo de un chat sin foto** (Windows 0.25.22,
/// `pindesk_ui::foto_del_chat`): sus iniciales y su color `0xRRGGBB`.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AvatarDelChat {
    pub iniciales: String,
    pub color: u32,
}

/// Las iniciales y el color del circulo de un chat (el color sale de su
/// codigo, igual en Windows, Android y el Mac).
#[uniffi::export]
pub fn avatar_del_chat(nombre: String, codigo: String) -> AvatarDelChat {
    AvatarDelChat {
        iniciales: pindesk_ui::foto_del_chat::iniciales_del_chat(&nombre),
        color: pindesk_ui::foto_del_chat::color_del_chat(&codigo),
    }
}

#[uniffi::export]
impl Nucleo {
    /// **Lo que hay en la bandeja**, en el orden en que se ve (lo fijado y
    /// lo ultimo guardado arriba). Lo que ya no esta en el disco no sale.
    pub fn bandeja(&self) -> Vec<ElementoBandeja> {
        con(self.ruta(), |a| {
            a.historial
                .en_orden()
                .into_iter()
                .filter(|e| a.existe(e))
                .map(|e| ElementoBandeja {
                    ruta: a.ruta(&e).to_string_lossy().into_owned(),
                    rutas: a.rutas(&e).iter().map(|r| r.to_string_lossy().into_owned()).collect(),
                    extracto: e.extracto.clone(),
                    tipo: match e.tipo() {
                        Tipo::Imagen => "imagen",
                        Tipo::Pdf => "pdf",
                        Tipo::Texto => "texto",
                        Tipo::Carpeta => "carpeta",
                        Tipo::Grupo => "grupo",
                        Tipo::Otro => "otro",
                    }
                    .into(),
                    origen: e.origen.clave().into(),
                    id: e.id,
                    nombre: e.nombre,
                    enlace: e.enlace,
                    creado_ms: e.creado_ms,
                    usado_ms: e.usado_ms,
                    bytes: e.bytes,
                    fijado: e.fijado,
                })
                .collect()
        })
    }

    /// **Guarda un fichero o una carpeta** (lo muy grande y las carpetas,
    /// como enlace). Si ya estaba, lo sube arriba. Devuelve su id.
    pub fn bandeja_guardar_fichero(&self, ruta: String, origen: String) -> Result<u64, ErrorNucleo> {
        let l = Limites::default();
        con(self.ruta(), |a| {
            let id = a.anadir_fichero(&PathBuf::from(&ruta), self::origen(&origen), ahora(), &l)?;
            a.limpiar(ahora(), &l);
            a.guardar()?;
            Ok(id)
        })
    }

    /// **Guarda unos bytes** como el fichero `nombre` (una captura, un
    /// texto soltado). Devuelve su id.
    pub fn bandeja_guardar_bytes(
        &self,
        nombre: String,
        datos: Vec<u8>,
        origen: String,
    ) -> Result<u64, ErrorNucleo> {
        con(self.ruta(), |a| {
            let id = a.anadir_bytes(&nombre, &datos, self::origen(&origen), ahora())?;
            a.limpiar(ahora(), &Limites::default());
            a.guardar()?;
            Ok(id)
        })
    }

    /// **Guarda un texto copiado** (el vigia del portapapeles, Windows
    /// 0.25.22): con su extracto y sin repetirlo (lo mismo otra vez solo
    /// sube). Devuelve su id y si es nuevo.
    pub fn bandeja_guardar_texto(&self, texto: String, origen: String) -> Result<BandejaGuardado, ErrorNucleo> {
        let nombre = format!("Texto {}.txt", crate::ahora_ms());
        con(self.ruta(), |a| {
            let (id, nuevo) = a.anadir_texto(&nombre, &texto, self::origen(&origen), ahora())?;
            a.limpiar(ahora(), &Limites::default());
            a.guardar()?;
            Ok(BandejaGuardado { id, nuevo })
        })
    }

    /// **Guarda una imagen copiada** (PNG) sin repetirla: la misma otra vez
    /// solo sube arriba.
    pub fn bandeja_guardar_imagen_copiada(&self, png: Vec<u8>, origen: String) -> Result<BandejaGuardado, ErrorNucleo> {
        let nombre = format!("Imagen {}.png", crate::ahora_ms());
        let h = pindesk_bandeja::modelo::huella(&png);
        con(self.ruta(), |a| {
            let (id, nuevo) = a.anadir_unico(&nombre, &png, h, self::origen(&origen), ahora())?;
            a.limpiar(ahora(), &Limites::default());
            a.guardar()?;
            Ok(BandejaGuardado { id, nuevo })
        })
    }

    /// **Limpiar** (el boton de la bandeja): lo pasado de los limites y las
    /// copias que ya no estan. Devuelve cuantos se fueron.
    pub fn bandeja_limpiar(&self) -> Result<u32, ErrorNucleo> {
        con(self.ruta(), |a| {
            let n = a.limpiar(ahora(), &Limites::default());
            a.guardar()?;
            Ok(n as u32)
        })
    }

    /// Quita una pieza de un grupo (sacar una sola captura de la tanda).
    pub fn bandeja_quitar_pieza(&self, id: u64, pieza: u32) -> Result<bool, ErrorNucleo> {
        con(self.ruta(), |a| {
            let si = a.quitar_pieza(id, pieza as usize);
            a.guardar()?;
            Ok(si)
        })
    }

    /// **Un visor cambio sus marcos** (Windows 08b70ea8, la seccion
    /// «Marcos»): con alguno, el documento sube el primero en
    /// `bandeja/marcos.txt`; sin ninguno, se va. Los marcos no se copian:
    /// siguen junto a su documento.
    pub fn bandeja_apuntar_marcos(&self, documento: String, con_marcos: bool) -> Result<(), ErrorNucleo> {
        let f = self.ruta().join("bandeja").join("marcos.txt");
        let mut i = pindesk_bandeja::marcos::Indice::de_texto(&std::fs::read_to_string(&f).unwrap_or_default());
        if i.apuntar(Path::new(&documento), con_marcos) {
            if let Some(d) = f.parent() {
                std::fs::create_dir_all(d)?;
            }
            std::fs::write(&f, i.a_texto())?;
        }
        Ok(())
    }

    /// Los documentos con marcos que siguen en el disco, el ultimo tocado
    /// primero.
    pub fn bandeja_documentos_con_marcos(&self) -> Vec<String> {
        let f = self.ruta().join("bandeja").join("marcos.txt");
        pindesk_bandeja::marcos::Indice::de_texto(&std::fs::read_to_string(f).unwrap_or_default())
            .documentos
            .into_iter()
            .filter(|d| d.exists())
            .map(|d| d.to_string_lossy().into_owned())
            .collect()
    }

    /// Quita un elemento (de un enlace, el original no se toca).
    pub fn bandeja_quitar(&self, id: u64) -> Result<bool, ErrorNucleo> {
        con(self.ruta(), |a| {
            let si = a.quitar(id);
            a.guardar()?;
            Ok(si)
        })
    }

    /// Fija (no se va al limpiar ni al vaciar) o suelta un elemento.
    pub fn bandeja_fijar(&self, id: u64, si: bool) -> Result<bool, ErrorNucleo> {
        con(self.ruta(), |a| {
            let hecho = a.fijar(id, si);
            a.guardar()?;
            Ok(hecho)
        })
    }

    /// Vacia el historial: se va lo que no esta fijado. Devuelve cuantos.
    pub fn bandeja_vaciar(&self) -> Result<u32, ErrorNucleo> {
        con(self.ruta(), |a| {
            let n = a.vaciar();
            a.guardar()?;
            Ok(n as u32)
        })
    }

    /// La carpeta de la bandeja (para «Abrir la carpeta de la bandeja»).
    pub fn bandeja_carpeta(&self) -> String {
        self.ruta().join("bandeja").to_string_lossy().into_owned()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn guardar_fijar_quitar_y_vaciar() {
        let raiz = std::env::temp_dir().join(format!("pixpin-bandeja-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        std::fs::create_dir_all(&raiz).unwrap();
        let n = Nucleo::abrir(raiz.to_string_lossy().into_owned(), "Mac de prueba".into()).unwrap();
        let suelto = raiz.join("plano.txt");
        std::fs::write(&suelto, "hola").unwrap();
        let a = n.bandeja_guardar_fichero(suelto.to_string_lossy().into_owned(), "soltado".into()).unwrap();
        // Otra vez el mismo: no se duplica.
        assert_eq!(
            n.bandeja_guardar_fichero(suelto.to_string_lossy().into_owned(), "soltado".into()).unwrap(),
            a
        );
        let b = n.bandeja_guardar_bytes("captura.png".into(), vec![1, 2, 3], "captura".into()).unwrap();
        let v = n.bandeja();
        assert_eq!(v.len(), 2);
        let cap = v.iter().find(|e| e.id == b).unwrap();
        assert_eq!((cap.origen.as_str(), cap.tipo.as_str(), cap.bytes), ("captura", "imagen", 3));
        assert!(std::path::Path::new(&cap.ruta).exists());
        assert!(n.bandeja_fijar(a, true).unwrap());
        assert_eq!(n.bandeja_vaciar().unwrap(), 1);
        assert_eq!(n.bandeja().len(), 1);
        assert!(n.bandeja_quitar(a).unwrap());
        assert!(n.bandeja().is_empty());
        // Lo copiado: el mismo texto dos veces es un solo elemento.
        let t = n.bandeja_guardar_texto("hola mundo".into(), "copiado".into()).unwrap();
        assert!(t.nuevo);
        let t2 = n.bandeja_guardar_texto("hola mundo".into(), "copiado".into()).unwrap();
        assert_eq!((t2.id, t2.nuevo), (t.id, false));
        let v = n.bandeja();
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].extracto.as_deref(), Some("hola mundo"));
        assert_eq!(v[0].rutas, vec![v[0].ruta.clone()]);
        let i = n.bandeja_guardar_imagen_copiada(vec![9, 9], "copiado".into()).unwrap();
        assert!(!n.bandeja_guardar_imagen_copiada(vec![9, 9], "copiado".into()).unwrap().nuevo);
        assert_eq!(n.bandeja().len(), 2);
        assert!(n.bandeja_quitar(i.id).unwrap());
        // La seccion «Marcos»: solo lo que sigue en el disco.
        let doc = raiz.join("plano.pdf");
        std::fs::write(&doc, "x").unwrap();
        let d = doc.to_string_lossy().into_owned();
        n.bandeja_apuntar_marcos(d.clone(), true).unwrap();
        n.bandeja_apuntar_marcos(raiz.join("no-esta.pdf").to_string_lossy().into_owned(), true).unwrap();
        assert_eq!(n.bandeja_documentos_con_marcos(), vec![d.clone()]);
        n.bandeja_apuntar_marcos(d, false).unwrap();
        assert!(n.bandeja_documentos_con_marcos().is_empty());
        let av = avatar_del_chat("Obra norte".into(), "abc".into());
        assert_eq!(av.iniciales, "ON");
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
