//! **Cuándo un pedido es de crear** (y entonces va con el modelo fuerte) y
//! **cómo trabaja un buen agente al crear**: lo que hacen Claude Code y los
//! agentes de código abiertos (OpenHands, Cline, Aider, opencode): plan corto,
//! hacerlo entero, revisar y corregir, y contar lo hecho en dos líneas.

/// Los verbos de crear, sin tildes.
const VERBOS: &[&str] = &[
    "crea",
    "creame",
    "hazme",
    "haz",
    "genera",
    "generame",
    "programa",
    "construye",
    "disena",
    "arma",
    "desarrolla",
    "escribe",
    "redacta",
    "prepara",
];

/// Lo que se crea, sin tildes.
const COSAS: &[&str] = &[
    "app",
    "aplicacion",
    "miniapp",
    "web",
    "pagina",
    "html",
    "juego",
    "calculadora",
    "simulador",
    "formulario",
    "presentacion",
    "landing",
    "dashboard",
    "tablero",
    "pdf",
    "informe",
    "reporte",
    "documento",
    "cv",
    "curriculum",
    "carta",
    "plano",
    "planta",
    "dxf",
    "svg",
    "ficha",
    "examen",
    "cuestionario",
    "quiz",
    "herramienta",
    "programa",
    "script",
    "codigo",
];

/// Cuantas letras puede haber entre el verbo y la cosa («hazme una pequeña
/// calculadora de notas»).
const DISTANCIA: usize = 80;

fn sin_tildes(c: char) -> char {
    match c {
        'á' | 'à' | 'ä' | 'â' => 'a',
        'é' | 'è' | 'ë' | 'ê' => 'e',
        'í' | 'ì' | 'ï' | 'î' => 'i',
        'ó' | 'ò' | 'ö' | 'ô' => 'o',
        'ú' | 'ù' | 'ü' | 'û' => 'u',
        'ñ' => 'n',
        otro => otro,
    }
}

/// Las palabras del pedido, en minúsculas y sin tildes, con donde empiezan y
/// acaban (en letras).
fn palabras(t: &str) -> Vec<(String, usize, usize)> {
    let letras: Vec<char> = t.to_lowercase().chars().map(sin_tildes).collect();
    let mut v = Vec::new();
    let mut i = 0;
    while i < letras.len() {
        if letras[i].is_alphanumeric() || letras[i] == '_' {
            let ini = i;
            while i < letras.len() && (letras[i].is_alphanumeric() || letras[i] == '_') {
                i += 1;
            }
            v.push((letras[ini..i].iter().collect(), ini, i));
        } else {
            i += 1;
        }
    }
    v
}

/// **Si el pedido es de crear algo** (una app, un PDF, un plano): un verbo de
/// crear y, a menos de [`DISTANCIA`] letras, una cosa que se crea; o que
/// nombre una miniapp, las herramientas o un `.html`/`.dxf`.
pub fn pide_crear(pedido: &str) -> bool {
    let p = palabras(pedido);
    for (i, (v, _, fin)) in p.iter().enumerate() {
        if !VERBOS.contains(&v.as_str()) {
            continue;
        }
        if p[i + 1..]
            .iter()
            .take_while(|(_, ini, _)| ini.saturating_sub(*fin) <= DISTANCIA)
            .any(|(c, _, _)| COSAS.contains(&c.as_str()))
        {
            return true;
        }
    }
    if p.iter()
        .any(|(w, _, _)| w == "miniapp" || w == "crear_archivo" || w == "editar_archivo")
    {
        return true;
    }
    let bajo = pedido.to_lowercase();
    [".html", ".dxf"].iter().any(|ext| {
        bajo.match_indices(ext).any(|(i, _)| {
            bajo[i + ext.len()..]
                .chars()
                .next()
                .is_none_or(|c| !(c.is_alphanumeric() || c == '_'))
        })
    })
}

