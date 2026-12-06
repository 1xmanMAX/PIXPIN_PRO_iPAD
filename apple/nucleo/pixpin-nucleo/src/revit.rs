//! **Revit en el visor 3D del Mac** (Windows e4fece4c, Android 0.209-0.216):
//! al leer un Revit se deja al lado del modelo (`<datos>/cache/bim`) lo que
//! trae ademas de sus formas: datos, lo que dibuja cada vista y lamina y sus
//! tablas (`pindesk_bim::AlLado`, el mismo JSON que Windows y Android). El
//! visor 3D lo ofrece en su menu «Revit»: los datos del proyecto y las
//! propiedades de lo elegido (en el visor HTML), la planta de cada nivel y
//! las vistas y laminas del archivo con sus anotaciones (en DXF, en el visor
//! de planos) y las tablas de planificacion (en CSV, en el visor de hojas).
//! Lo hecho se guarda en `cache/bim/vistas/<clave del px3d>/`. El codigo de
//! las fichas y de los dibujos es el de Windows, tal cual.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use pindesk_bim::al_lado::{self, Datos, Etiquetas, Fallo, Indice, Tabla};
use pindesk_store::Catalogo;

use crate::textos::CatalogoDeTextos;
use crate::{ErrorNucleo, Nucleo};

/// Sube si cambia lo que sale en un DXF de las vistas (como Windows; 2: los
/// estilos de linea y el titulo colgado bajo el dibujo, Windows 0.25.5).
const REVISION_DE_VISTAS: u32 = 2;

struct Leido {
    px3d: PathBuf,
    /// El nombre del archivo original (para nombrar lo hecho).
    nombre: String,
    niveles: Vec<(String, f64)>,
    datos: Option<Arc<Datos>>,
    indice: Result<Indice, Fallo>,
    tablas: Vec<Tabla>,
}

/// Las etiquetas de las fichas en el idioma de la app.
fn etiquetas(c: &Catalogo) -> Etiquetas {
    Etiquetas {
        proyecto: c.t("revit-campo-proyecto"),
        numero: c.t("revit-campo-numero"),
        edificio: c.t("revit-campo-edificio"),
        cliente: c.t("revit-campo-cliente"),
        direccion: c.t("revit-campo-direccion"),
        estado: c.t("revit-campo-estado"),
        fecha_emision: c.t("revit-campo-fecha-emision"),
        autor: c.t("revit-campo-autor"),
        organizacion: c.t("revit-campo-organizacion"),
        descripcion_organizacion: c.t("revit-campo-descripcion-org"),
        guardado_con: c.t("revit-campo-guardado-con"),
        guardado_en: c.t("revit-campo-guardado-en"),
        veces_guardado: c.t("revit-campo-veces-guardado"),
        trabajo_compartido: c.t("revit-campo-trabajo-compartido"),
        modelo_central: c.t("revit-campo-modelo-central"),
        usuario: c.t("revit-campo-usuario"),
        idioma: c.t("revit-campo-idioma"),
        fecha: c.t("revit-campo-fecha"),
        dibujo: c.t("revit-campo-dibujo"),
        comprobo: c.t("revit-campo-comprobo"),
        diseno: c.t("revit-campo-diseno"),
        aprobo: c.t("revit-campo-aprobo"),
        vistas: c.t("revit-campo-vistas"),
        revision: c.t("revit-campo-revision"),
        numero_corto: c.t("revit-numero-corto"),
        para: c.t("revit-para"),
        por: c.t("revit-por"),
        sin_datos: c.t("revit-sin-datos"),
        categoria: c.t("revit-campo-categoria"),
        familia: c.t("revit-campo-familia"),
        tipo: c.t("revit-campo-tipo"),
        nivel: c.t("revit-campo-nivel"),
        fase_creada: c.t("revit-campo-fase-creacion"),
        fase_demolida: c.t("revit-campo-fase-derribo"),
        material: c.t("revit-campo-material"),
        materiales: c.t("revit-campo-materiales"),
        del_tipo: c.t("revit-del-tipo"),
        id_revit: c.t("revit-campo-id-revit"),
        // Los modelos de calculo de estructuras (Windows 0be4f7f4, Android 0.240).
        unidades: c.t("estructural-unidades"),
        nombres: nombres_estructurales(c),
        carga: c
            .t_args("estructural-carga", &{
                let mut a = fluent_bundle::FluentArgs::new();
                a.set("patron", "\u{1}");
                a
            })
            .replace('\u{1}', "{}"),
    }
}

