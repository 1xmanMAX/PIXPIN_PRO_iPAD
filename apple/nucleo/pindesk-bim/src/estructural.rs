//! **Los modelos de calculo de estructuras en el visor 3D** (Android 0.240,
//! `herramientas/pixpin-cad-android/src/estructural.rs`; el usuario,
//! ingeniero civil: «investiga los modelos de ETABS, SAP 2000 y mas, para
//! poder visualizarlos»): SAP2000 (`.s2k`, `.$2k`), ETABS (`.e2k`, `.$et`),
//! SAFE (`.f2k`, `.$sf`), CSiBridge (`.b2k`, `.$br`), STAAD.Pro (`.std`),
//! OpenSees (`.tcl`) y Robot (`.str`), con el lector propio
//! `librerias/lector-estructural`.
//!
//! El modelo se pasa a lo de siempre: un [`Modelo3d`] (el PX3D del visor, en
//! metros) con una pieza por barra, area, solido y apoyo —su clase IFC mas
//! cercana (`IfcBeam`, `IfcColumn`, `IfcSlab`, `IfcWall`, `IfcBearing`…), asi
//! el arbol del visor las filtra por tipo— y sus pisos como niveles; y, al
//! lado, los mismos JSON que un Revit ([`crate::datos`]): los datos del modelo
//! (programa, unidades, cuantos de cada cosa, avisos, la rejilla) y la ficha
//! de cada pieza (seccion, material, longitud, nudos con sus coordenadas en
//! las unidades del archivo, cargas); y las tablas del archivo (patrones,
//! casos, combinaciones, cargas, resultados) como tablas de planificacion.
//!
//! Los binarios de CSI (`.sdb`, `.edb`, `.fdb`, `.bdb` y sus copias `.sbk`,
//! `.ebk`, `.fbk`, `.bbk`) de 2013 en adelante tienen su **vista rapida**
//! (29-nov-2026, Android `00c1e6cf`): nudos, barras, areas, pisos y unidades.
//! Los que no se dibujan (los de CSI antiguos, Robot `.rtd`, CYPECAD `.c3e`
//! y `.cyp`, Tekla `.db1`) dan su [`Ficha`]: que son, lo que dicen de si y
//! como exportarlos.

use std::path::Path;

use lector_estructural as le;
use pindesk_cad::modelo3d::{Constructor3d, Modelo3d, Nivel};

use crate::AlLado;
use crate::datos::{Objeto, lista, numero, texto};

/// La extension de `ruta`, en minusculas y sin el punto.
fn extension(ruta: &Path) -> String {
    le::extension(&ruta.to_string_lossy())
}

/// Si va al visor 3D **por su nombre**, sin mirar dentro: las extensiones
/// propias de texto, los binarios y el `.std` de STAAD.Pro
/// (`ModelosEstructurales.porSuNombre` de Android).
pub fn por_su_nombre(nombre: &str) -> bool {
    let ext = le::extension(nombre);
    le::es_extension_propia(&ext) || ext == "std"
}

/// Las extensiones que no dicen que es un archivo (o no hay): se mira dentro
/// por si es un modelo (`ModelosEstructurales.DUDOSAS` de Android, 29-nov-2026):
/// un `.txt` exportado de ETABS, una copia sin extension.
const DUDOSAS: [&str; 6] = ["", "txt", "dat", "bin", "tmp", "bak"];

/// Si el archivo es un modelo estructural (por su extension o, si la comparte
/// con otros programas o no dice nada, mirando sus primeros 256 KB).
pub fn es_estructural(ruta: &Path) -> bool {
    let nombre = ruta.to_string_lossy();
    let ext = le::extension(&nombre);
    if le::es_extension_propia(&ext) {
        return true;
    }
    if !le::es_extension_compartida(&ext) && !DUDOSAS.contains(&ext.as_str()) {
        return false;
    }
    let mut cabeza = vec![0u8; 256 * 1024];
    let n = std::fs::File::open(ruta)
        .and_then(|mut f| std::io::Read::read(&mut f, &mut cabeza))
        .unwrap_or(0);
    le::parece_estructural(&cabeza[..n], &nombre)
}

/// Si es un binario de calculo por su extension: SAP2000, ETABS, SAFE y
/// CSiBridge (`.sdb`, `.edb`, `.fdb`, `.bdb` y sus copias `.sbk`, `.ebk`,
/// `.fbk`, `.bbk`), Robot (`.rtd`), CYPECAD (`.c3e`, `.cyp`) o Tekla (`.db1`).
pub fn es_binario(ruta: &Path) -> bool {
    le::binario::es_extension_binaria(&extension(ruta))
}

/// Lo que empieza el motivo de un binario que no se dibuja: su ficha
/// (`FICHA_DE_BINARIO` de Android, el mismo texto).
pub const FICHA_DE_BINARIO: &str = "PXBIN1";

/// Como es por dentro un binario, en el codigo de la ficha (`csi`,
/// `csi_antiguo`…; la app lo dice en su idioma) y en el de la libreria.
const CONTENEDORES: [(&str, le::binario::Contenedor); 9] = {
    use le::binario::Contenedor as C;
    [
        ("csi", C::CsiGzip),
        ("csi_antiguo", C::CsiSinComprimir),
        ("ole", C::Ole),
        ("zip", C::Zip),
        ("gzip", C::Gzip),
        ("sqlite", C::Sqlite),
        ("access", C::Access),
        ("comprimido", C::Comprimido),
        ("propio", C::Desconocido),
    ]
};

