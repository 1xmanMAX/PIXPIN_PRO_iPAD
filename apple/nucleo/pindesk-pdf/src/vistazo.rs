//! **Un vistazo al PDF sin esperar a Windows** (22-nov-2026): cuantas hojas
//! tiene, lo que mide cada una, el texto y los enlaces de una hoja y los
//! marcadores de su indice, leyendo solo lo que hace falta del fichero.
//!
//! # Por que
//!
//! Abrir un PDF grande en el lector tardaba porque, antes de pintar la
//! primera hoja, se le preguntaba a `Windows.Data.Pdf` la medida de **todas**
//! (`Documento::medidas`: un `GetPage` + `Size` por hoja, en el unico hilo
//! que tambien dibuja). Con las 5364 hojas del manual de Intel eso es mucho
//! antes del primer pixel. Aqui las medidas salen del propio PDF con el
//! analizador de `union`: el indice (tabla clasica o flujo, con flujos de
//! objetos) y **un solo recorrido del arbol de hojas** que lleva lo heredado
//! (`MediaBox`, `CropBox`, `Rotate`) bajando, en vez de subir por `/Parent`
//! hoja por hoja. Va en otro hilo, a la vez que Windows abre el documento.
//!
//! # Sin leer el fichero entero
//!
//! [`Mapa`] proyecta el fichero en memoria (`MapViewOfFile`) cuando esta en
//! un disco del equipo: el sistema solo lee de disco las paginas que se
//! tocan (el final con el indice y los objetos de las hojas), no los
//! cientos de megas de fotos que pueda llevar. En una unidad de red o
//! extraible, o fuera de Windows, se lee entero como antes: una proyeccion
//! sobre un fichero que desaparece a medias tumba el proceso.
//!
//! # Las medidas, como las da Windows
//!
//! En **DIP** (1/96 de pulgada), que es lo que devuelve `PdfPage.Size`: los
//! puntos del PDF por 96/72. Lo que se ve es la `/CropBox` cortada con la
//! `/MediaBox` ([`crate::texto::caja_visible`]) y, con `/Rotate 90` o `270`,
//! ancho y alto cambiados. Lo que no se sabe decir igual que Windows (una
//! hoja sin `MediaBox`, un `/UserUnit`, un giro que no es de 90 en 90, un
//! arbol roto o un `/Count` que no cuadra) deja el vistazo **incompleto**:
//! [`Vistazo::medidas_completas`] da `None` y quien llama le pregunta a
//! Windows, que es la verdad. Un PDF cifrado sin su copia en claro suele
//! caer ahi tambien (sus flujos de objetos no se pueden leer).

use crate::union::{Archivo, Valor, en, entero};
use std::path::Path;

/// DIP por punto del PDF.
const DIP_POR_PUNTO: f32 = 96.0 / 72.0;

/// Nodos del arbol de hojas que se recorren como mucho: mas es un fichero
/// roto que se referencia sin fin.
const MAX_NODOS: usize = 2_000_000;

/// Por debajo de esto el fichero se lee entero: proyectarlo no ahorra nada.
#[cfg(windows)]
const BYTES_PARA_PROYECTAR: u64 = 4 << 20;

/// Una hoja: su numero de objeto y, si se sabe decir como Windows, su medida
/// en DIP.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Hoja {
    numero: u32,
    medida: Option<(f32, f32)>,
}

/// **El PDF leido lo justo**: el indice y la lista de las hojas con sus
/// medidas. Lo demas (el texto de una hoja, sus enlaces, los marcadores) se
/// lee al pedirlo, sin volver a leer el indice ni recorrer el arbol.
pub struct Vistazo<'a> {
    archivo: Archivo<'a>,
    hojas: Vec<Hoja>,
    /// Los numeros de objeto de las hojas, en orden (lo que piden el texto y
    /// los enlaces).
    numeros: Vec<u32>,
    completo: bool,
}