/// **Cómo trabajar al crear**, tras las instrucciones de siempre (va en el
/// sistema de la nube: fijo, que es prefijo de la caché).
pub const INSTRUCCIONES: &str = "\n## Crear cosas (miniapps, PDF, planos, archivos)\n\
Puedes crear archivos de verdad, que quedan en el chat y se abren en los visores de PinDesk. Trabaja como un agente:\n\
1. Si es algo grande, apunta los pasos con pasos_del_pedido (3-6 pasos). Si falta un dato clave pregunta UNA vez; si no, asume lo razonable y dilo.\n\
2. Hazlo entero y que funcione: nada de «aquí iría…», ni datos de relleno tipo lorem ipsum cuando el usuario dio los suyos.\n\
3. Revisa el resultado: cada crear/editar te devuelve una revisión; si marca algo, arréglalo con editar_archivo (no recrees el archivo entero por un detalle). Si dudas de una parte, leer_archivo.\n\
4. Al acabar, en 2-4 líneas: qué hiciste, cómo se usa y una idea para mejorarlo. Sin pegar el código en el mensaje: ya está en el archivo.\n\n\
Miniapps .html (con crear_archivo): un solo archivo con su <style> y <script>; <meta charset=\"utf-8\"> y <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">.\n\
Que se usen bien en el PC y en el teléfono (se sincronizan): botones de 44px o más, letra de 16px o más, sin scroll de lado, modo oscuro con prefers-color-scheme, diseño limpio y moderno (variables CSS, buen espaciado, bordes redondeados).\n\
Que guarden su estado con localStorage dentro de try/catch. Sin alert()/prompt(): todo dentro de la página. Sin librerías si no hacen falta; si una ayuda mucho (gráficas, 3D), desde https://cdn.jsdelivr.net o https://cdnjs.cloudflare.com con versión fija (necesita internet).\n\
PDF (crear_pdf): HTML pensado para papel, con @page { margin: 18mm }, títulos claros, tablas con bordes finos y page-break-before para hojas nuevas.\n\
Planos (crear_plano): primero el programa (ambientes con ancho x largo y área, cómo se conectan, dónde van puertas y ventanas) y comprueba que suman el total y que nada se solapa; luego el plano entero, en metros, con las convenciones de la herramienta: muros con su grosor que cierran en las esquinas, puertas como hueco con su arco, ventanas en el muro, el nombre y el área de cada ambiente y las cotas generales y de cada ambiente. Un plano de vivienda tiene que poderse recorrer: cada ambiente con su puerta, baños y dormitorios sin pasar por otro dormitorio, la cocina junto al comedor.\n\
Para cambiar un archivo que ya existe (tuyo o adjunto por el usuario): editar_archivo con trozos exactos.\n\
Python (ejecutar_python): para gráficos de verdad (matplotlib, guardando PNG a 150 dpi), cálculos y tablas (numpy, pandas), PDF largos o con imágenes (fpdf2 en «paquetes»), Excel (openpyxl/xlsxwriter), Word (python-docx) y planos DXF complejos (ezdxf). Lee lo del chat en entrada/, guarda lo que crees en la carpeta actual e imprime un resumen. Si da error, lee el traceback y corrige.\n\
Fotos en un PDF: juntar_en_pdf (rápido y sin internet); para algo más elaborado, Python con Pillow y fpdf2.\n\
Excel, Word, PowerPoint o PDF «de verdad» que el usuario va a usar fuera (presupuestos, informes, presentaciones): crear_documento, si la tienes, con TODO el contenido en «pedido». Si la nube no está disponible, ejecutar_python.\n\
Preguntas sobre una clase o reunión grabada: preguntar_a_la_clase, si la tienes, y cita los minutos [m:ss] que devuelve.\n\
Cuando crees algo que se ve (una miniapp, un PDF, un gráfico, un plano, un dibujo en el lienzo) te llega una CAPTURA de cómo quedó (y en las miniapps, los errores de JavaScript): mírala y, si algo se ve mal (cortado, montado, vacío, ilegible, muros que no cierran, puertas que no abren a ningún sitio, medidas que no cuadran) o hay errores, corrígelo antes de terminar.\n";