/// **La ficha de un binario que no se dibuja** (29-nov-2026, Android
/// `00c1e6cf`/`12f2fef1`): uno antiguo de CSI (sin comprimir), uno de Robot,
/// CYPECAD o Tekla, o uno de CSI del que no salio nada que dibujar. El
/// programa, con que version se guardo, como es por dentro y lo que se sabe
/// de el (titulo, cuantos nudos, pisos, materiales…), con los nombres en
/// espanol: la app los dice en su idioma.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ficha {
    pub programa: String,
    /// «SAP2000 24.1.0»: el programa y su version, si la cabecera la dice.
    pub guardado_con: Option<String>,
    /// El codigo de [`CONTENEDORES`] (`csi`, `ole`, `zip`…).
    pub contenedor: Option<String>,
    /// La extension del binario (de la que sale como exportarlo).
    pub extension: String,
    /// (nombre en espanol, valor).
    pub datos: Vec<(String, String)>,
}

impl Ficha {
    /// La ficha de lo que la libreria sabe de un binario.
    pub fn de_info(info: Option<&le::binario::InfoBinario>, extension: &str) -> Ficha {
        let extension = extension.to_ascii_lowercase();
        let Some(i) = info else {
            return Ficha {
                programa: le::binario::programa_por_extension(&extension).to_string(),
                extension,
                ..Default::default()
            };
        };
        let contenedor = match i.contenedor {
            le::binario::Contenedor::CsiPorTrozos => "csi",
            c => CONTENEDORES
                .iter()
                .find(|(_, x)| *x == c)
                .map_or("propio", |(k, _)| *k),
        };
        Ficha {
            programa: i.programa.clone(),
            guardado_con: Some(i.texto()).filter(|t| t.trim() != i.programa.trim()),
            contenedor: Some(contenedor.to_string()),
            extension,
            datos: i
                .datos
                .iter()
                .filter(|(_, v)| !v.trim().is_empty())
                .cloned()
                .collect(),
        }
    }

    /// **La ficha, como motivo**: renglones `clave\tvalor` tras
    /// [`FICHA_DE_BINARIO`] (`programa`, `version`, `contenedor`, un `dato`
    /// por cosa, `dato\tnombre\tvalor`, y `extension`), el formato de
    /// `estructural::ficha_de_binario` de Android. Sin tabuladores ni saltos
    /// de renglon dentro de los valores. Pasa del proceso que lee el modelo a
    /// la ventana.
    pub fn a_texto(&self) -> String {
        let limpio = |s: &str| s.replace(['\t', '\r'], " ").replace('\n', " · ");
        let mut v = vec![FICHA_DE_BINARIO.to_string()];
        v.push(format!("programa\t{}", limpio(&self.programa)));
        if let Some(g) = &self.guardado_con {
            let version = g.strip_prefix(&self.programa).unwrap_or(g).trim();
            if !version.is_empty() {
                v.push(format!("version\t{}", limpio(version)));
            }
        }
        if let Some(c) = &self.contenedor {
            v.push(format!("contenedor\t{c}"));
        }
        for (k, x) in &self.datos {
            v.push(format!("dato\t{}\t{}", limpio(k), limpio(x)));
        }
        v.push(format!("extension\t{}", limpio(&self.extension)));
        v.join("\n")
    }

    /// La ficha de un motivo de la lectura, o `None` si no lo es.
    pub fn de(motivo: &str) -> Option<Ficha> {
        let mut renglones = motivo.lines();
        if renglones.next()?.trim() != FICHA_DE_BINARIO {
            return None;
        }
        let mut f = Ficha::default();
        let mut version = String::new();
        for l in renglones {
            let c: Vec<&str> = l.split('\t').collect();
            let valor = c.get(1).copied().unwrap_or("").to_string();
            match c[0] {
                "programa" => f.programa = valor,
                "version" => version = valor,
                "contenedor" => f.contenedor = Some(valor).filter(|v| !v.is_empty()),
                "extension" => f.extension = valor,
                "dato" if c.len() >= 3 && !c[2].trim().is_empty() => {
                    f.datos.push((valor, c[2].to_string()))
                }
                _ => {}
            }
        }
        if f.programa.is_empty() {
            f.programa = le::binario::programa_por_extension(&f.extension).to_string();
        }
        if !version.is_empty() {
            f.guardado_con = Some(format!("{} {version}", f.programa).trim().to_string());
        }
        Some(f)
    }

    /// Si es un binario de CSI (los que dejan al lado su copia de texto).
    pub fn es_de_csi(&self) -> bool {
        !le::binario::copias_de_texto(&self.extension).is_empty()
    }

    /// Si es un binario antiguo de CSI (sin comprimir): se vuelve a guardar
    /// con una version reciente para verlo aqui.
    pub fn es_antiguo(&self) -> bool {
        self.contenedor.as_deref() == Some("csi_antiguo")
    }

    /// **La ficha en espanol, en un renglon**, para el asistente (que habla
    /// con el modelo de lenguaje en espanol, como los demas motivos).
    pub fn resumen(&self) -> String {
        let mut t = format!(
            "es un modelo binario de {}",
            self.guardado_con.as_deref().unwrap_or(&self.programa)
        );
        if let Some((_, c)) = self
            .contenedor
            .as_deref()
            .and_then(|k| CONTENEDORES.iter().find(|(x, _)| *x == k))
        {
            t.push_str(&format!(" ({})", c.texto()));
        }
        t.push_str(", que no se puede dibujar");
        if !self.datos.is_empty() {
            let datos: Vec<String> = self
                .datos
                .iter()
                .map(|(k, v)| format!("{k}: {}", v.replace('\n', ", ")))
                .collect();
            t.push_str(&format!(". Lo que dice de si: {}", datos.join("; ")));
        }
        format!("{t}. {}", le::binario::como_exportar(&self.extension))
    }
}