/// Las laminas del menu: el titulo y el indice de la que se dibuja.
fn laminas(l: &Leido) -> Vec<(String, usize)> {
    let Ok(ind) = &l.indice else {
        return Vec::new();
    };
    let dibujables: Vec<(usize, &al_lado::Resumen)> = ind
        .vistas
        .iter()
        .enumerate()
        .filter(|(_, r)| r.es_lamina())
        .collect();
    let solo: Vec<al_lado::Resumen> = dibujables.iter().map(|(_, r)| (*r).clone()).collect();
    let del_cajetin = l
        .datos
        .as_ref()
        .map(|d| d.laminas.as_slice())
        .unwrap_or(&[]);
    al_lado::emparejar(del_cajetin, &solo)
        .into_iter()
        .filter_map(|(c, r)| {
            let r = r?;
            let titulo = c
                .and_then(|c| del_cajetin.get(c))
                .map(|c| c.titulo())
                .unwrap_or_else(|| solo[r].titulo());
            Some((titulo, dibujables[r].0))
        })
        .collect()
}

/// **Las entradas del menu «Revit»** (vacio si el modelo no trae nada al

/// La carpeta de lo hecho de un modelo leido.
fn carpeta(raiz: &Path, px3d: &Path) -> PathBuf {
    let clave = px3d
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    raiz.join("cache").join("bim").join("vistas").join(clave)
}

/// Lo hecho en `ruta` o, si no esta, hecho con `hacer` y guardado.
fn hecho_o(ruta: &Path, hacer: impl FnOnce() -> Option<Vec<u8>>) -> Option<PathBuf> {
    if std::fs::metadata(ruta).is_ok_and(|m| m.len() > 0) {
        return Some(ruta.to_path_buf());
    }
    let b = hacer()?;
    std::fs::create_dir_all(ruta.parent()?).ok()?;
    let t = ruta.with_extension("tmp");
    std::fs::write(&t, b).ok()?;
    std::fs::rename(&t, ruta).ok()?;
    Some(ruta.to_path_buf())
}

fn modelo_de(px3d: &Path) -> Option<pindesk_cad::modelo3d::Modelo3d> {
    pindesk_cad::modelo3d::Modelo3d::de_bytes(&std::fs::read(px3d).ok()?)
}

/// El DXF de la vista `k` del indice (hecho si no esta).
fn dxf_de_vista(
    raiz: &Path,
    l: &Leido,
    k: usize,
    m: &mut Option<pindesk_cad::modelo3d::Modelo3d>,
) -> Option<PathBuf> {
    let ind = l.indice.as_ref().ok()?;
    let r = ind.vistas.get(k)?;
    let ruta = carpeta(raiz, &l.px3d).join(format!(
        "v{REVISION_DE_VISTAS}-{}-{}",
        r.id,
        al_lado::nombre_de_archivo(&l.nombre, &r.titulo(), "dxf")
    ));
    hecho_o(&ruta, || {
        let v = al_lado::leer_vista(&l.px3d, r.id)?;
        if m.is_none() && (!r.es_lamina() || !v.ventanas.is_empty()) {
            *m = modelo_de(&l.px3d);
        }
        let px3d = l.px3d.clone();
        let (dxf, hecho) = pindesk_bim::dibujo_vista::dxf_de_vista(
            m.as_ref(),
            &v,
            l.datos.as_deref(),
            &ind.capas,
            &ind.estilos,
            &move |id| al_lado::leer_vista(&px3d, id),
        )?;
        let _ = hecho;
        Some(dxf.into_bytes())
    })
}

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '&' => o.push_str("&amp;"),
            '"' => o.push_str("&quot;"),
            c => o.push(c),
        }
    }
    o
}