/// Lo que una hoja hereda de los nodos de encima, sin resolver todavia.
#[derive(Clone, Default)]
struct Heredado {
    papel: Option<Valor>,
    recorte: Option<Valor>,
    giro: Option<Valor>,
    unidad: Option<Valor>,
}

impl Heredado {
    fn con(&self, d: &crate::union::Dicc) -> Heredado {
        let mut h = self.clone();
        for (clave, sitio) in [
            (&b"MediaBox"[..], &mut h.papel),
            (b"CropBox", &mut h.recorte),
            (b"Rotate", &mut h.giro),
            (b"UserUnit", &mut h.unidad),
        ] {
            if let Some(v) = en(d, clave) {
                *sitio = Some(v.clone());
            }
        }
        h
    }
}

impl<'a> Vistazo<'a> {
    /// Lee el indice de `bytes` y recorre su arbol de hojas una vez. `None`
    /// si no es un PDF que se entienda o no tiene ninguna hoja.
    pub fn de_bytes(bytes: &'a [u8]) -> Option<Vistazo<'a>> {
        let archivo = Archivo::leer(bytes)?;
        let (hojas, completo) = recorrer(&archivo);
        if hojas.is_empty() {
            return None;
        }
        let numeros = hojas.iter().map(|h| h.numero).collect();
        Some(Vistazo {
            archivo,
            hojas,
            numeros,
            completo,
        })
    }

    /// Cuantas hojas tiene.
    pub fn paginas(&self) -> usize {
        self.hojas.len()
    }

    /// Si el PDF esta cifrado (y esto no es su copia en claro).
    pub fn cifrado(&self) -> bool {
        self.archivo.cifrado()
    }

    /// Lo que mide cada hoja en DIP, como `Documento::medidas`: `(0, 0)` la
    /// que no se sabe.
    pub fn medidas(&self) -> Vec<(f32, f32)> {
        self.hojas
            .iter()
            .map(|h| h.medida.unwrap_or((0.0, 0.0)))
            .collect()
    }

    /// Las medidas solo si se saben **todas** igual que las diria Windows;
    /// si no, `None` y se le pregunta a el.
    pub fn medidas_completas(&self) -> Option<Vec<(f32, f32)>> {
        self.completo.then(|| self.medidas())
    }

    /// El texto de la hoja `i` (desde 0) con donde cae cada letra, y sus
    /// enlaces: lo mismo que [`crate::texto::hoja_con_enlaces`], sin leer
    /// otra vez el indice.
    pub fn hoja_con_enlaces(
        &self,
        i: usize,
    ) -> Result<(crate::texto::PaginaDeTexto, Vec<crate::enlaces::Enlace>), crate::texto::SinTexto>
    {
        crate::texto::hoja_con_enlaces_en(&self.archivo, &self.numeros, i)
    }

    /// Los marcadores del indice del PDF: lo mismo que
    /// [`crate::con_anotaciones::marcadores_del_indice`].
    pub fn marcadores(&self, tope: usize) -> Vec<crate::con_anotaciones::Marcador> {
        crate::con_anotaciones::marcadores_del_indice_en(&self.archivo, Some(&self.numeros), tope)
    }
}

/// **El arbol de hojas en una pasada**, en el mismo orden que
/// `Archivo::paginas` (un nodo con `/Kids` es de paso; sin ellos, una hoja),
/// con lo heredado bajando. Devuelve las hojas y si todo cuadra.
fn recorrer(archivo: &Archivo) -> (Vec<Hoja>, bool) {
    let mut hojas = Vec::new();
    let Some(raiz) = archivo.raiz() else {
        return (hojas, false);
    };
    let Some(Valor::Ref(n, _)) = en(&raiz, b"Pages") else {
        return (hojas, false);
    };
    let mut completo = true;
    let mut cuenta_de_la_raiz = None;
    let mut pila = vec![(*n, Heredado::default())];
    let mut vistos = std::collections::HashSet::new();
    while let Some((n, heredado)) = pila.pop() {
        if !vistos.insert(n) || vistos.len() > MAX_NODOS {
            // Un nodo repetido es un arbol roto: Windows puede contarlo de
            // otra manera.
            completo = false;
            continue;
        }
        let Some(d) = archivo.dicc_de(Some(&Valor::Ref(n, 0))) else {
            completo = false;
            continue;
        };
        if cuenta_de_la_raiz.is_none() {
            cuenta_de_la_raiz = Some(entero(archivo.resolver(en(&d, b"Count")).as_ref()));
        }
        let heredado = heredado.con(&d);
        match archivo.resolver(en(&d, b"Kids")) {
            Some(Valor::Lista(hijos)) => {
                for h in hijos.iter().rev() {
                    match h {
                        Valor::Ref(k, _) => pila.push((*k, heredado.clone())),
                        _ => completo = false,
                    }
                }
            }
            _ => {
                let medida = medida_de(archivo, &heredado);
                completo &= medida.is_some();
                hojas.push(Hoja { numero: n, medida });
            }
        }
    }
    if cuenta_de_la_raiz.flatten() != Some(hojas.len() as i64) {
        completo = false;
    }
    (hojas, completo)
}

/// Lo que mide una hoja en DIP, como `PdfPage.Size`; `None` si no se sabe
/// decir igual que Windows.
fn medida_de(archivo: &Archivo, h: &Heredado) -> Option<(f32, f32)> {
    let caja = |v: &Option<Valor>| crate::texto::caja_de(archivo.resolver(v.as_ref()));
    let papel = caja(&h.papel)?;
    let visible = crate::texto::caja_visible(caja(&h.recorte), Some(papel));
    if let Some(u) = archivo.resolver(h.unidad.as_ref()) {
        let u = crate::texto::numero_de(&u)?;
        if (u - 1.0).abs() > 1e-3 {
            return None;
        }
    }
    let giro = match archivo.resolver(h.giro.as_ref()) {
        None => 0,
        Some(g) => {
            let g = crate::texto::numero_de(&g)?;
            if g.fract() != 0.0 {
                return None;
            }
            ((g as i64 % 360) + 360) % 360
        }
    };
    let (w, h) = (
        (visible[2] - visible[0]) * DIP_POR_PUNTO,
        (visible[3] - visible[1]) * DIP_POR_PUNTO,
    );
    if !(w > 0.0 && h > 0.0 && w.is_finite() && h.is_finite()) {
        return None;
    }
    match giro {
        0 | 180 => Some((w, h)),
        90 | 270 => Some((h, w)),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// El fichero en memoria

/// **Los bytes de un fichero**, proyectados en memoria si se puede (ver la
/// cabecera del modulo) o leidos enteros si no.
///
/// Se tiene abierto lo justo: mientras viva, Windows no deja recortar ni
/// sustituir el fichero, asi que quien lo usa lo suelta en cuanto acaba.
pub struct Mapa {
    datos: Datos,
}

enum Datos {
    Leidos(Vec<u8>),
    #[cfg(windows)]
    Proyectados(proyeccion::Vista),
}

impl Mapa {
    /// Abre `ruta` (la que hay que leer de verdad: con contrasena, su copia
    /// en claro, ver `pindesk_conclave::archivos::legible`).
    pub fn abrir(ruta: &Path) -> std::io::Result<Mapa> {
        #[cfg(windows)]
        {
            let fichero = std::fs::File::open(ruta)?;
            let largo = fichero.metadata()?.len();
            if largo >= BYTES_PARA_PROYECTAR
                && usize::try_from(largo).is_ok()
                && proyeccion::en_disco_del_equipo(ruta)
                && let Some(v) = proyeccion::Vista::nueva(&fichero, largo as usize)
            {
                return Ok(Mapa {
                    datos: Datos::Proyectados(v),
                });
            }
        }
        Ok(Mapa {
            datos: Datos::Leidos(std::fs::read(ruta)?),
        })
    }

    /// Si se proyecto (y no se leyo entero).
    pub fn proyectado(&self) -> bool {
        !matches!(self.datos, Datos::Leidos(_))
    }

    pub fn bytes(&self) -> &[u8] {
        match &self.datos {
            Datos::Leidos(v) => v,
            #[cfg(windows)]
            Datos::Proyectados(v) => v.bytes(),
        }
    }
}

/// **Las medidas de todas las hojas de `ruta`, sin Windows.Data.Pdf**: lo
/// que pide el lector para colocar las hojas antes de que Windows acabe de
/// abrir el documento. `None` si no se saben todas igual que las diria el
/// (ver [`Vistazo::medidas_completas`]).
///
/// Primero, el lector propio (`crate::rapido`, Android `f5ab4412`), que
/// tambien entiende un indice roto o cifrado con la contrasena vacia; lo que
/// no sabe decir igual que Windows, el vistazo.
pub fn medidas_de_fichero(ruta: &Path) -> Option<Vec<(f32, f32)>> {
    if let Some(m) = crate::rapido::medidas(ruta) {
        return Some(m);
    }
    let mapa = Mapa::abrir(&pindesk_conclave::archivos::legible(ruta)).ok()?;
    Vistazo::de_bytes(mapa.bytes())?.medidas_completas()
}

/// **Si `ruta` se puede proyectar en memoria** (y no leer entera): en
/// Windows, solo en un disco del equipo (ver la cabecera del modulo).
pub fn se_puede_proyectar(ruta: &Path) -> bool {
    #[cfg(windows)]
    {
        proyeccion::en_disco_del_equipo(ruta)
    }
    #[cfg(not(windows))]
    {
        let _ = ruta;
        false
    }
}

#[cfg(windows)]
mod proyeccion {
    use std::os::windows::io::AsRawHandle;
    use std::path::Path;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetVolumePathNameW};
    use windows::Win32::System::Memory::{
        CreateFileMappingW, FILE_MAP_READ, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile,
        PAGE_READONLY, UnmapViewOfFile,
    };
    use windows::core::{HSTRING, PCWSTR};

    /// `DRIVE_FIXED` de `GetDriveTypeW`: un disco del equipo.
    const DISCO_DEL_EQUIPO: u32 = 3;

    /// Si `ruta` esta en un disco fijo del equipo (no en red ni en una
    /// memoria USB que se pueda sacar con el fichero proyectado).
    pub(super) fn en_disco_del_equipo(ruta: &Path) -> bool {
        let mut volumen = [0u16; 512];
        // SAFETY: `volumen` es un bufer nuestro y la funcion escribe dentro
        // de su largo; la ruta va como cadena terminada en cero (`HSTRING`).
        if unsafe { GetVolumePathNameW(&HSTRING::from(ruta.as_os_str()), &mut volumen) }.is_err() {
            return false;
        }
        // SAFETY: `volumen` acaba en cero: lo escribio `GetVolumePathNameW`.
        unsafe { GetDriveTypeW(PCWSTR(volumen.as_ptr())) == DISCO_DEL_EQUIPO }
    }

    /// Una vista de solo lectura del fichero entero.
    pub(super) struct Vista {
        base: MEMORY_MAPPED_VIEW_ADDRESS,
        largo: usize,
        seccion: HANDLE,
    }

    impl Vista {
        pub(super) fn nueva(fichero: &std::fs::File, largo: usize) -> Option<Vista> {
            // SAFETY: el manejador es el de un `File` vivo durante la llamada;
            // la seccion que sale guarda su propia referencia al fichero, asi
            // que el `File` se puede cerrar despues.
            let seccion = unsafe {
                CreateFileMappingW(
                    HANDLE(fichero.as_raw_handle()),
                    None,
                    PAGE_READONLY,
                    0,
                    0,
                    PCWSTR::null(),
                )
            }
            .ok()?;
            // SAFETY: `seccion` es valida (recien creada) y se pide el
            // fichero entero en solo lectura.
            let base = unsafe { MapViewOfFile(seccion, FILE_MAP_READ, 0, 0, 0) };
            if base.Value.is_null() {
                // SAFETY: la seccion es nuestra y no se usa mas.
                let _ = unsafe { CloseHandle(seccion) };
                return None;
            }
            Some(Vista {
                base,
                largo,
                seccion,
            })
        }

        pub(super) fn bytes(&self) -> &[u8] {
            // SAFETY: `base` apunta a una vista de `largo` bytes que vive
            // hasta `Drop`, y el prestamo no sobrevive a `self`. Windows no
            // deja recortar un fichero proyectado; si otro escribe encima a
            // la vez, se leen bytes distintos, no memoria ajena, y quien lee
            // ya trata el PDF como datos de fuera (todo comprobado).
            unsafe { std::slice::from_raw_parts(self.base.Value as *const u8, self.largo) }
        }
    }

    impl Drop for Vista {
        fn drop(&mut self) {
            // SAFETY: se sueltan la vista y la seccion que creo `nueva`, una
            // vez cada una; ya no queda ningun prestamo de `bytes`.
            unsafe {
                let _ = UnmapViewOfFile(self.base);
                let _ = CloseHandle(self.seccion);
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::io::Write;

    /// Un PDF con su tabla de indice clasica bien escrita (desplazamientos
    /// de verdad), para que se lea por el indice y no reconstruyendo.
    fn pdf(objetos: &[String], extra_trailer: &str) -> Vec<u8> {
        let mut s = b"%PDF-1.4\n".to_vec();
        let mut sitios = Vec::new();
        for (i, o) in objetos.iter().enumerate() {
            sitios.push(s.len());
            s.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
        }
        let inicio = s.len();
        s.extend_from_slice(
            format!("xref\n0 {}\n0000000000 65535 f \n", objetos.len() + 1).as_bytes(),
        );
        for o in sitios {
            s.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
        }
        s.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R {extra_trailer} >>\nstartxref\n{inicio}\n%%EOF\n",
                objetos.len() + 1
            )
            .as_bytes(),
        );
        s
    }

    fn cerca((a, b): (f32, f32), (c, d): (f32, f32)) -> bool {
        (a - c).abs() < 0.01 && (b - d).abs() < 0.01
    }

    const DIP: f32 = 96.0 / 72.0;

    /// Un arbol de dos niveles: lo heredado de la raiz y del nodo de en
    /// medio, una hoja girada y una con su propio papel.
    fn arbol() -> Vec<u8> {
        pdf(
            &[
                "<< /Type /Catalog /Pages 2 0 R >>".into(),
                // 2: la raiz, con el papel A4 para todas.
                "<< /Type /Pages /Kids [3 0 R 6 0 R] /Count 4 /MediaBox [0 0 595 842] >>".into(),
                // 3: un nodo con un recorte que se sale del papel por arriba.
                "<< /Type /Pages /Parent 2 0 R /Kids [4 0 R 5 0 R] /Count 2 /CropBox [10 20 300 900] >>"
                    .into(),
                "<< /Type /Page /Parent 3 0 R >>".into(),
                "<< /Type /Page /Parent 3 0 R /Rotate 90 >>".into(),
                // 6: otro nodo con dos hojas, una con su papel y apaisada por giro negativo.
                "<< /Type /Pages /Parent 2 0 R /Kids [7 0 R 8 0 R] /Count 2 >>".into(),
                "<< /Type /Page /Parent 6 0 R /MediaBox [0 0 200 100] /Rotate -270 >>".into(),
                "<< /Type /Page /Parent 6 0 R /Rotate 9 0 R >>".into(),
                "180".into(),
            ],
            "",
        )
    }

    #[test]
    fn las_medidas_salen_en_dip_con_lo_heredado_el_recorte_y_el_giro() {
        let b = arbol();
        let v = Vistazo::de_bytes(&b).expect("se entiende");
        assert_eq!(v.paginas(), 4);
        let m = v.medidas_completas().expect("todas se saben");
        // Hoja 1: el recorte cortado con el papel (10..300 x 20..842).
        assert!(cerca(m[0], (290.0 * DIP, 822.0 * DIP)), "{:?}", m[0]);
        // Hoja 2: lo mismo, girada: ancho y alto cambiados.
        assert!(cerca(m[1], (822.0 * DIP, 290.0 * DIP)), "{:?}", m[1]);
        // Hoja 3: su papel, y -270 es lo mismo que 90.
        assert!(cerca(m[2], (100.0 * DIP, 200.0 * DIP)), "{:?}", m[2]);
        // Hoja 4: el giro por referencia (180: no cambia nada), papel de la raiz.
        assert!(cerca(m[3], (595.0 * DIP, 842.0 * DIP)), "{:?}", m[3]);
        // El orden es el mismo que el del analizador de siempre.
        let archivo = Archivo::leer(&b).unwrap();
        assert_eq!(v.numeros, archivo.paginas());
    }

    #[test]
    fn lo_que_no_se_sabe_decir_como_windows_deja_el_vistazo_incompleto() {
        // Sin papel en ningun sitio.
        let sin_papel = pdf(
            &[
                "<< /Type /Catalog /Pages 2 0 R >>".into(),
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
                "<< /Type /Page /Parent 2 0 R >>".into(),
            ],
            "",
        );
        let v = Vistazo::de_bytes(&sin_papel).unwrap();
        assert_eq!(v.paginas(), 1);
        assert_eq!(v.medidas(), vec![(0.0, 0.0)]);
        assert_eq!(v.medidas_completas(), None);
        // Un /Count que no cuadra con las hojas.
        let mal_contado = pdf(
            &[
                "<< /Type /Catalog /Pages 2 0 R >>".into(),
                "<< /Type /Pages /Kids [3 0 R] /Count 7 /MediaBox [0 0 10 10] >>".into(),
                "<< /Type /Page /Parent 2 0 R >>".into(),
            ],
            "",
        );
        assert_eq!(
            Vistazo::de_bytes(&mal_contado).unwrap().medidas_completas(),
            None
        );
        // Una hoja que no esta (el objeto 4 no existe), un giro raro y un UserUnit.
        let roto = pdf(
            &[
                "<< /Type /Catalog /Pages 2 0 R >>".into(),
                "<< /Type /Pages /Kids [3 0 R 9 0 R] /Count 2 /MediaBox [0 0 10 10] >>".into(),
                "<< /Type /Page /Parent 2 0 R >>".into(),
            ],
            "",
        );
        let v = Vistazo::de_bytes(&roto).unwrap();
        assert_eq!(v.paginas(), 1);
        assert_eq!(v.medidas_completas(), None);
        for raro in ["/Rotate 45", "/UserUnit 2", "/Rotate 90.5"] {
            let b = pdf(
                &[
                    "<< /Type /Catalog /Pages 2 0 R >>".into(),
                    "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 10 10] >>".into(),
                    format!("<< /Type /Page /Parent 2 0 R {raro} >>"),
                ],
                "",
            );
            assert_eq!(
                Vistazo::de_bytes(&b).unwrap().medidas_completas(),
                None,
                "{raro}"
            );
        }
        // Caso positivo de control: UserUnit 1 es lo normal.
        let b = pdf(
            &[
                "<< /Type /Catalog /Pages 2 0 R >>".into(),
                "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 72 72] >>".into(),
                "<< /Type /Page /Parent 2 0 R /UserUnit 1 >>".into(),
            ],
            "",
        );
        assert_eq!(
            Vistazo::de_bytes(&b).unwrap().medidas_completas(),
            Some(vec![(96.0, 96.0)])
        );
    }

    #[test]
    fn un_arbol_que_se_muerde_la_cola_acaba_y_no_cuenta_dos_veces() {
        let b = pdf(
            &[
                "<< /Type /Catalog /Pages 2 0 R >>".into(),
                "<< /Type /Pages /Kids [3 0 R 2 0 R 3 0 R] /Count 1 /MediaBox [0 0 10 10] >>"
                    .into(),
                "<< /Type /Page /Parent 2 0 R >>".into(),
            ],
            "",
        );
        let v = Vistazo::de_bytes(&b).unwrap();
        assert_eq!(v.paginas(), 1);
        assert_eq!(
            v.medidas_completas(),
            None,
            "un arbol asi no se da por bueno"
        );
    }

    #[test]
    fn lo_que_no_es_un_pdf_o_no_tiene_hojas_no_da_vistazo() {
        assert!(Vistazo::de_bytes(b"").is_none());
        assert!(Vistazo::de_bytes(b"PK\x03\x04 esto es un zip").is_none());
        let sin_hojas = pdf(
            &[
                "<< /Type /Catalog /Pages 2 0 R >>".into(),
                "<< /Type /Pages /Kids [] /Count 0 >>".into(),
            ],
            "",
        );
        assert!(Vistazo::de_bytes(&sin_hojas).is_none());
    }

    /// Un PDF 1.5 como los de Word: las hojas dentro de un flujo de objetos
    /// comprimido y el indice en un flujo. Con `cifrado`, el flujo de
    /// objetos va ilegible y el trailer dice `/Encrypt`.
    fn pdf_con_flujo_de_objetos(cifrado: bool) -> Vec<u8> {
        let dentro = [
            "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 /MediaBox [0 0 612 792] >>",
            "<< /Type /Page /Parent 2 0 R >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 792 612] >>",
        ];
        let mut cabeza = String::new();
        let mut cuerpo = String::new();
        for (k, o) in dentro.iter().enumerate() {
            cabeza.push_str(&format!("{} {} ", k + 2, cuerpo.len()));
            cuerpo.push_str(o);
            cuerpo.push(' ');
        }
        let claro = format!("{cabeza}{cuerpo}");
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        z.write_all(claro.as_bytes()).unwrap();
        let mut comprimido = z.finish().unwrap();
        if cifrado {
            comprimido.iter_mut().for_each(|b| *b ^= 0x5a);
        }
        let mut s = b"%PDF-1.5\n".to_vec();
        let o1 = s.len();
        s.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");
        let o5 = s.len();
        s.extend_from_slice(
            format!(
                "5 0 obj\n<< /Type /ObjStm /N 3 /First {} /Filter /FlateDecode /Length {} >>\nstream\n",
                cabeza.len(),
                comprimido.len()
            )
            .as_bytes(),
        );
        s.extend_from_slice(&comprimido);
        s.extend_from_slice(b"\nendstream\nendobj\n");
        let o6 = s.len();
        // Filas de 1 + 4 + 2 bytes: tipo, desplazamiento o flujo, generacion o posicion.
        let mut filas = Vec::new();
        let mut fila = |t: u8, b: u32, c: u16| {
            filas.push(t);
            filas.extend_from_slice(&b.to_be_bytes());
            filas.extend_from_slice(&c.to_be_bytes());
        };
        fila(0, 0, 65535);
        fila(1, o1 as u32, 0);
        fila(2, 5, 0);
        fila(2, 5, 1);
        fila(2, 5, 2);
        fila(1, o5 as u32, 0);
        fila(1, o6 as u32, 0);
        let encrypt = if cifrado {
            " /Encrypt << /Filter /Standard >>"
        } else {
            ""
        };
        s.extend_from_slice(
            format!(
                "6 0 obj\n<< /Type /XRef /Size 7 /W [1 4 2] /Root 1 0 R /Length {}{encrypt} >>\nstream\n",
                filas.len()
            )
            .as_bytes(),
        );
        s.extend_from_slice(&filas);
        s.extend_from_slice(format!("\nendstream\nendobj\nstartxref\n{o6}\n%%EOF\n").as_bytes());
        s
    }

    #[test]
    fn las_hojas_dentro_de_un_flujo_de_objetos_se_miden() {
        let b = pdf_con_flujo_de_objetos(false);
        let v = Vistazo::de_bytes(&b).expect("se entiende");
        assert!(!v.cifrado());
        let m = v.medidas_completas().expect("todas");
        assert_eq!(m.len(), 2);
        assert!(cerca(m[0], (612.0 * DIP, 792.0 * DIP)));
        assert!(cerca(m[1], (792.0 * DIP, 612.0 * DIP)));
    }

    #[test]
    fn un_pdf_cifrado_cuyas_hojas_no_se_leen_se_deja_a_windows() {
        // Caso negativo: las hojas estan en un flujo de objetos cifrado. No
        // se inventa nada: o no hay vistazo, o no esta completo.
        let b = pdf_con_flujo_de_objetos(true);
        assert!(
            Vistazo::de_bytes(&b)
                .and_then(|v| v.medidas_completas())
                .is_none()
        );
    }

    #[test]
    fn el_texto_los_enlaces_y_los_marcadores_son_los_de_siempre() {
        let contenido = "BT /F1 10 Tf 10 50 Td (Hola mundo) Tj ET";
        let b = pdf(
            &[
                "<< /Type /Catalog /Pages 2 0 R /Outlines 7 0 R >>".into(),
                "<< /Type /Pages /Kids [3 0 R 6 0 R] /Count 2 /MediaBox [0 0 200 100] >>".into(),
                "<< /Type /Page /Parent 2 0 R /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R /Annots [<< /Subtype /Link /Rect [0 0 50 20] /Dest [6 0 R /XYZ 0 100 0] >>] >>".into(),
                format!("<< /Length {} >>\nstream\n{contenido}\nendstream", contenido.len()),
                "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
                "<< /Type /Page /Parent 2 0 R >>".into(),
                "<< /Type /Outlines /First 8 0 R /Last 8 0 R /Count 1 >>".into(),
                "<< /Title (Segunda) /Parent 7 0 R /Dest [6 0 R /XYZ 0 50 0] >>".into(),
            ],
            "",
        );
        let v = Vistazo::de_bytes(&b).unwrap();
        let (texto, enlaces) = v.hoja_con_enlaces(0).unwrap();
        assert!(texto.texto.contains("Hola mundo"), "{:?}", texto.texto);
        assert_eq!(enlaces.len(), 1);
        assert_eq!(
            (texto.clone(), enlaces.clone()),
            crate::texto::hoja_con_enlaces(&b, 0).unwrap(),
            "lo mismo que leyendo el indice cada vez"
        );
        let m = v.marcadores(10);
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].titulo, "Segunda");
        assert_eq!(m[0].pagina, 1);
        let de_siempre = crate::con_anotaciones::marcadores_del_indice(&b, 10);
        assert_eq!(
            m.iter()
                .map(|x| (&x.titulo, x.pagina, x.alto))
                .collect::<Vec<_>>(),
            de_siempre
                .iter()
                .map(|x| (&x.titulo, x.pagina, x.alto))
                .collect::<Vec<_>>()
        );
        // Caso negativo: una hoja que no hay da vacio, no un error.
        assert_eq!(v.hoja_con_enlaces(9).unwrap().0.texto, "");
    }

    #[test]
    fn el_mapa_da_los_bytes_del_fichero_y_las_medidas_salen_de_el() {
        let dir = std::env::temp_dir().join(format!("pindesk-vistazo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let ruta = dir.join("a.pdf");
        let b = arbol();
        std::fs::write(&ruta, &b).unwrap();
        let mapa = Mapa::abrir(&ruta).unwrap();
        assert_eq!(mapa.bytes(), &b[..]);
        assert!(!mapa.proyectado(), "uno tan pequeno se lee entero");
        drop(mapa);
        assert_eq!(
            medidas_de_fichero(&ruta),
            Vistazo::de_bytes(&b).unwrap().medidas_completas()
        );
        // Caso negativo: lo que no existe ni se abre ni da medidas.
        assert!(Mapa::abrir(&dir.join("no.pdf")).is_err());
        assert_eq!(medidas_de_fichero(&dir.join("no.pdf")), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