/// **La ficha de un binario por su cabecera**, sin leer el modelo (hasta
/// 4 MB, por la miniatura y los contenedores): para el titulo del visor
/// mientras abre, o si la lectura no dio la suya.
pub fn cabecera(ruta: &Path) -> Ficha {
    let mut cabeza = Vec::new();
    if let Ok(f) = std::fs::File::open(ruta) {
        let _ = std::io::Read::read_to_end(&mut std::io::Read::take(f, 4 << 20), &mut cabeza);
    }
    let ext = extension(ruta);
    let info = std::panic::catch_unwind(|| le::binario::examinar(&cabeza, &ext))
        .ok()
        .flatten();
    Ficha::de_info(info.as_ref(), &ext)
}

/// **Lee el modelo** y lo deja como un modelo 3D con lo de su lado. De un
/// binario de CSI de 2013 en adelante sale su vista rapida (nudos, barras,
/// areas, pisos; o su copia de texto de al lado, si la hay y no es mas
/// antigua); uno que no se puede dibujar no se lee: su motivo es su
/// [`Ficha`] ([`Ficha::a_texto`]).
pub fn convertir(ruta: &Path) -> Result<(Modelo3d, AlLado), String> {
    let m = le::leer_archivo(ruta).map_err(|e| match &e {
        le::Error::Binario { info, extension } => {
            Ficha::de_info(info.as_ref(), extension).a_texto()
        }
        _ => e.to_string(),
    })?;
    Ok(de_modelo(&m))
}

/// El modelo leido, a modelo 3D y JSON.
pub fn de_modelo(m: &le::ModeloEstructural) -> (Modelo3d, AlLado) {
    let e = le::geometria::escena(m, &Default::default());
    let mut c = Constructor3d::nuevo();
    let mut de: Vec<(u32, u32)> = Vec::new();
    let mut elementos: Vec<String> = Vec::with_capacity(e.piezas.len());
    for p in &e.piezas {
        let k = c.elemento(p.clase.ifc(), &p.nombre);
        c.malla(k, &p.puntos, Some(&p.normales), &p.indices, p.color);
        if let Some(n) = p.piso {
            de.push((k, n as u32));
        }
        // La ficha de la pieza: lo que no va ya como categoria ni nivel.
        let mut x = Objeto::nuevo();
        x.crudo("id", "0");
        x.texto("categoria", Some(p.clase.nombre()));
        x.texto(
            "nivel",
            p.piso
                .and_then(|n| m.pisos.get(n))
                .map(|n| n.nombre.as_str()),
        );
        let props: Vec<String> = le::ficha::de_pieza(m, p)
            .into_iter()
            .filter(|(k, _)| k != "Tipo de elemento" && k != "Piso")
            .map(|(k, v)| lista([texto(&k), texto(&v)]))
            .collect();
        if !props.is_empty() {
            x.crudo("props", &lista(props));
        }
        elementos.push(x.fin());
    }
    if !e.niveles.is_empty() {
        c.niveles(
            e.niveles
                .iter()
                .map(|(n, z)| Nivel {
                    nombre: n.clone(),
                    cota: *z,
                    ..Default::default()
                })
                .collect(),
            &de,
        );
    }
    let modelo = c.terminar();

    // --- Los datos del modelo.
    let a = m.unidades.a_metros;
    let mut o = Objeto::nuevo();
    o.crudo("version", &crate::datos::VERSION.to_string());
    let mut ar = Objeto::nuevo();
    ar.texto(
        "programa",
        Some(m.programa.as_deref().unwrap_or(m.formato.programa())),
    );
    ar.texto("unidades", Some(&m.unidades.texto()));
    ar.texto("formato", Some(m.formato.programa()));
    o.crudo("archivo", &ar.fin());
    let mut pr = Objeto::nuevo();
    pr.texto("nombre", m.titulo.as_deref());
    pr.crudo(
        "otros",
        &lista(
            le::ficha::resumen(m)
                .into_iter()
                .map(|(k, v)| lista([texto(&k), texto(&v)])),
        ),
    );
    o.crudo("proyecto", &pr.fin());
    if !m.ejes.is_empty() {
        o.crudo(
            "ejes",
            &lista(m.ejes.iter().map(|g| {
                let mut x = Objeto::nuevo();
                x.texto("nombre", Some(&g.nombre));
                x.crudo("a", &lista([numero(g.a[0] * a), numero(g.a[1] * a)]));
                x.crudo("b", &lista([numero(g.b[0] * a), numero(g.b[1] * a)]));
                x.fin()
            })),
        );
    }
    o.crudo("elementos", &lista(elementos));
    let datos = o.fin();

    // --- Las tablas: las del archivo y las de sus definiciones.
    let mut tablas: Vec<le::Tabla> = m.tablas.clone();
    tablas.extend(le::ficha::tablas_de_definiciones(m));
    let tablas = format!(
        "{{\"tablas\":{}}}",
        lista(tablas.iter().enumerate().map(|(k, t)| {
            let mut x = Objeto::nuevo();
            x.crudo("id", &(k + 1).to_string());
            x.texto("nombre", Some(&t.nombre));
            x.texto("categoria", Some(&t.clase));
            x.crudo("columnas", &lista(t.columnas.iter().map(|c| texto(c))));
            x.crudo(
                "filas",
                &lista(t.filas.iter().map(|f| lista(f.iter().map(|c| texto(c))))),
            );
            x.fin()
        }))
    );
    // Las plantas de cada piso y los alzados de cada eje, dibujados
    // (29-nov-2026, Android `fd27b67e`); sin ninguno, un indice vacio (asi
    // el menu no ofrece «volver a leer» unas vistas que no hay).
    let vistas = vistas_jsonl(&le::planos::vistas(m));
    (
        modelo,
        AlLado {
            datos,
            vistas,
            tablas,
        },
    )
}