fn pagina(titulo: &str, cuerpo: &str) -> String {
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>{t}</title><style>\
         body{{font-family:'Segoe UI',sans-serif;margin:24px;color:#1b1b1f;background:#fff}}\
         h1{{font-size:22px}}h2{{font-size:17px;margin-top:26px;border-bottom:1px solid #ddd;padding-bottom:4px}}\
         h3{{font-size:14px;margin:14px 0 4px}}table{{border-collapse:collapse;margin:4px 0}}\
         td,th{{padding:3px 10px 3px 0;vertical-align:top;text-align:left;font-size:13px}}\
         th{{color:#666;font-weight:600}}.n{{color:#666}}\
         @media (prefers-color-scheme:dark){{body{{background:#1e1e22;color:#e8e8ea}}th,.n{{color:#aaa}}h2{{border-color:#444}}}}\
         </style></head><body><h1>{t}</h1>{cuerpo}</body></html>",
        t = esc(titulo)
    )
}

fn tabla(filas: &[(String, String)]) -> String {
    let mut s = String::from("<table>");
    for (n, v) in filas {
        s.push_str(&format!("<tr><th>{}</th><td>{}</td></tr>", esc(n), esc(v)));
    }
    s.push_str("</table>");
    s
}

/// **La ficha del proyecto**: datos, archivo, revisiones, laminas con su
/// cajetin, vistas por clase, ejes y habitaciones.
fn html_del_proyecto(c: &Catalogo, l: &Leido, d: &Datos) -> String {
    let e = etiquetas(c);
    let mut s = String::new();
    let p = d.ficha_del_proyecto(&e);
    s.push_str(&format!("<h2>{}</h2>", esc(&c.t("revit-datos"))));
    if p.is_empty() {
        s.push_str(&format!(
            "<p class=n>{}</p>",
            esc(&c.t("revit-sin-proyecto"))
        ));
    } else {
        s.push_str(&tabla(&p));
    }
    let a = d.ficha_del_archivo(&e);
    if !a.is_empty() {
        s.push_str(&format!(
            "<h2>{}</h2>{}",
            esc(&c.t("revit-archivo")),
            tabla(&a)
        ));
    }
    if !d.revisiones.is_empty() {
        s.push_str(&format!("<h2>{}</h2><ul>", esc(&c.t("revit-revisiones"))));
        for r in &d.revisiones {
            s.push_str(&format!("<li>{}</li>", esc(&d.en_un_renglon(r, &e))));
        }
        s.push_str("</ul>");
    }
    if !d.laminas.is_empty() {
        s.push_str(&format!(
            "<h2>{} ({})</h2>",
            esc(&c.t("revit-clase-laminas")),
            d.laminas.len()
        ));
        for x in &d.laminas {
            s.push_str(&format!(
                "<h3>{}</h3>{}",
                esc(&x.titulo()),
                tabla(&d.ficha_de_la_lamina(x, &e))
            ));
        }
    }
    if let Ok(ind) = &l.indice {
        for clase in al_lado::ORDEN_DE_CLASES.iter().filter(|c| **c != "lamina") {
            let mut v: Vec<&al_lado::Resumen> =
                ind.vistas.iter().filter(|r| r.clase == *clase).collect();
            if v.is_empty() {
                continue;
            }
            v.sort_by_key(|r| r.nombre.to_lowercase());
            s.push_str(&format!(
                "<h2>{} ({})</h2><ul>",
                esc(&c.t(al_lado::clave_de_clase(clase))),
                v.len()
            ));
            for r in v {
                let mas: Vec<String> = [
                    r.escala.map(|x| format!("1:{x}")),
                    r.lamina.clone(),
                    r.nivel.clone(),
                ]
                .into_iter()
                .flatten()
                .collect();
                let mas = if mas.is_empty() {
                    String::new()
                } else {
                    format!(" <span class=n>({})</span>", esc(&mas.join(" · ")))
                };
                s.push_str(&format!("<li>{}{mas}</li>", esc(&r.nombre)));
            }
            s.push_str("</ul>");
        }
    }
    if !d.ejes.is_empty() {
        let nombres: Vec<&str> = d.ejes.iter().map(|g| g.nombre.as_str()).collect();
        s.push_str(&format!(
            "<h2>{} ({})</h2><p>{}</p>",
            esc(&c.t("revit-ejes")),
            d.ejes.len(),
            esc(&nombres.join(", "))
        ));
    }
    if !d.habitaciones.is_empty() {
        s.push_str(&format!(
            "<h2>{} ({})</h2><table>",
            esc(&c.t("revit-habitaciones")),
            d.habitaciones.len()
        ));
        for h in &d.habitaciones {
            s.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td class=n>{}</td></tr>",
                esc(h.numero.as_deref().unwrap_or("")),
                esc(h.nombre.as_deref().unwrap_or("")),
                esc(h.nivel.as_deref().unwrap_or(""))
            ));
        }
        s.push_str("</table>");
    }
    let titulo = d
        .proyecto
        .as_ref()
        .and_then(|p| p.nombre.clone())
        .unwrap_or_else(|| l.nombre.clone());
    pagina(&titulo, &s)
}

/// **Las propiedades de un elemento** (por su indice en el modelo 3D).
fn html_del_elemento(c: &Catalogo, d: &Datos, indice: usize) -> Option<String> {
    let f = d.ficha_del_elemento(indice, &etiquetas(c))?;
    let x = d.elementos.get(indice)?;
    let titulo: Vec<&str> = [x.familia.as_deref(), x.tipo.as_deref()]
        .into_iter()
        .flatten()
        .collect();
    let titulo = if titulo.is_empty() {
        c.t("revit-propiedades")
    } else {
        titulo.join(" · ")
    };
    Some(pagina(&titulo, &tabla(&f)))
}

/// Lo de al lado del modelo de `original` (si lo hay).
fn leido(raiz: &Path, original: &Path) -> Option<Leido> {
    let px3d = crate::modelos3d::ruta_en_cache(raiz, original)?;
    let m = modelo_de(&px3d)?;
    let datos = Datos::de(&px3d).map(Arc::new);
    let indice = Indice::leer(&px3d);
    if datos.is_none() && indice.is_err() {
        return None;
    }
    Some(Leido {
        nombre: original
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "modelo".into()),
        niveles: m
            .niveles
            .iter()
            .map(|n| (n.nombre.clone(), n.cota))
            .collect(),
        indice,
        tablas: Tabla::de(&px3d),
        datos,
        px3d,
    })
}

/// Una entrada del menu «Revit».
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct EntradaRevit {
    /// `datos`, `propiedades`, `nivel`, `vista`, `tabla`.
    pub que: String,
    pub indice: u32,
    pub texto: String,
    /// El grupo (el submenu) en que va: «Plantas», «Secciones»… o vacio.
    pub grupo: String,
}

#[uniffi::export]
impl Nucleo {
    /// **El menu «Revit»** del modelo de `ruta` (vacio si no es un Revit
    /// con datos o vistas al lado).
    pub fn menu_revit(&self, ruta: String, textos: Arc<CatalogoDeTextos>) -> Vec<EntradaRevit> {
        let Some(l) = leido(self.ruta(), Path::new(&ruta)) else {
            return Vec::new();
        };
        let c = textos.catalogo();
        let e = |que: &str, indice: usize, texto: String, grupo: String| EntradaRevit {
            que: que.into(),
            indice: indice as u32,
            texto,
            grupo,
        };
        let mut v = Vec::new();
        if l.datos.is_some() {
            v.push(e("datos", 0, c.t("revit-datos"), String::new()));
        }
        for (k, (n, cota)) in l.niveles.iter().enumerate() {
            v.push(e(
                "nivel",
                k,
                format!("{n}  ({cota:.2} m)"),
                c.t("revit-plantas-por-nivel"),
            ));
        }
        if let Ok(ind) = &l.indice {
            for clase in al_lado::ORDEN_DE_CLASES.iter().filter(|c| **c != "lamina") {
                let grupo = c.t(al_lado::clave_de_clase(clase));
                let mut de: Vec<(String, usize)> = ind
                    .vistas
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| r.clase == *clase)
                    .map(|(k, r)| {
                        let esc = r.escala.map(|x| format!("  (1:{x})")).unwrap_or_default();
                        (format!("{}{esc}", r.nombre), k)
                    })
                    .collect();
                de.sort_by_key(|x| x.0.to_lowercase());
                v.extend(de.into_iter().map(|(t, k)| e("vista", k, t, grupo.clone())));
            }
            for (t, k) in laminas(&l) {
                v.push(e("vista", k, t, c.t("revit-clase-laminas")));
            }
        }
        for (k, t) in l.tablas.iter().enumerate() {
            v.push(e("tabla", k, t.nombre.clone(), c.t("revit-tablas")));
        }
        v
    }

    /// **Los DXF de todas las laminas** (para juntarlas en un PDF, cada
    /// pagina a su papel; Windows lo hace en `laminas_en_pdf`). Bloquea.
    pub fn laminas_revit(&self, ruta: String) -> Vec<String> {
        let raiz = self.ruta();
        let Some(l) = leido(raiz, Path::new(&ruta)) else {
            return Vec::new();
        };
        let mut m = None;
        laminas(&l)
            .into_iter()
            .filter_map(|(_, k)| dxf_de_vista(raiz, &l, k, &mut m))
            .map(|r| r.to_string_lossy().into_owned())
            .collect()
    }

    /// **Hace lo de una entrada del menu «Revit»** y devuelve el fichero que
    /// abrir (HTML, DXF o CSV). Bloquea (dibujar una vista tarda).
    pub fn hacer_revit(
        &self,
        ruta: String,
        que: String,
        indice: u32,
        textos: Arc<CatalogoDeTextos>,
    ) -> Result<String, ErrorNucleo> {
        let raiz = self.ruta();
        let l = leido(raiz, Path::new(&ruta)).ok_or_else(|| ErrorNucleo::Argumento {
            detalle: "este modelo no trae datos de Revit".into(),
        })?;
        let c = textos.catalogo();
        let dir = carpeta(raiz, &l.px3d);
        let mal = |clave: &str| ErrorNucleo::Argumento {
            detalle: crate::textos::texto(c, clave),
        };
        let escrito = |nombre: String, bytes: Vec<u8>| -> Result<String, ErrorNucleo> {
            let r = dir.join(nombre);
            std::fs::create_dir_all(&dir)?;
            std::fs::write(&r, bytes)?;
            Ok(r.to_string_lossy().into_owned())
        };
        match que.as_str() {
            "datos" | "propiedades" => {
                let d = l.datos.as_deref().ok_or_else(|| mal("revit-sin-datos"))?;
                let (html, nombre) = if que == "datos" {
                    (
                        Some(html_del_proyecto(c, &l, d)),
                        al_lado::nombre_de_archivo(&l.nombre, &c.t("revit-datos"), "html"),
                    )
                } else {
                    (
                        html_del_elemento(c, d, indice as usize),
                        al_lado::nombre_de_archivo(&l.nombre, &indice.to_string(), "html"),
                    )
                };
                escrito(
                    nombre,
                    html.ok_or_else(|| mal("revit-sin-datos"))?.into_bytes(),
                )
            }
            "nivel" => {
                let k = indice as usize;
                let (nivel, _) = l
                    .niveles
                    .get(k)
                    .ok_or_else(|| mal("revit-planta-sin-corte"))?;
                let ruta = dir.join(format!(
                    "v{REVISION_DE_VISTAS}-n{k}-{}",
                    al_lado::nombre_de_archivo(&l.nombre, nivel, "dxf")
                ));
                hecho_o(&ruta, || {
                    let m = modelo_de(&l.px3d)?;
                    let titulo = |n: &str, corte: f64| {
                        let mut a = fluent_bundle::FluentArgs::new();
                        a.set("nivel", n.to_string());
                        a.set("corte", format!("{corte:.2}"));
                        c.t_args("revit-planta-titulo", &a)
                    };
                    pindesk_bim::dibujo_vista::planta_de_nivel(&m, k, l.datos.as_deref(), &titulo)
                        .map(|(d, _)| d.into_bytes())
                })
                .map(|r| r.to_string_lossy().into_owned())
                .ok_or_else(|| mal("revit-planta-sin-corte"))
            }
            "tabla" => {
                let t = l
                    .tablas
                    .get(indice as usize)
                    .ok_or_else(|| mal("revit-sin-datos"))?;
                escrito(
                    al_lado::nombre_de_archivo(&l.nombre, &t.nombre, "csv"),
                    t.csv().into_bytes(),
                )
            }
            "vista" => {
                let mut m = None;
                dxf_de_vista(raiz, &l, indice as usize, &mut m)
                    .map(|r| r.to_string_lossy().into_owned())
                    .ok_or_else(|| mal("revit-vista-sin-dibujo"))
            }
            _ => Err(mal("revit-sin-datos")),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_modelo_sin_datos_de_revit_no_tiene_menu() {
        let raiz = std::env::temp_dir().join(format!("pindesk-mac-revit-{}", std::process::id()));
        std::fs::create_dir_all(&raiz).unwrap();
        let f = raiz.join("casa.rvt");
        std::fs::write(&f, b"no es un revit").unwrap();
        // Sin leer (no esta en la cache): nada.
        assert!(leido(&raiz, &f).is_none());
        assert_eq!(esc("<a&b>"), "&lt;a&amp;b&gt;");
        assert!(pagina("T", "x").contains("<h1>T</h1>"));
        let _ = std::fs::remove_dir_all(&raiz);
    }
}

/// Lo que dice un modelo de calculo de estructuras (`lector_estructural::ficha`,
/// en espanol) y su clave en el catalogo (Windows `revit_del_modelo.rs`).
const NOMBRES_ESTRUCTURALES: &[(&str, &str)] = &[
    ("Programa", "estructural-programa"),
    ("Unidades", "estructural-unidades"),
    ("Nudos", "estructural-nudos"),
    ("Vigas", "estructural-vigas"),
    ("Columnas", "estructural-columnas"),
    ("Arriostres", "estructural-arriostres"),
    ("Barras", "estructural-barras"),
    ("Enlaces", "estructural-enlaces"),
    ("Cables", "estructural-cables"),
    ("Tendones", "estructural-tendones"),
    ("Losas", "estructural-losas"),
    ("Muros", "estructural-muros"),
    ("Rampas", "estructural-rampas"),
    ("Áreas", "estructural-areas"),
    ("Sólidos", "estructural-solidos"),
    ("Apoyos", "estructural-apoyos"),
    ("Pisos", "estructural-pisos"),
    ("Niveles", "estructural-niveles"),
    ("Cargas", "estructural-cargas"),
    ("Avisos", "estructural-avisos"),
    ("Etiqueta", "estructural-etiqueta"),
    ("Sección", "estructural-seccion"),
    ("Forma", "estructural-forma"),
    ("Medidas", "estructural-medidas"),
    ("Medidas (aprox.)", "estructural-medidas-aprox"),
    ("Longitud", "estructural-longitud"),
    ("Nudo I", "estructural-nudo-i"),
    ("Nudo J", "estructural-nudo-j"),
    ("Nudo", "estructural-nudo"),
    ("Ángulo", "estructural-angulo"),
    ("Punto de inserción", "estructural-insercion"),
    ("Espesor", "estructural-espesor"),
    ("Superficie", "estructural-superficie"),
    ("Tipo de apoyo", "estructural-tipo-apoyo"),
    ("Restricciones", "estructural-restricciones"),
    ("Muelle", "estructural-muelle"),
];
fn nombres_estructurales(c: &Catalogo) -> std::collections::HashMap<String, String> {
    NOMBRES_ESTRUCTURALES
        .iter()
        .map(|(n, k)| (n.to_string(), c.t(k)))
        .collect()
}