/// **Las vistas dibujadas** como las de un Revit
/// (`<modelo>.px3d.vistas.jsonl`, ver [`crate::al_lado::Indice`]): un
/// renglon con las capas (con su color y su grosor, en `estilos`) y el
/// indice, y uno por vista con sus rayas (`l`), arcos (`a`), rellenos (`r`)
/// y textos (`t`), en metros y en el plano de la vista. `solo_anotado`: el
/// visor no corta el modelo 3D para ellas (ya traen todo lo que se ve).
pub fn vistas_jsonl(v: &[le::planos::Vista2d]) -> String {
    use std::fmt::Write;
    let capas = lista(le::planos::CAPAS.iter().map(|c| texto(c.nombre)));
    let estilos = lista(
        le::planos::CAPAS
            .iter()
            .map(|c| format!("[{},{}]", c.color, c.grosor)),
    );
    let mut indice = Vec::with_capacity(v.len());
    let mut cuerpo = String::new();
    let v3 = |a: [f64; 3]| lista(a.iter().map(|x| numero(*x)));
    let plano = |c: usize, r: &[f64]| {
        std::iter::once(c.to_string())
            .chain(r.iter().map(|x| numero(*x)))
            .collect::<Vec<_>>()
    };
    for (k, x) in v.iter().enumerate() {
        let id = k + 1;
        let d = &x.dibujo;
        let mut r = Objeto::nuevo();
        r.crudo("id", &id.to_string());
        r.texto("clase", Some(x.clase));
        r.texto("nombre", Some(&x.nombre));
        r.crudo("escala", "100");
        r.texto("nivel", x.nivel.as_deref());
        if let Some(c) = x.cota {
            r.crudo("cota_nivel", &numero(c));
        }
        r.crudo(
            "anotaciones",
            &(d.rayas.len() + d.arcos.len() + d.rellenos.len() + d.letreros.len()).to_string(),
        );
        r.crudo("solo_anotado", "true");
        indice.push(r.fin());
        // El renglon de la vista: empieza por `{"id":N,` (asi se encuentra
        // sin entender los demas).
        let _ = write!(
            cuerpo,
            "{{\"id\":{id},\"clase\":{},\"nombre\":{},\"escala\":100",
            texto(x.clase),
            texto(&x.nombre)
        );
        if let Some(n) = &x.nivel {
            let _ = write!(cuerpo, ",\"nivel\":{}", texto(n));
        }
        if let Some(c) = x.cota {
            let _ = write!(cuerpo, ",\"cota_nivel\":{}", numero(c));
        }
        let _ = write!(
            cuerpo,
            ",\"o\":{},\"x\":{},\"y\":{},\"z\":{},\"solo_anotado\":true",
            v3(x.o),
            v3(x.x),
            v3(x.y),
            v3(x.z)
        );
        let _ = write!(
            cuerpo,
            ",\"l\":{}",
            lista(d.rayas.iter().flat_map(|(c, r)| plano(*c, r)))
        );
        let _ = write!(
            cuerpo,
            ",\"a\":{}",
            lista(d.arcos.iter().flat_map(|(c, r)| plano(*c, r)))
        );
        let _ = write!(
            cuerpo,
            ",\"r\":{}",
            lista(d.rellenos.iter().flat_map(|(c, r)| plano(*c, r)))
        );
        let t = lista(d.letreros.iter().map(|l| {
            format!(
                "[{},{},{},{},{},{},{},{}]",
                l.capa,
                numero(l.x),
                numero(l.y),
                numero(l.alto),
                numero(l.giro),
                l.h,
                l.v,
                texto(&l.texto)
            )
        }));
        let _ = writeln!(cuerpo, ",\"t\":{t}}}");
    }
    format!(
        "{{\"version\":1,\"capas\":{capas},\"estilos\":{estilos},\"indice\":{}}}\n{cuerpo}",
        lista(indice)
    )
}

#[cfg(test)]
mod pruebas {
    //! `estructural.rs` de Android y lo portable de `ModelosEstructuralesTest.kt`
    //! y `ModeloEstructuralEnElVisorTest.kt`.
    use super::*;

    pub(crate) const E2K: &str = "$ PROGRAM INFORMATION\n  PROGRAM  \"ETABS\"  VERSION \"21.0.0\"\n$ CONTROLS\n  UNITS  \"KN\"  \"M\"  \"C\"\n$ STORIES - IN SEQUENCE FROM TOP\n  STORY \"Piso1\"  HEIGHT 3\n  STORY \"Base\"  ELEV 0\n$ FRAME SECTIONS\n  FRAMESECTION  \"C40\"  MATERIAL \"H25\"  SHAPE \"Concrete Rectangular\"  D 0.4 B 0.4\n$ POINT COORDINATES\n  POINT \"1\"  0 0\n  POINT \"2\"  5 0\n$ LINE CONNECTIVITIES\n  LINE  \"C1\"  COLUMN  \"1\"  \"1\"  1\n  LINE  \"B1\"  BEAM  \"1\"  \"2\"  0\n$ POINT ASSIGNS\n  POINTASSIGN  \"1\"  \"Base\"  RESTRAINT \"UX UY UZ RX RY RZ\"\n$ LINE ASSIGNS\n  LINEASSIGN  \"C1\"  \"Piso1\"  SECTION \"C40\"\n  LINEASSIGN  \"B1\"  \"Piso1\"  SECTION \"C40\"\n$ LOAD PATTERNS\n  LOADPATTERN \"Dead\"  TYPE  \"Dead\"  SELFWEIGHT  1\n";

    fn tmp(nombre: &str, contenido: &[u8]) -> std::path::PathBuf {
        let d =
            std::env::temp_dir().join(format!("pindesk-bim-estructural-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join(nombre);
        std::fs::write(&f, contenido).unwrap();
        f
    }

    #[test]
    fn un_etabs_al_visor() {
        let m = le::leer_bytes(E2K.as_bytes(), "a.e2k").unwrap();
        let (modelo, al_lado) = de_modelo(&m);
        assert_eq!(modelo.elementos.len(), 3);
        assert_eq!(modelo.elementos[0].tipo, "IfcColumn");
        assert_eq!(modelo.elementos[1].tipo, "IfcBeam");
        assert_eq!(modelo.elementos[2].tipo, "IfcBearing");
        assert_eq!(modelo.niveles.len(), 2);
        assert_eq!(modelo.elementos[0].nivel, Some(1));
        assert!(
            modelo.elementos[0].medidas.volumen > 0.47
                && modelo.elementos[0].medidas.volumen < 0.49
        );
        assert!(!modelo.aristas.is_empty());
        // El PX3D va y vuelve.
        assert_eq!(
            Modelo3d::de_bytes(&modelo.a_bytes()).map(|x| x.elementos.len()),
            Some(3)
        );
        assert!(al_lado.datos.contains("\"programa\":\"ETABS 21.0.0\""));
        assert!(al_lado.datos.contains("\"unidades\":\"kN, m, C\""));
        assert!(al_lado.datos.contains("[\"Longitud\",\"5 m\"]"));
        assert!(al_lado.datos.contains("\"categoria\":\"Columna\""));
        assert!(al_lado.tablas.contains("\"nombre\":\"LOAD PATTERNS\""));
        assert!(al_lado.tablas.contains("\"nombre\":\"FRAME SECTIONS\""));
        // Las plantas de sus dos pisos, dibujadas: el indice delante y un
        // renglon por vista que empieza por su id.
        let renglones: Vec<&str> = al_lado.vistas.lines().collect();
        assert!(
            renglones[0].starts_with("{\"version\":1,\"capas\":[\"Estructura - Ejes\""),
            "{}",
            renglones[0]
        );
        assert!(
            renglones[0].contains("\"estilos\":[[8,13]")
                && renglones[0].contains("\"clase\":\"planta\",\"nombre\":\"Piso1\"")
        );
        assert_eq!(renglones.len(), 3);
        assert!(renglones[1].starts_with("{\"id\":1,\"clase\":\"planta\""));
        assert!(
            renglones[2].contains("\"solo_anotado\":true")
                && renglones[2].contains("\"nivel\":\"Piso1\"")
        );
        // Y lo de al lado se lee como lo de un Revit: el programa, las
        // unidades, la ficha de cada pieza y las tablas.
        let d = crate::al_lado::Datos::de_texto(&al_lado.datos).unwrap();
        assert_eq!(d.archivo.programa.as_deref(), Some("ETABS 21.0.0"));
        assert_eq!(d.archivo.unidades.as_deref(), Some("kN, m, C"));
        assert_eq!(d.elementos.len(), 3);
        assert_eq!(d.elementos[0].categoria.as_deref(), Some("Columna"));
        assert_eq!(d.elementos[0].nivel.as_deref(), Some("Piso1"));
        let e = crate::al_lado::Etiquetas::default();
        let ficha = d.ficha_del_elemento(1, &e).unwrap();
        assert!(
            ficha.iter().any(|(k, v)| k == "Longitud" && v == "5 m"),
            "{ficha:?}"
        );
        assert!(
            !ficha.iter().any(|(k, _)| *k == e.id_revit),
            "sin el id de Revit, que no tiene"
        );
        let archivo = d.ficha_del_archivo(&e);
        assert!(archivo.contains(&(e.guardado_con.clone(), "ETABS 21.0.0".to_string())));
        let tablas = crate::al_lado::Tabla::de_texto(&al_lado.tablas);
        assert!(tablas.iter().any(|t| t.nombre == "LOAD PATTERNS"));
    }

    /// Un `.edb` inventado con secciones, ejes y apoyos: sus plantas y
    /// alzados, dibujados, van al lado (Android
    /// `las_vistas_de_un_etabs_sintetico`).
    #[test]
    fn las_vistas_de_un_etabs_sintetico() {
        let m = le::leer_bytes(
            &le::csi_binario::sintetico::etabs_completo(3, 2),
            "torre.edb",
        )
        .unwrap();
        let (modelo, al_lado) = de_modelo(&m);
        // Las barras con su seccion y los apoyos.
        assert_eq!(
            modelo
                .elementos
                .iter()
                .filter(|e| e.tipo == "IfcBearing")
                .count(),
            8
        );
        let renglones: Vec<&str> = al_lado.vistas.lines().collect();
        assert_eq!(renglones.len(), 1 + 3 + 6);
        assert!(renglones[0].contains(
            "\"nombre\":\"Story1\",\"escala\":100,\"nivel\":\"Story1\",\"cota_nivel\":3"
        ));
        assert!(renglones[0].contains("\"clase\":\"alzado\",\"nombre\":\"A\""));
        assert!(renglones[2].starts_with("{\"id\":2,\"clase\":\"planta\",\"nombre\":\"Story1\""));
        assert!(renglones[2].contains("\"6000\"") && renglones[2].contains("\"V30x60\""));
        assert!(
            al_lado
                .datos
                .contains("\"ejes\":[{\"nombre\":\"A\",\"a\":[0,-0.5],\"b\":[0,5.5]}")
        );
        assert!(al_lado.datos.contains("[\"Sección\",\"HE300B\"]"));
    }

    /// `PlantaEstructuralTest` de Android: el indice trae una planta por
    /// piso y un alzado por eje, todo dibujado; la planta de un piso se
    /// abre en lugar de cortar el 3D, no corta el modelo, cada capa lleva su
    /// color y el DXF trae las columnas rellenas, los ejes con su circulo y
    /// las cotas; el alzado de un eje, sus niveles.
    #[test]
    fn la_planta_de_un_piso_ya_dibujada_no_corta_el_modelo() {
        use crate::al_lado::{self, Indice};
        use crate::dibujo_vista;
        let m = le::leer_bytes(
            &le::csi_binario::sintetico::etabs_completo(3, 2),
            "torre.edb",
        )
        .unwrap();
        let (modelo, al_lado) = de_modelo(&m);
        let px3d = tmp("torre.px3d", &modelo.a_bytes());
        std::fs::write(al_lado::ruta_de_las_vistas(&px3d), &al_lado.vistas).unwrap();
        let ind = Indice::leer(&px3d).unwrap();
        let de = |clase: &str| -> Vec<&str> {
            ind.vistas
                .iter()
                .filter(|r| r.clase == clase)
                .map(|r| r.nombre.as_str())
                .collect()
        };
        assert_eq!(de("planta"), ["Base", "Story1", "Story2"]);
        assert_eq!(de("alzado"), ["A", "B", "C", "D", "1", "2"]);
        assert!(ind.vistas.iter().all(|r| r.solo_anotado));
        // «Plantas por nivel» → la dibujada de ese piso, si la hay.
        let k = ind.planta_dibujada("Story1").unwrap();
        assert_eq!(ind.vistas[k].id, 2);
        assert_eq!(ind.vistas[k].cota_nivel, Some(3.0));
        assert_eq!(ind.planta_dibujada("Story9"), None);
        let mut sin = ind.clone();
        sin.vistas.iter_mut().for_each(|r| r.solo_anotado = false);
        assert_eq!(sin.planta_dibujada("Story1"), None);
        // Los estilos de las capas: su color y su grosor.
        assert_eq!(ind.capas.len(), ind.estilos.len());
        let estilo = |n: &str| ind.estilos[ind.capas.iter().position(|c| c == n).unwrap()];
        assert_eq!(estilo("Estructura - Columnas de acero")[0], 5);
        assert_eq!(estilo("Estructura - Vigas de acero")[0], 30);

        // La planta, con el modelo 3D a mano: no se corta.
        let v = al_lado::leer_vista(&px3d, 2).unwrap();
        assert!(v.solo_anotado);
        let (t, hecho) =
            dibujo_vista::dibujar(Some(&modelo), &v, None, &ind.capas, &ind.estilos).unwrap();
        assert_eq!(hecho.cortes, 0);
        assert!(
            !t.capas
                .iter()
                .any(|c| c.nombre.starts_with("Corte") || c.nombre.starts_with("Vista"))
        );
        let capa = |n: &str| t.capas.iter().find(|c| c.nombre == n).unwrap();
        assert_eq!(capa("Estructura - Columnas de acero").color, 5);
        assert_eq!(capa("Estructura - Vigas de hormigon").color, 42);
        // 8 columnas I (10 triangulos cada una) y la losa.
        assert!(t.rellenos.len() >= 82, "{}", t.rellenos.len());
        let (dxf, _) =
            dibujo_vista::dxf_de_vista(Some(&modelo), &v, None, &ind.capas, &ind.estilos, &|_| {
                None
            })
            .unwrap();
        for x in ["A", "D", "1", "2", "6000", "18000", "V30x60", "C1"] {
            assert!(dxf.contains(&format!("\n{x}\n")), "{x}");
        }
        assert!(dxf.contains("Estructura - Rotulos de ejes") && dxf.contains("CIRCLE"));
        assert!(dxf.contains("+3000 mm"));

        // El alzado del eje 1: sus niveles y los ejes que lo cruzan.
        let r = ind
            .vistas
            .iter()
            .find(|r| r.clase == "alzado" && r.nombre == "1")
            .unwrap();
        let v = al_lado::leer_vista(&px3d, r.id).unwrap();
        let (t, _) = dibujo_vista::dibujar(None, &v, None, &ind.capas, &ind.estilos).unwrap();
        let textos: Vec<&str> = t.letreros.iter().map(|l| l.texto.as_str()).collect();
        for x in ["Base", "Story1", "Story2", "+6000 mm", "A", "D", "3000"] {
            assert!(textos.contains(&x), "{x}: {textos:?}");
        }
        assert!(
            t.rellenos
                .iter()
                .any(|(_, c)| t.capas[*c].nombre == "Estructura - Arriostres")
        );
    }

    #[test]
    fn que_va_al_visor_por_su_nombre_y_que_mirando_dentro() {
        // `ModelosEstructuralesTest`: las de texto propias y los binarios, por
        // su nombre; el .std tambien.
        for n in [
            "a.s2k", "a.$2K", "A.E2K", "a.$et", "a.f2k", "a.b2k", "a.$br", "a.sdb", "a.EDB",
            "a.fdb", "a.bdb", "a.rtd", "a.std", "a.$sf", "a.SBK", "a.ebk", "a.fbk", "a.bbk",
            "a.c3e", "a.cyp", "a.db1",
        ] {
            assert!(por_su_nombre(n), "{n}");
        }
        // Caso negativo: un .tcl o un .str no, sin mirar dentro; ni un IFC.
        for n in ["a.tcl", "a.str", "a.ifc", "a.txt", "s2k"] {
            assert!(!por_su_nombre(n), "{n}");
        }
        // Mirando dentro: un .tcl de OpenSees si, uno cualquiera no.
        let tcl = tmp(
            "portico.tcl",
            b"wipe\nmodel BasicBuilder -ndm 2 -ndf 3\nnode 1 0 0\nnode 2 0 3\nfix 1 1 1 1\n",
        );
        assert!(es_estructural(&tcl));
        let otro = tmp("guion.tcl", b"puts \"hola\"\nset a 3\n");
        assert!(!es_estructural(&otro));
        let robot = tmp(
            "a.str",
            b"ROBOT97\nNUMbering DIScontinuous\nNODes\n 1 0 0 0\n",
        );
        assert!(es_estructural(&robot));
        let texto = tmp("a.str", b"no es de Robot\n");
        assert!(!es_estructural(&texto));
    }

    #[test]
    fn un_binario_antiguo_se_reconoce_y_da_su_ficha() {
        // La cabecera de CSI: tres textos de 16 bytes (programa, version,
        // compilacion), sin miniatura ni gzip: uno antiguo, sin comprimir.
        let mut b = Vec::new();
        for t in ["SAP2000", "24.0.0", "2010"] {
            let mut c = t.as_bytes().to_vec();
            c.resize(16, b' ');
            b.extend(c);
        }
        b.extend([0u8; 16]);
        let f = tmp("puente.sdb", &b);
        assert!(es_binario(&f));
        let i = cabecera(&f);
        assert_eq!(i.programa, "SAP2000");
        assert!(
            i.guardado_con
                .as_deref()
                .is_some_and(|t| t.contains("24.0.0")),
            "{i:?}"
        );
        // No se lee: su motivo es su ficha, que va y vuelve.
        let e = convertir(&f).err().unwrap();
        let ficha = Ficha::de(&e).unwrap();
        assert_eq!(ficha.programa, "SAP2000");
        assert_eq!(ficha.contenedor.as_deref(), Some("csi_antiguo"));
        assert!(ficha.es_antiguo() && ficha.es_de_csi());
        assert_eq!(ficha.extension, "sdb");
        assert!(ficha.resumen().contains(".s2k"), "{}", ficha.resumen());
        // Sin cabecera que se lea: el programa por la extension.
        let roto = tmp("edificio.edb", b"x");
        assert_eq!(cabecera(&roto).programa, "ETABS");
        assert_eq!(cabecera(&roto).guardado_con, None);
        // Caso negativo: un modelo de texto no es binario, ni su error una
        // ficha.
        assert!(!es_binario(Path::new("a.e2k")));
        assert_eq!(Ficha::de("no es de SAP2000 ni de ETABS"), None);
    }

    /// `un_binario_al_visor_o_su_ficha` de Android (`estructural.rs`).
    #[test]
    fn un_binario_al_visor_o_su_ficha() {
        // Un .sdb inventado de 2013 en adelante: su vista rapida, al visor.
        let sdb = tmp(
            "portico.SDB",
            &le::csi_binario::sintetico::sap2000(2, 1, 1, 6),
        );
        assert!(es_estructural(&sdb) && es_binario(&sdb));
        let (modelo, al_lado) = convertir(&sdb).unwrap();
        assert!(!modelo.elementos.is_empty());
        assert!(
            al_lado.datos.contains("\"programa\":\"SAP2000 24.1.0\""),
            "{}",
            al_lado.datos
        );
        // Un .c3e de CYPECAD: su ficha, con el programa y como es por dentro.
        let c3e = tmp("obra.c3e", b"PK\x03\x04 lo que sea");
        assert!(es_estructural(&c3e) && es_binario(&c3e));
        let e = convertir(&c3e).err().unwrap();
        assert!(e.starts_with(FICHA_DE_BINARIO), "{e}");
        assert!(
            e.contains("programa\tCYPECAD")
                && e.contains("contenedor\tzip")
                && e.contains("extension\tc3e"),
            "{e}"
        );
        let f = Ficha::de(&e).unwrap();
        assert_eq!(
            (f.programa.as_str(), f.contenedor.as_deref()),
            ("CYPECAD", Some("zip"))
        );
        assert!(!f.es_de_csi() && !f.es_antiguo());
        // Un comprimido RAR con nombre de Tekla: su nota.
        let db1 = tmp("modelo.db1", b"Rar!\x1a\x07\x00 lo que sea");
        let f = Ficha::de(&convertir(&db1).err().unwrap()).unwrap();
        assert_eq!(f.contenedor.as_deref(), Some("comprimido"));
        assert!(f.datos.iter().any(|(k, _)| k == "Nota"), "{f:?}");
    }

    #[test]
    fn la_ficha_va_y_vuelve_sin_tabuladores_ni_saltos() {
        let f = Ficha {
            programa: "Robot Structural Analysis".into(),
            guardado_con: Some("Robot Structural Analysis 31.0.2".into()),
            contenedor: Some("ole".into()),
            extension: "rtd".into(),
            datos: vec![
                ("Título".into(), "Nave\tindustrial".into()),
                ("Contenido".into(), "a.txt\nb.txt".into()),
            ],
        };
        let t = f.a_texto();
        assert_eq!(t.lines().next(), Some(FICHA_DE_BINARIO));
        let g = Ficha::de(&t).unwrap();
        assert_eq!(g.guardado_con, f.guardado_con);
        assert_eq!(g.contenedor, f.contenedor);
        assert_eq!(g.datos[0], ("Título".into(), "Nave industrial".into()));
        assert_eq!(g.datos[1].1, "a.txt · b.txt");
        assert!(g.resumen().contains("almacenamiento compuesto"));
    }

    #[test]
    fn un_modelo_sin_extension_que_lo_diga_se_reconoce_por_dentro() {
        // Un .e2k exportado como .txt (Android 29-nov-2026: `porDentro`).
        let txt = tmp("exportado.txt", E2K.as_bytes());
        assert!(es_estructural(&txt));
        assert!(convertir(&txt).is_ok());
        // Caso negativo: un .txt cualquiera, no; ni una extension que no es
        // de las dudosas aunque dentro sea un modelo.
        let nota = tmp("nota.txt", b"Comprar cemento y varilla\n");
        assert!(!es_estructural(&nota));
        let csv = tmp("tabla.csv", E2K.as_bytes());
        assert!(!es_estructural(&csv));
    }

    /// `ModelosEstructuralesTest`: el JSON que deja al lado un ETABS pequeño
    /// se entiende como el de un Revit, con los nombres en el idioma de la app.
    #[test]
    fn los_datos_de_un_modelo_de_calculo_se_entienden() {
        let datos = r#"{"version":1,"archivo":{"programa":"ETABS 21.0.0","unidades":"kN, m, C","formato":"ETABS"},
         "proyecto":{"nombre":"Edificio de prueba","otros":[["Programa","ETABS 21.0.0"],["Unidades","kN, m, C"],["Nudos","4"],["Vigas","1"],["Columnas","1"],["Apoyos","1"],["Pisos","2"]]},
         "ejes":[{"nombre":"A","a":[0,-0.5],"b":[0,5.5]}],
         "elementos":[{"id":0,"categoria":"Columna","nivel":"Piso1","props":[["Etiqueta","C1"],["Sección","C40"],["Forma","Concrete Rectangular"],["Medidas","0.4 × 0.4 m"],["Material","H25 (Concrete)"],["Longitud","4 m"],["Nudo I","1 · (0, 0, 1) m · Base"],["Nudo J","1 · (0, 0, 5) m · Piso1"]]},
                      {"id":0,"categoria":"Viga","nivel":"Piso1","props":[["Etiqueta","B1"],["Sección","V30X50"],["Longitud","6 m"],["Carga Dead","TYPE UNIFF DIR GRAV FVAL 10"]]}]}"#;
        let d = crate::al_lado::Datos::de_texto(datos).unwrap();
        assert_eq!(d.archivo.programa.as_deref(), Some("ETABS 21.0.0"));
        assert_eq!(d.archivo.unidades.as_deref(), Some("kN, m, C"));
        let e = crate::al_lado::Etiquetas::default();
        let archivo = d.ficha_del_archivo(&e);
        assert!(archivo.contains(&("Guardado con".into(), "ETABS 21.0.0".into())));
        assert!(archivo.contains(&("Unidades".into(), "kN, m, C".into())));
        assert!(
            d.ficha_del_proyecto(&e)
                .contains(&("Pisos".into(), "2".into()))
        );
        let f = d.ficha_del_elemento(0, &e).unwrap();
        assert_eq!(f[0], ("Categoría".into(), "Columna".into()));
        assert!(f.contains(&("Longitud".into(), "4 m".into())));
        assert!(f.contains(&("Nudo I".into(), "1 · (0, 0, 1) m · Base".into())));
        // Sin «Id de Revit»: no lo es.
        assert!(!f.iter().any(|(k, _)| k == "Id de Revit"));
        assert!(
            d.ficha_del_elemento(1, &e)
                .unwrap()
                .contains(&("Carga Dead".into(), "TYPE UNIFF DIR GRAV FVAL 10".into()))
        );
        assert_eq!(d.ejes.len(), 1);
        // En otro idioma: los nombres traducidos y la carga con su patron.
        let en = crate::al_lado::Etiquetas {
            nombres: [("Longitud", "Length"), ("Pisos", "Stories")]
                .into_iter()
                .map(|(a, b)| (a.to_string(), b.to_string()))
                .collect(),
            carga: "Load {}".into(),
            ..Default::default()
        };
        let f = d.ficha_del_elemento(1, &en).unwrap();
        assert!(f.contains(&("Length".into(), "6 m".into())), "{f:?}");
        assert!(f.contains(&("Load Dead".into(), "TYPE UNIFF DIR GRAV FVAL 10".into())));
        assert!(
            d.ficha_del_proyecto(&en)
                .contains(&("Stories".into(), "2".into()))
        );
        // Las tablas del archivo, como las de un Revit.
        let t = crate::al_lado::Tabla::de_texto(
            r#"{"tablas":[{"id":1,"nombre":"LOAD PATTERNS","categoria":"caso","columnas":["Name","Type","Self weight"],"filas":[["Dead","Dead","1"],["Live","Live","0"]]}]}"#,
        );
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].filas[0], ["Dead", "Dead", "1"]);
    }
}
