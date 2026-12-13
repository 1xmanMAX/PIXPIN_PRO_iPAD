//! **El arnes del agente de punta a punta**, sin Windows: una app de mentira
//! (sus archivos, chats y ventanas) y un modelo con guion. Cada caso manda una
//! frase de verdad por todo el camino (al instante, el modelo, el registro,
//! los nombres, la pregunta de «Sí / No») y mira que la app hizo lo que
//! tenia que hacer, y nada mas.

use std::cell::RefCell;
use std::collections::VecDeque;

use pindesk_agente::app::{
    App, Archivo, Chat, Clase, DeCerca, Imagen, Mirada, Pantalla, Peticion, Seccion, Ventana,
};
use pindesk_agente::planificador::{
    self, Llamada, Mensaje, Modelo, Motivo, Opciones, Paso, Respuesta,
};
use pindesk_agente::registro::Herramienta;
use pindesk_agente::vista_precisa::{self as vp, Caja, Encaje, MapaAfin};
use pindesk_agente::{Agente, Dicho, Final, Pildora};
use pindesk_frase::fechas::{Momento, dias_de};
use serde_json::{Value, json};

// ---------------------------------------------------------------------------
// La app de mentira

struct AppFalsa {
    archivos: Vec<Archivo>,
    chats: Vec<Chat>,
    ventanas: Vec<Ventana>,
    apagadas: Vec<&'static str>,
    manejar: bool,
    hecho: Vec<Peticion>,
    /// Lo que se pidio ver de cerca.
    de_cerca: Vec<DeCerca>,
}

fn archivo(nombre: &str, chat: &str, cuando: i64) -> Archivo {
    Archivo {
        nombre: nombre.into(),
        ruta: format!(r"C:\PinDesk\{chat}\{nombre}"),
        chat_id: format!("id-{chat}"),
        chat: chat.into(),
        mensaje: format!("m-{nombre}"),
        cuando,
    }
}

fn chat(nombre: &str, cuando: i64) -> Chat {
    Chat {
        id: format!("id-{nombre}"),
        nombre: nombre.into(),
        cuando,
    }
}

impl AppFalsa {
    fn nueva() -> AppFalsa {
        AppFalsa {
            archivos: vec![
                archivo("Presupuesto obra.pdf", "Obra Lima", 10),
                archivo("Presupuesto obra.xlsx", "Obra Lima", 20),
                archivo("Plano primer piso.dwg", "Obra Lima", 30),
                archivo("Planos de la casa.pdf", "Casa Arequipa", 40),
                archivo("Tesis capitulo 2.docx", "Universidad", 50),
                archivo("Invoice March.pdf", "Mensajes guardados", 60),
            ],
            chats: vec![
                chat("Obra Lima", 5),
                chat("Casa Arequipa", 4),
                chat("Universidad", 3),
                chat("Prueba", 2),
                chat("Mensajes guardados", 1),
            ],
            ventanas: vec![
                Ventana {
                    id: 1,
                    titulo: "Planos de la casa.pdf".into(),
                    clase: Clase::Lector,
                    documento: Some(r"C:\PinDesk\Casa Arequipa\Planos de la casa.pdf".into()),
                },
                Ventana {
                    id: 2,
                    titulo: "Obra Lima".into(),
                    clase: Clase::Chat,
                    documento: None,
                },
                Ventana {
                    id: 3,
                    titulo: "Ajustes".into(),
                    clase: Clase::Ajustes,
                    documento: None,
                },
            ],
            apagadas: Vec::new(),
            manejar: true,
            hecho: Vec::new(),
            de_cerca: Vec::new(),
        }
    }

    /// La que se pidio sola (falla si se pidio otra cosa o mas).
    fn unica(&self) -> &Peticion {
        assert_eq!(self.hecho.len(), 1, "se pidio: {:?}", self.hecho);
        &self.hecho[0]
    }
}

/// Las secciones de Ajustes del PC (`ventana_ajustes::SECCIONES`).
const SECCIONES: &[(&str, &str)] = &[
    ("general", "General"),
    ("cuenta", "Cuenta"),
    ("captura", "Captura"),
    ("pinear", "Pinear"),
    ("tareas", "Tareas"),
    ("lienzo", "Lienzo"),
    ("voz", "Voz"),
    ("asistente", "Asistente"),
    ("atajos", "Atajos"),
    ("sincro", "Sincronizar"),
    ("apps", "Apps"),
    ("integraciones", "Integraciones"),
    ("apariencia", "Apariencia"),
    ("avanzado", "Avanzado"),
];

impl App for AppFalsa {
    fn ve(&self, f: &str) -> bool {
        !self.apagadas.contains(&f)
    }
    fn manejar(&self) -> bool {
        self.manejar
    }
    fn archivos(&self) -> Vec<Archivo> {
        self.archivos.clone()
    }
    fn chats(&self) -> Vec<Chat> {
        self.chats.clone()
    }
    fn ventanas(&self) -> Vec<Ventana> {
        self.ventanas.clone()
    }
    fn secciones(&self) -> Vec<Seccion> {
        SECCIONES
            .iter()
            .map(|(id, t)| Seccion {
                id: (*id).into(),
                titulo: (*t).into(),
            })
            .collect()
    }
    fn esquema(&self, h: &str) -> Option<Value> {
        // Lo obligatorio de las del asistente que se usan aqui.
        let req: &[&str] = match h {
            "anadir_tarea" => &["texto"],
            "nota_en_chat" => &["texto"],
            "quitar_tarea" => &["tarea"],
            "navegar_web" => return None,
            _ => &[],
        };
        Some(
            json!({"descripcion": format!("({h})"), "parametros": {"type": "object", "properties": {}, "required": req}}),
        )
    }
    fn ahora(&self) -> Momento {
        // Lunes 16 de noviembre de 2026, 15:20.
        Momento {
            dia: dias_de(2026, 11, 16),
            minuto: 15 * 60 + 20,
        }
    }
    fn hacer(&mut self, p: Peticion) -> Result<String, String> {
        let r = match &p {
            Peticion::Herramienta { nombre, args, .. } if nombre == "borrar_chat" => {
                let n = args["chat"].as_str().unwrap_or_default().to_string();
                self.chats.retain(|c| c.nombre != n);
                Ok(format!("Borrado «{n}»."))
            }
            Peticion::Herramienta { nombre, .. } if nombre == "consultar_tareas" => {
                Ok("Pendientes: Comprar pan (Inbox).".into())
            }
            Peticion::CerrarVentana(v) => {
                let id = v.id;
                self.ventanas.retain(|w| w.id != id);
                Ok(String::new())
            }
            _ => Ok("Hecho.".into()),
        };
        self.hecho.push(p);
        r
    }
    /// Una ventana de 2000×1200 con un PDF: su hoja 1 (1400×1980 unidades) a
    /// 0,25 px por unidad, desde (800, 100).
    fn mirar(&mut self, p: vp::Presupuesto) -> Result<Mirada, String> {
        let (w, h, _) = vp::medidas(2000, 1200, p);
        Ok(Mirada {
            rgba: vec![255; (w * h * 4) as usize],
            ancho: w,
            alto: h,
            ventana: (2000, 1200),
            titulo: "Planos de la casa.pdf".into(),
            encajes: vec![Encaje {
                documento: Some(r"C:\PinDesk\Casa Arequipa\Planos de la casa.pdf".into()),
                parte: Some(0),
                caja: Caja::nueva(0.0, 0.0, 1400.0, 1980.0),
                a_ventana: MapaAfin::escalar(0.25).luego(MapaAfin::mover(800.0, 100.0)),
            }],
            clave: 42,
        })
    }
    fn de_cerca(&mut self, z: &DeCerca) -> Result<Imagen, String> {
        self.de_cerca.push(z.clone());
        // Repintada: enseña justo lo pedido de la hoja.
        let en_ventana = match &z.en_capa {
            Some((e, k)) => e.a_ventana.caja(*k),
            None => z.en_ventana,
        };
        Ok(Imagen {
            bytes: vec![0xFF, 0xD8],
            mime: "image/jpeg".into(),
            ancho: z.ancho,
            alto: z.alto,
            fuente: if z.en_capa.is_some() {
                "repintada del documento".into()
            } else {
                "de la pantalla".into()
            },
            en_ventana,
        })
    }
    fn jpeg(&self, _rgba: &[u8], _w: u32, _h: u32) -> Result<(Vec<u8>, String), String> {
        Ok((vec![0xFF, 0xD8], "image/jpeg".into()))
    }
    /// Un apunte: indice, tema 3, tema 4 con sus ejercicios.
    fn paginas(&mut self, _ruta: &str) -> Result<Vec<String>, String> {
        Ok(vec![
            "Indice\nTema 3 ........ 2\nTema 4 ........ 3".into(),
            "Tema 3. Cimentaciones\nEjercicios\n1. Calcula la zapata.\n2. Calcula la viga.\n3. Calcula el muro.".into(),
            "Tema 4. Estructuras\nEjercicios\n1. Una losa.\n2. Una columna.".into(),
            "3. Calcula la carga de la losa de 5 m.\n4. Otra cosa.".into(),
        ])
    }
}

// ---------------------------------------------------------------------------
// El modelo con guion y la pildora

struct ModeloGuionado {
    guion: RefCell<VecDeque<Result<Respuesta, String>>>,
    /// Las herramientas que recibio en cada vuelta.
    vio: RefCell<Vec<Vec<String>>>,
    sistemas: RefCell<Vec<String>>,
}

impl ModeloGuionado {
    fn nuevo(guion: Vec<Result<Respuesta, String>>) -> ModeloGuionado {
        ModeloGuionado {
            guion: RefCell::new(guion.into()),
            vio: RefCell::default(),
            sistemas: RefCell::default(),
        }
    }
    fn vueltas(&self) -> usize {
        self.vio.borrow().len()
    }
}

impl Modelo for ModeloGuionado {
    fn completar(
        &self,
        sistema: &str,
        _mensajes: &[Mensaje],
        herramientas: &[Herramienta],
        al_texto: &mut dyn FnMut(&str),
    ) -> Result<Respuesta, String> {
        self.vio
            .borrow_mut()
            .push(herramientas.iter().map(|h| h.nombre.clone()).collect());
        self.sistemas.borrow_mut().push(sistema.to_string());
        let r = self
            .guion
            .borrow_mut()
            .pop_front()
            .unwrap_or_else(|| Ok(texto("(fin del guion)")));
        if let Ok(r) = &r {
            al_texto(&r.texto);
        }
        r
    }
}

fn texto(t: &str) -> Respuesta {
    Respuesta {
        texto: t.into(),
        llamadas: Vec::new(),
    }
}

fn llama(nombre: &str, args: Value) -> Respuesta {
    Respuesta {
        texto: String::new(),
        llamadas: vec![Llamada {
            id: format!("c-{nombre}"),
            nombre: nombre.into(),
            argumentos: args.to_string(),
        }],
    }
}

#[derive(Default)]
struct PildoraFalsa {
    respuestas: VecDeque<bool>,
    preguntas: Vec<Dicho>,
    pasos: Vec<Paso>,
}

impl Pildora for PildoraFalsa {
    fn confirmar(&mut self, p: &Dicho) -> bool {
        self.preguntas.push(p.clone());
        self.respuestas.pop_front().unwrap_or(false)
    }
    fn paso(&mut self, p: &Paso) {
        self.pasos.push(p.clone());
    }
}

/// Un banco: la app, el agente y lo hablado, para varios pedidos seguidos.
struct Banco {
    app: AppFalsa,
    agente: Agente,
    historial: Vec<Mensaje>,
    pildora: PildoraFalsa,
}

impl Banco {
    fn nuevo() -> Banco {
        Banco {
            app: AppFalsa::nueva(),
            agente: Agente::nuevo(),
            historial: Vec::new(),
            pildora: PildoraFalsa::default(),
        }
    }

    fn pedir(&mut self, t: &str, modelo: Option<&dyn Modelo>) -> Final {
        self.app.hecho.clear();
        planificador::turno(
            &mut self.agente,
            &mut self.app,
            modelo,
            &mut self.pildora,
            &mut self.historial,
            t,
            &Opciones::default(),
        )
    }

    /// Sin modelo: lo de al instante.
    fn rapido(&mut self, t: &str) -> Final {
        let f = self.pedir(t, None);
        assert_ne!(
            f.avisos.first().map(|d| d.clave),
            Some("agente-sin-modelo"),
            "«{t}» no se hizo al instante"
        );
        f
    }
}

fn abierto(p: &Peticion) -> &str {
    match p {
        Peticion::AbrirDocumento { archivo, .. } => &archivo.nombre,
        otra => panic!("se esperaba abrir un documento: {otra:?}"),
    }
}

fn herramienta(p: &Peticion) -> (&str, &Value, bool) {
    match p {
        Peticion::Herramienta {
            nombre,
            args,
            confirmado,
        } => (nombre, args, *confirmado),
        otra => panic!("se esperaba una herramienta: {otra:?}"),
    }
}

fn clave(f: &Final) -> &'static str {
    f.avisos.first().map(|d| d.clave).unwrap_or("")
}

// ---------------------------------------------------------------------------
// Los casos

/// Caso 1: El caso del dueño: «abre el PDF Presupuesto», al instante.
#[test]
fn caso_01_abre_el_pdf_presupuesto() {
    let mut b = Banco::nuevo();
    let f = b.rapido("abre el PDF Presupuesto");
    assert_eq!(f.motivo, Motivo::Rapido);
    assert_eq!(abierto(b.app.unica()), "Presupuesto obra.pdf");
    assert_eq!(clave(&f), "agente-abriendo");
    assert_eq!(f.avisos[0].arg("nombre"), Some("Presupuesto obra.pdf"));
}

/// Caso 2: Con una errata, mayusculas y la cortesia.
#[test]
fn caso_02_con_erratas_y_por_favor() {
    let mut b = Banco::nuevo();
    b.rapido("Oye, ábreme el pdf presupusto, por favor");
    assert_eq!(abierto(b.app.unica()), "Presupuesto obra.pdf");
}

/// Caso 3: El tipo dicho elige entre dos con el mismo nombre.
#[test]
fn caso_03_el_excel_del_presupuesto() {
    let mut b = Banco::nuevo();
    b.rapido("abre el excel del presupuesto");
    assert_eq!(abierto(b.app.unica()), "Presupuesto obra.xlsx");
}

/// Caso 4: Sin tipo, dos encajan: se pregunta cual y no se abre nada; «la
/// segunda» abre el segundo.
#[test]
fn caso_04_varios_y_luego_la_segunda() {
    let mut b = Banco::nuevo();
    let f = b.rapido("abre el documento presupuesto");
    assert!(b.app.hecho.is_empty());
    assert_eq!(clave(&f), "agente-varios");
    b.rapido("la segunda");
    assert!(abierto(b.app.unica()).starts_with("Presupuesto obra."));
    assert_eq!(b.agente.hallados.len(), 2);
}

/// Caso 5: Un archivo que no existe: un error claro, sin abrir nada.
#[test]
fn caso_05_archivo_que_no_existe() {
    let mut b = Banco::nuevo();
    let f = b.rapido("abre el PDF Factura del agua");
    assert!(b.app.hecho.is_empty());
    // Nunca un «no lo encuentro» a secas (Android 0.241): lo ultimo de ese
    // tipo, para que diga si es alguno.
    assert_eq!(clave(&f), "agente-nada-pero");
    assert_eq!(f.avisos[0].arg("oido"), Some("factura agua"));
}

/// Caso 6: «abre el chat Obra Lima».
#[test]
fn caso_06_abre_el_chat_obra_lima() {
    let mut b = Banco::nuevo();
    let f = b.rapido("abre el chat Obra Lima");
    assert!(matches!(b.app.unica(), Peticion::AbrirChat(c) if c.nombre == "Obra Lima"));
    assert_eq!(clave(&f), "agente-abriendo-chat");
}

/// Caso 7: El chat con una errata y sin decir «chat».
#[test]
fn caso_07_el_chat_con_errata_y_sin_decir_chat() {
    let mut b = Banco::nuevo();
    b.rapido("ve al chat obra lma");
    assert!(matches!(b.app.unica(), Peticion::AbrirChat(c) if c.nombre == "Obra Lima"));
    let mut b = Banco::nuevo();
    b.rapido("abre Casa Arequipa");
    assert!(matches!(b.app.unica(), Peticion::AbrirChat(c) if c.nombre == "Casa Arequipa"));
}

/// Caso 8: Un chat que no existe.
#[test]
fn caso_08_chat_que_no_existe() {
    let mut b = Banco::nuevo();
    let f = b.rapido("abre el chat Viaje a Cusco");
    assert!(b.app.hecho.is_empty());
    assert_eq!(clave(&f), "agente-no-encuentro-chat");
}

/// Caso 9: «crea una tarea mañana a las 9 llamar a Juan»: la fecha delante.
#[test]
fn caso_09_tarea_con_la_fecha_delante() {
    let mut b = Banco::nuevo();
    b.rapido("crea una tarea mañana a las 9 llamar a Juan");
    let (n, a, _) = herramienta(b.app.unica());
    assert_eq!(n, "anadir_tarea");
    assert_eq!(a["texto"], "Llamar a Juan");
    assert_eq!(a["fecha"], "mañana a las 9");
    let ahora = b.app.ahora();
    let m = pindesk_frase::fechas::interpretar(a["fecha"].as_str().unwrap(), ahora).unwrap();
    assert_eq!((m.dia, m.minuto), (ahora.dia + 1, 9 * 60));
}

/// Caso 10: La fecha detras, y «recuérdame».
#[test]
fn caso_10_tarea_con_la_fecha_detras_y_recuerdame() {
    let mut b = Banco::nuevo();
    b.rapido("apunta comprar pan para el viernes");
    let (n, a, _) = herramienta(b.app.unica());
    assert_eq!(
        (n, a["texto"].as_str()),
        ("anadir_tarea", Some("Comprar pan"))
    );
    assert_eq!(a["fecha"], "para el viernes");
    b.rapido("recuérdame llamar a Ana mañana a las 10");
    let (_, a, _) = herramienta(b.app.unica());
    assert_eq!(a["texto"], "Llamar a Ana");
    assert_eq!(a["fecha"], "mañana a las 10");
}

/// Caso 10b (Android `86b6da0d`): «… y llámame» pone el nivel de aviso de la
/// tarea al instante; sin pedirlo, no lleva nivel.
#[test]
fn caso_10b_tarea_con_llamame_lleva_su_nivel() {
    let mut b = Banco::nuevo();
    b.rapido("recuérdame llamar al banco mañana a las 9 y llámame");
    let (n, a, _) = herramienta(b.app.unica());
    assert_eq!(n, "anadir_tarea");
    assert_eq!(a["texto"], "Llamar al banco");
    assert_eq!(a["fecha"], "mañana a las 9");
    assert_eq!(a["nivel"], "llamada");
    b.rapido("apunta pagar la luz el viernes y avísame antes");
    let (_, a, _) = herramienta(b.app.unica());
    assert_eq!(a["nivel"], "escalonado");
    b.rapido("recuérdame llamar a Ana mañana a las 10");
    let (_, a, _) = herramienta(b.app.unica());
    assert!(a.get("nivel").is_none());
}

/// Caso 11: Una tarea sin fecha, en ingles.
#[test]
fn caso_11_add_a_task_in_english() {
    let mut b = Banco::nuevo();
    b.rapido("add a task buy milk");
    let (n, a, _) = herramienta(b.app.unica());
    assert_eq!((n, a["texto"].as_str()), ("anadir_tarea", Some("Buy milk")));
    assert!(a.get("fecha").is_none());
}

/// Caso 12: «busca planos de la casa»: la lista, sin abrir nada.
#[test]
fn caso_12_busca_planos_de_la_casa() {
    let mut b = Banco::nuevo();
    let f = b.rapido("busca planos de la casa");
    assert!(b.app.hecho.is_empty());
    assert_eq!(clave(&f), "agente-encontrados");
    assert!(
        f.avisos[0]
            .arg("lista")
            .unwrap()
            .contains("Planos de la casa.pdf")
    );
    assert_eq!(b.agente.hallados[0].nombre(), "Planos de la casa.pdf");
}

/// Caso 13: «busca presupuesto» y «el segundo»: abre el segundo de la lista.
#[test]
fn caso_13_busca_y_el_segundo() {
    let mut b = Banco::nuevo();
    b.rapido("busca presupuesto en mis archivos");
    assert_eq!(b.agente.hallados.len(), 2);
    let segundo = b.agente.hallados[1].nombre().to_string();
    b.rapido("el segundo");
    assert_eq!(abierto(b.app.unica()), segundo);
    // Y «ábrelo»: el primero.
    let primero = b.agente.hallados[0].nombre().to_string();
    b.rapido("ábrelo");
    assert_eq!(abierto(b.app.unica()), primero);
}

/// Caso 14: «el quinto» con dos encontrados: lo dice, sin abrir nada.
#[test]
fn caso_14_ordinal_fuera_de_rango() {
    let mut b = Banco::nuevo();
    b.rapido("busca presupuesto");
    let f = b.rapido("el quinto");
    assert!(b.app.hecho.is_empty());
    assert_eq!(clave(&f), "agente-fuera-de-rango");
}

/// Caso 15: Buscar en ingles.
#[test]
fn caso_15_search_in_english() {
    let mut b = Banco::nuevo();
    b.rapido("search for invoice");
    assert_eq!(b.agente.hallados[0].nombre(), "Invoice March.pdf");
    b.rapido("open the first one");
    assert_eq!(abierto(b.app.unica()), "Invoice March.pdf");
}

/// Caso 16: «ve a Ajustes de voz».
#[test]
fn caso_16_ve_a_ajustes_de_voz() {
    let mut b = Banco::nuevo();
    let f = b.rapido("ve a Ajustes de voz");
    assert!(matches!(b.app.unica(), Peticion::AbrirAjuste(s) if s.id == "voz"));
    assert_eq!(clave(&f), "agente-abriendo-ajuste");
}

/// Caso 17: Ajustes en ingles y por sinonimo.
#[test]
fn caso_17_open_voice_settings() {
    let mut b = Banco::nuevo();
    b.rapido("open voice settings");
    assert!(matches!(b.app.unica(), Peticion::AbrirAjuste(s) if s.id == "voz"));
    b.rapido("abre la configuración del tema");
    assert!(matches!(b.app.unica(), Peticion::AbrirAjuste(s) if s.id == "apariencia"));
}

/// Caso 18: Las pantallas: «abre las tareas», «open my gallery», «llévame a la
/// configuración».
#[test]
fn caso_18_pantallas() {
    for (t, p) in [
        ("abre las tareas", Pantalla::Tareas),
        ("Abre las tareas", Pantalla::Tareas),
        ("open my gallery", Pantalla::Galeria),
        ("llévame a la configuración, por favor", Pantalla::Ajustes),
        ("muéstrame mi horario", Pantalla::Horario),
        ("go to settings", Pantalla::Ajustes),
        ("abre mensajes guardados", Pantalla::Guardados),
    ] {
        let mut b = Banco::nuevo();
        b.rapido(t);
        assert_eq!(b.app.unica(), &Peticion::AbrirPantalla(p), "{t}");
    }
}

/// Caso 19: Una pantalla de una funcion oculta en esta edicion: dice que no esta.
#[test]
fn caso_19_pantalla_apagada_en_la_edicion() {
    let mut b = Banco::nuevo();
    b.app.apagadas.push("horario");
    let f = b.rapido("abre el horario");
    assert!(b.app.hecho.is_empty());
    assert_eq!(clave(&f), "agente-apagada-funcion");
    assert_eq!(f.avisos[0].arg("funcion"), Some("horario"));
}

/// Caso 20: «cierra» cierra la de delante; «cierra los Ajustes», esa.
#[test]
fn caso_20_cierra() {
    let mut b = Banco::nuevo();
    b.rapido("cierra");
    assert!(matches!(b.app.unica(), Peticion::CerrarVentana(v) if v.id == 1));
    b.rapido("cierra los ajustes");
    assert!(matches!(b.app.unica(), Peticion::CerrarVentana(v) if v.clase == Clase::Ajustes));
    b.rapido("close this");
    assert!(matches!(b.app.unica(), Peticion::CerrarVentana(v) if v.id == 2));
    let f = b.rapido("cierra");
    assert_eq!(clave(&f), "agente-sin-ventanas");
}

/// Caso 21: «ve a la página 12»: el documento del lector de delante.
#[test]
fn caso_21_ve_a_la_pagina_12() {
    let mut b = Banco::nuevo();
    b.rapido("ve a la página 12");
    match b.app.unica() {
        Peticion::AbrirDocumento {
            archivo, pagina, ..
        } => {
            assert_eq!(archivo.nombre, "Planos de la casa.pdf");
            assert_eq!(*pagina, Some(12));
        }
        p => panic!("{p:?}"),
    }
}

/// Caso 22: «¿qué tengo pendiente?» y el temporizador.
#[test]
fn caso_22_pendientes_y_temporizador() {
    let mut b = Banco::nuevo();
    let f = b.rapido("¿Qué tengo pendiente?");
    assert_eq!(herramienta(b.app.unica()).0, "consultar_tareas");
    assert_eq!(
        f.avisos[0].arg("texto"),
        Some("Pendientes: Comprar pan (Inbox).")
    );
    b.rapido("pon un temporizador de 10 minutos");
    let (n, a, _) = herramienta(b.app.unica());
    assert_eq!(n, "anadir_tarea");
    assert_eq!(a["fecha"], "hoy a las 15:30");
}

/// Caso 23: Lo que borra nunca va al instante: «borra el chat Prueba» va al
/// modelo, que lo pide; se pregunta y, con el «sí», se hace (una vez).
#[test]
fn caso_23_borrar_con_confirmacion_si() {
    let mut b = Banco::nuevo();
    b.pildora.respuestas.push_back(true);
    let m = ModeloGuionado::nuevo(vec![
        Ok(llama("borrar_chat", json!({"chat": "prueba"}))),
        Ok(texto("Listo, borré el chat Prueba.")),
    ]);
    let f = b.pedir("borra el chat Prueba", Some(&m));
    assert_eq!(b.pildora.preguntas.len(), 1);
    assert_eq!(b.pildora.preguntas[0].clave, "agente-preg-borrar-chat");
    assert_eq!(b.pildora.preguntas[0].arg("nombre"), Some("Prueba"));
    let (n, _, confirmado) = herramienta(b.app.unica());
    assert_eq!((n, confirmado), ("borrar_chat", true));
    assert_eq!(f.texto, "Listo, borré el chat Prueba.");
    assert_eq!(f.hechas, ["borrar_chat"]);
}

/// Caso 24: Con el «no»: no se hace, y aunque el modelo insista, tampoco
/// (paciente: la vuelta siguiente va sin herramientas).
#[test]
fn caso_24_borrar_con_confirmacion_no() {
    let mut b = Banco::nuevo();
    b.pildora.respuestas.push_back(false);
    let m = ModeloGuionado::nuevo(vec![
        Ok(llama("borrar_chat", json!({"chat": "Prueba"}))),
        Ok(llama("borrar_chat", json!({"chat": "Prueba"}))),
    ]);
    let f = b.pedir("borra el chat Prueba", Some(&m));
    assert_eq!(b.pildora.preguntas.len(), 1);
    assert!(b.app.hecho.is_empty());
    assert!(
        m.vio.borrow()[1].is_empty(),
        "la segunda vuelta va sin herramientas"
    );
    assert_eq!(f.motivo, Motivo::Listo);
    assert!(b.app.chats.iter().any(|c| c.nombre == "Prueba"));
}

/// Caso 25: El modelo abre por el nombre (una pregunta no va al instante), en una
/// pagina.
#[test]
fn caso_25_el_modelo_abre_en_una_pagina() {
    let mut b = Banco::nuevo();
    let m = ModeloGuionado::nuevo(vec![
        Ok(llama(
            "abrir_documento",
            json!({"nombre": "presupuesto de la obra", "tipo": "pdf", "pagina": 3}),
        )),
        Ok(texto("Abierto en la página 3.")),
    ]);
    let f = b.pedir(
        "¿me abres el presupuesto de la obra en la página 3?",
        Some(&m),
    );
    match b.app.unica() {
        Peticion::AbrirDocumento {
            archivo, pagina, ..
        } => assert_eq!(
            (archivo.nombre.as_str(), *pagina),
            ("Presupuesto obra.pdf", Some(3))
        ),
        p => panic!("{p:?}"),
    }
    assert_eq!(f.texto, "Abierto en la página 3.");
    // Lo que se le ofrecio: pocas, con abrir_documento y «más acciones».
    let vio = &m.vio.borrow()[0];
    assert!(vio.contains(&"abrir_documento".to_string()));
    assert!(vio.contains(&"mas_acciones".to_string()));
    assert!(vio.len() <= 40, "{} herramientas", vio.len());
}

/// Caso 26: El modelo con un nombre que no esta: el fallo vuelve al modelo y se
/// dice; no lo intenta otra vez.
#[test]
fn caso_26_el_modelo_y_un_archivo_que_no_esta() {
    let mut b = Banco::nuevo();
    let m = ModeloGuionado::nuevo(vec![
        Ok(llama(
            "abrir_documento",
            json!({"nombre": "contrato alquiler"}),
        )),
        Ok(texto("")),
    ]);
    let f = b.pedir("¿puedes abrirme el contrato de alquiler?", Some(&m));
    assert!(b.app.hecho.is_empty());
    assert_eq!(m.vueltas(), 2);
    assert!(m.vio.borrow()[1].is_empty());
    // El modelo no dijo nada: el fallo se ve igual.
    assert_eq!(clave(&f), "agente-no-encuentro-archivo");
}

/// Caso 27: Mandar un mensaje a un chat (no pregunta) por el modelo.
#[test]
fn caso_27_manda_un_mensaje_al_chat() {
    let mut b = Banco::nuevo();
    let m = ModeloGuionado::nuevo(vec![
        Ok(llama(
            "nota_en_chat",
            json!({"texto": "llego tarde", "chat": "Obra Lima"}),
        )),
        Ok(texto("Escrito en Obra Lima.")),
    ]);
    b.pedir("escribe en Obra Lima que llego tarde", Some(&m));
    let (n, a, c) = herramienta(b.app.unica());
    assert_eq!(
        (n, a["chat"].as_str(), c),
        ("nota_en_chat", Some("Obra Lima"), false)
    );
    assert!(b.pildora.preguntas.is_empty());
}

/// Caso 28: Lo obligatorio que falta no llega a la app.
#[test]
fn caso_28_falta_un_dato() {
    let mut b = Banco::nuevo();
    let m = ModeloGuionado::nuevo(vec![
        Ok(llama("nota_en_chat", json!({"chat": "Obra Lima"}))),
        Ok(texto("¿Qué escribo?")),
    ]);
    let f = b.pedir("escribe en Obra Lima", Some(&m));
    assert!(b.app.hecho.is_empty());
    assert_eq!(f.texto, "¿Qué escribo?");
}

/// Caso 29: Con «Dejar que el agente maneje la app» apagado: pulsar no se ofrece,
/// y si el modelo lo pide igual, se dice que encender.
#[test]
fn caso_29_manejar_apagado() {
    let mut b = Banco::nuevo();
    b.app.manejar = false;
    let m = ModeloGuionado::nuevo(vec![
        Ok(llama("pulsar_elemento", json!({"elemento": "n3"}))),
        Ok(texto("No puedo pulsar: está apagado.")),
    ]);
    let f = b.pedir("pulsa el botón de compartir", Some(&m));
    assert!(!m.vio.borrow()[0].contains(&"pulsar_elemento".to_string()));
    assert!(m.sistemas.borrow()[0].contains("Dejar que el agente maneje la app"));
    assert!(b.app.hecho.is_empty());
    assert!(f.avisos.iter().any(|d| d.clave == "agente-apagado-manejar"));
}

/// Caso 30: Una funcion oculta (restringida): sus acciones ni se ofrecen y el
/// modelo sabe por que.
#[test]
fn caso_30_restringida_sin_horario_ni_anki() {
    let mut b = Banco::nuevo();
    b.app.apagadas = vec!["horario", "anki"];
    let m = ModeloGuionado::nuevo(vec![Ok(llama("mas_acciones", json!({}))), Ok(texto("ok"))]);
    b.pedir("¿qué clases tengo el lunes en el horario?", Some(&m));
    for vuelta in m.vio.borrow().iter() {
        assert!(
            !vuelta
                .iter()
                .any(|n| n.contains("clase") || n.contains("anki") || n == "consultar_horario")
        );
    }
    // Tras «más acciones», todas las que se pueden.
    assert!(m.vio.borrow()[1].len() > m.vio.borrow()[0].len());
    assert!(m.sistemas.borrow()[0].contains("consultar_horario (función «horario»)"));
}

/// Caso 31: Un fallo del modelo (la red) se dice, no se calla.
#[test]
fn caso_31_falla_el_modelo() {
    let mut b = Banco::nuevo();
    let m = ModeloGuionado::nuevo(vec![Err("sin conexión con DeepSeek".into())]);
    let f = b.pedir("¿qué es un pórtico?", Some(&m));
    assert_eq!(f.motivo, Motivo::Error);
    assert_eq!(clave(&f), "agente-no-pude");
    assert_eq!(f.avisos[0].arg("motivo"), Some("sin conexión con DeepSeek"));
}

/// Caso 32: Sin modelo (sin clave ni cuenta), lo que no es comun lo dice.
#[test]
fn caso_32_sin_modelo() {
    let mut b = Banco::nuevo();
    let f = b.pedir("resume lo que hablamos ayer", None);
    assert_eq!(clave(&f), "agente-sin-modelo");
}

/// Caso 33: Con tope de vueltas.
#[test]
fn caso_33_tope_de_vueltas() {
    let mut b = Banco::nuevo();
    let guion = (0..10)
        .map(|_| Ok(llama("ventanas_abiertas", json!({}))))
        .collect();
    let m = ModeloGuionado::nuevo(guion);
    let f = b.pedir("¿qué ventanas tengo?", Some(&m));
    assert_eq!(m.vueltas(), planificador::MAX_PASOS);
    assert_eq!(f.motivo, Motivo::Limite);
    assert!(f.avisos.iter().any(|d| d.clave == "agente-limite"));
}

/// Caso 34: Dos ordenes en una, crear algo nuevo y borrar: al modelo, no al
/// instante.
#[test]
fn caso_34_lo_que_no_va_al_instante() {
    for t in [
        "abre las tareas y luego busca el plano",
        "abre un lienzo nuevo",
        "borra el chat Prueba",
        "quita la tarea comprar pan",
        "cierra los pines",
        "busca vuelos a Cusco en internet",
    ] {
        let mut b = Banco::nuevo();
        let f = b.pedir(t, None);
        assert_eq!(
            clave(&f),
            "agente-sin-modelo",
            "«{t}» no debia ir al instante"
        );
        assert!(b.app.hecho.is_empty());
    }
}

/// Caso 35: Los argumentos rotos se dicen al modelo, que lo arregla.
#[test]
fn caso_35_json_roto() {
    let mut b = Banco::nuevo();
    let mut roto = llama("abrir_chat", json!({}));
    roto.llamadas[0].argumentos = "{nombre: Obra".into();
    let m = ModeloGuionado::nuevo(vec![
        Ok(roto),
        Ok(llama("abrir_chat", json!({"nombre": "Obra Lima"}))),
        Ok(texto("Abierto.")),
    ]);
    let f = b.pedir("¿me llevas al chat de la obra de Lima?", Some(&m));
    assert!(matches!(b.app.unica(), Peticion::AbrirChat(c) if c.nombre == "Obra Lima"));
    assert_eq!(f.texto, "Abierto.");
}

/// Caso 36: El modelo pregunta cual de varios y luego abre el elegido («el PDF»).
#[test]
fn caso_36_varios_por_el_modelo_y_luego_el_pdf() {
    let mut b = Banco::nuevo();
    let m = ModeloGuionado::nuevo(vec![
        Ok(llama("abrir_documento", json!({"nombre": "presupuesto"}))),
        Ok(texto("Hay dos: el PDF y el Excel. ¿Cuál?")),
        Ok(llama("abrir_encontrado", json!({"cual": "el PDF"}))),
        Ok(texto("Abierto el PDF.")),
    ]);
    let f = b.pedir("¿abres el presupuesto?", Some(&m));
    assert!(b.app.hecho.is_empty());
    assert_eq!(f.texto, "Hay dos: el PDF y el Excel. ¿Cuál?");
    b.pedir("¿el PDF?", Some(&m));
    assert_eq!(abierto(b.app.unica()), "Presupuesto obra.pdf");
}

/// Caso 37: En ingles por el modelo: «open the chat Obra Lima» va al instante;
/// «delete the chat Prueba» pregunta.
#[test]
fn caso_37_english() {
    let mut b = Banco::nuevo();
    b.rapido("open the chat Obra Lima");
    assert!(matches!(b.app.unica(), Peticion::AbrirChat(c) if c.nombre == "Obra Lima"));
    b.pildora.respuestas.push_back(true);
    let m = ModeloGuionado::nuevo(vec![
        Ok(llama("borrar_chat", json!({"chat": "Prueba"}))),
        Ok(texto("Deleted.")),
    ]);
    let f = b.pedir("delete the chat Prueba", Some(&m));
    assert_eq!(b.pildora.preguntas.len(), 1);
    assert_eq!(herramienta(b.app.unica()).0, "borrar_chat");
    assert_eq!(f.texto, "Deleted.");
}

/// Caso 38: La pildora ve lo que va pasando: lo que hace y como acabo.
#[test]
fn caso_38_los_pasos_se_ven() {
    let mut b = Banco::nuevo();
    b.rapido("abre el chat Obra Lima");
    assert!(
        b.pildora
            .pasos
            .contains(&Paso::Haciendo("abrir_chat".into()))
    );
    assert!(b.pildora.pasos.contains(&Paso::Hecho {
        accion: "abrir_chat".into(),
        ok: true
    }));
}

/// Caso 39: Lo hablado se recuerda (el modelo ve lo hecho al instante) y no crece
/// sin fin.
#[test]
fn caso_39_el_historial() {
    let mut b = Banco::nuevo();
    for _ in 0..20 {
        b.rapido("abre las tareas");
    }
    assert!(b.historial.len() <= Opciones::default().memoria);
    assert_eq!(b.historial[0].rol, pindesk_agente::Rol::Usuario);
}

/// Caso 40: Cada clave que dice el agente esta en los 14 idiomas, con las mismas
/// variables que en español.
#[test]
fn caso_40_las_claves_estan_en_los_14_idiomas() {
    let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../pindesk-store/i18n");
    let mut idiomas = 0;
    let variables = |linea: &str| -> Vec<String> {
        let mut v: Vec<String> = linea
            .split("{ $")
            .skip(1)
            .filter_map(|t| t.split(' ').next().map(String::from))
            .collect();
        v.sort();
        v.dedup();
        v
    };
    let leer = |idioma: &str| std::fs::read_to_string(raiz.join(idioma).join("main.ftl")).unwrap();
    let es = leer("es-ES");
    for e in std::fs::read_dir(&raiz).unwrap() {
        let e = e.unwrap();
        let ftl = std::fs::read_to_string(e.path().join("main.ftl")).unwrap();
        idiomas += 1;
        for c in pindesk_agente::CLAVES {
            let buscar = |t: &str| {
                t.lines()
                    .find(|l| l.starts_with(&format!("{c} =")))
                    .map(str::to_string)
            };
            let l = buscar(&ftl).unwrap_or_else(|| panic!("falta «{c}» en {}", e.path().display()));
            assert_eq!(
                variables(&l),
                variables(&buscar(&es).unwrap()),
                "{c} en {:?}",
                e.file_name()
            );
        }
    }
    assert_eq!(idiomas, 14);
}

/// Caso 41: **El camino de abrir de Windows, mirado en su codigo**: el agente
/// abre un archivo de un chat con el pedido `abrir` de tipo `adjunto`, y ese
/// pedido llama a la MISMA funcion que el chat al tocar la burbuja
/// (`ventana_chat::abrir_el_mensaje`), en el hilo principal.
#[test]
// Lee el codigo de la app de Windows (`apps/pindesk`), que en el Mac no esta.
#[cfg_attr(not(windows), ignore = "lee la app de Windows")]
fn caso_41_windows_abre_como_el_chat() {
    let app_rs = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../apps/pindesk/src/agente_global/app.rs");
    let pedidos_rs =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/pindesk/src/pedidos.rs");
    let app = std::fs::read_to_string(app_rs).unwrap();
    let pedidos = std::fs::read_to_string(pedidos_rs).unwrap();
    // El lado del agente: AbrirDocumento → el pedido «adjunto» por el canal.
    let i = app
        .find("Peticion::AbrirDocumento")
        .expect("app.rs hace AbrirDocumento");
    let trozo = &app[i..(i + 1500).min(app.len())];
    assert!(trozo.contains(r#""tipo": "adjunto""#), "{trozo}");
    assert!(trozo.contains("self.mandar("), "{trozo}");
    // El lado de la app: «adjunto» → la funcion del chat.
    let j = pedidos
        .find("Que::Adjunto {")
        .expect("pedidos.rs atiende Que::Adjunto");
    let rama = &pedidos[j..(j + 1200).min(pedidos.len())];
    assert!(
        rama.contains("crate::ventana_chat::abrir_el_mensaje("),
        "{rama}"
    );
    let chat = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../apps/pindesk/src/ventana_chat.rs"),
    )
    .unwrap();
    // Y el chat abre sus burbujas con esa misma: tocar una burbuja es
    // `abrir_mensaje`, que llama a `abrir_el_mensaje`.
    assert!(chat.contains("pub(crate) fn abrir_el_mensaje("));
    let k = chat
        .find("\nfn abrir_mensaje(")
        .expect("el chat abre sus burbujas");
    let cuerpo = &chat[k..(k + 600).min(chat.len())];
    assert!(cuerpo.contains("abrir_el_mensaje(ubicacion"), "{cuerpo}");
}

/// Caso 42: **Ver con precisión** (Android `f581008e`): con un modelo que ve,
/// la captura va a su medida y apuntada; acercar repinta del documento con el
/// mapa a la captura, y marcar por los píxeles de una zona llega a la hoja
/// en su sitio (anotar_documento con la zona en fracciones de la hoja).
#[test]
fn caso_42_ver_acercar_y_marcar_por_coordenadas() {
    let mut b = Banco::nuevo();
    // Lo que va con el pedido: la captura a la medida de DeepSeek.
    let (jpeg, mime, nueva) = vp::preparar(&mut b.app, vp::DEEPSEEK, false).expect("se mira");
    assert_eq!(
        (jpeg.as_slice(), mime.as_str()),
        (&[0xFF, 0xD8][..], "image/jpeg")
    );
    assert!(nueva.ancho > 1024 && (nueva.ancho as u64 * nueva.alto as u64) <= vp::DEEPSEEK.pixeles);
    let escala = nueva.escala;
    let m = ModeloGuionado::nuevo(vec![
        // La hoja va de x 800 a 1150 de la ventana: el centro de su cuarto de
        // arriba a la izquierda, en px de la captura.
        Ok(llama(
            "acercar",
            json!({"x": 850.0 * escala, "y": 150.0 * escala, "ancho": 100.0 * escala, "alto": 100.0 * escala}),
        )),
        Ok(llama(
            "marcar_en_imagen",
            json!({"forma": "circulo", "desde": "zona:Z1", "cx": 100, "cy": 100, "radio": 20, "texto": "pegatina"}),
        )),
        Ok(texto("Marcada la pegatina.")),
    ]);
    let o = Opciones {
        ve_imagenes: true,
        presupuesto: vp::DEEPSEEK,
        adjunto: Some((jpeg, mime)),
        captura: Some(nueva),
        ..Opciones::default()
    };
    b.app.hecho.clear();
    let f = planificador::turno(
        &mut b.agente,
        &mut b.app,
        Some(&m),
        &mut b.pildora,
        &mut b.historial,
        "mira la pegatina del procesador y rodéala",
        &o,
    );
    assert_eq!(f.texto, "Marcada la pegatina.");
    // Se le ofrecieron las de mirar y se le dijo como.
    assert!(m.vio.borrow()[0].contains(&"acercar".to_string()));
    assert!(m.sistemas.borrow()[0].contains("acercar_cuadrantes"));
    // El pedido llevo el sistema de coordenadas de la captura.
    assert!(
        b.historial[0].texto.contains("Captura C1"),
        "{}",
        b.historial[0].texto
    );
    assert!(b.historial[0].texto.contains("la página 1 ocupa"));
    // Acercar pidio repintar del documento: la caja de la hoja 200..600 a lo
    // ancho y 200..600 a lo alto (100 px de ventana son 400 unidades).
    let z = &b.app.de_cerca[0];
    let (e, k) = z.en_capa.as_ref().expect("repintada de la hoja");
    assert_eq!(e.parte, Some(0));
    assert!(
        (k.x0 - 200.0).abs() < 0.5 && (k.x1 - 600.0).abs() < 0.5,
        "{k:?}"
    );
    assert!(z.ancho > 100, "de cerca, mas grande: {}", z.ancho);
    // La respuesta de acercar trae la imagen.
    let res = b
        .historial
        .iter()
        .find(|m| m.de_llamada.as_deref() == Some("c-acercar"))
        .unwrap();
    assert!(res.texto.contains("Zona Z1"), "{}", res.texto);
    assert_eq!(res.imagenes.len(), 1);
    // Marcar: anotar_documento en la hoja 1, con la zona en fracciones.
    let (nombre, args, _) = herramienta(b.app.unica());
    assert_eq!(nombre, "anotar_documento");
    assert_eq!(args["tipo"], "encerrar");
    assert_eq!(args["pagina"], 1);
    assert_eq!(args["nota"], "pegatina");
    let zona: Vec<f64> = args["zona"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap())
        .collect();
    // El centro de la zona (su pixel 100, 100) es el de lo acercado: la hoja
    // en (400·(100/w)…): cae dentro de 200..600 / 1400 a lo ancho.
    let cx = zona[0] + zona[2] / 2.0;
    assert!(cx > 200.0 / 1400.0 && cx < 600.0 / 1400.0, "{zona:?}");
    assert!(zona[2] > 0.0 && zona[2] < 0.2);
}

/// Caso 43: Sin vision no se ofrecen; marcar sin documento delante, o fuera
/// de la hoja, se dice y no se anota nada.
#[test]
fn caso_43_mirar_sin_vision_o_fuera_del_documento() {
    let mut b = Banco::nuevo();
    let m = ModeloGuionado::nuevo(vec![Ok(texto("No puedo ver."))]);
    b.pedir("mira la pantalla", Some(&m));
    for n in [
        "ver_pantalla",
        "acercar",
        "acercar_cuadrantes",
        "marcar_en_imagen",
    ] {
        assert!(
            !m.vio.borrow()[0].contains(&n.to_string()),
            "{n} sin vision"
        );
    }
    // Con vision: marcar fuera de la hoja (arriba a la izquierda de la
    // ventana) no anota.
    let (jpeg, mime, nueva) = vp::preparar(&mut b.app, vp::CLAUDE, true).unwrap();
    assert!(nueva.rejilla.is_some());
    let m = ModeloGuionado::nuevo(vec![
        Ok(llama(
            "marcar_en_imagen",
            json!({"forma": "rectangulo", "x": 5, "y": 5, "ancho": 20, "alto": 20}),
        )),
        Ok(texto("")),
    ]);
    let o = Opciones {
        ve_imagenes: true,
        adjunto: Some((jpeg, mime)),
        captura: Some(nueva),
        ..Opciones::default()
    };
    b.app.hecho.clear();
    planificador::turno(
        &mut b.agente,
        &mut b.app,
        Some(&m),
        &mut b.pildora,
        &mut b.historial,
        "marca eso",
        &o,
    );
    assert!(b.app.hecho.is_empty(), "{:?}", b.app.hecho);
    let res = b
        .historial
        .iter()
        .rev()
        .find(|m| m.de_llamada.is_some())
        .unwrap();
    assert!(
        res.texto.contains("no cae sobre el documento"),
        "{}",
        res.texto
    );
    // Y una celda que no existe en la rejilla, tampoco.
    let a = b
        .agente
        .que_marcar(&json!({"forma": "circulo", "celda": "Z99"}));
    assert!(a.unwrap_err().contains("no existe"));
}

/// Caso 44 (Android 0.241, `BuscarDipsikTest`): «busca el paper de dipsik en
/// guardados» con «DeepSeek-R1.pdf» en Mensajes guardados: lo encuentra por
/// como suena, y abrirlo dice lo entendido.
#[test]
fn caso_44_el_paper_de_dipsik() {
    let mut b = Banco::nuevo();
    b.app.archivos.push(archivo(
        "DeepSeek-R1 Incentivizing Reasoning.pdf",
        "Mensajes guardados",
        70,
    ));
    // Al instante: lo mas parecido, dicho, y «el primero» lo abre.
    let f = b.rapido("busca el paper de dipsik en guardados");
    assert!(b.app.hecho.is_empty());
    assert_eq!(clave(&f), "agente-entendi-lo-abro", "{:?}", f.avisos);
    assert_eq!(
        f.avisos[0].arg("nombre"),
        Some("DeepSeek-R1 Incentivizing Reasoning.pdf")
    );
    b.rapido("ábrelo");
    assert_eq!(
        abierto(b.app.unica()),
        "DeepSeek-R1 Incentivizing Reasoning.pdf"
    );
    // Abrirlo de una vez: «Entendí «dipsik»: abro…».
    let mut b = Banco::nuevo();
    b.app.archivos.push(archivo(
        "DeepSeek-R1 Incentivizing Reasoning.pdf",
        "Mensajes guardados",
        70,
    ));
    let m = ModeloGuionado::nuevo(vec![
        Ok(llama(
            "abrir_documento",
            json!({"nombre": "el paper de dipsik"}),
        )),
        Ok(texto("")),
    ]);
    let f = b.pedir("abre el paper de dipsik", Some(&m));
    assert_eq!(
        abierto(b.app.unica()),
        "DeepSeek-R1 Incentivizing Reasoning.pdf"
    );
    assert!(f.avisos.is_empty(), "{:?}", f.avisos);
    // Al modelo se le dice lo oido, para que lo cuente.
    assert!(
        b.historial
            .iter()
            .any(|m| m.de_llamada.is_some() && m.texto.contains("lo oído fue «dipsik»"))
    );
}

/// Caso de estudio: «búscame el ejercicio 3 del tema 4» abre la página, al
/// instante, y no el ejercicio 3 del tema 3 ni el índice.
#[test]
fn caso_estudio_busca_el_ejercicio_del_tema() {
    let mut b = Banco::nuevo();
    let f = b.rapido("búscame el ejercicio 3 del tema 4");
    match b.app.unica() {
        Peticion::AbrirDocumento {
            archivo, pagina, ..
        } => {
            assert_eq!(archivo.nombre, "Planos de la casa.pdf");
            assert_eq!(*pagina, Some(4));
        }
        otra => panic!("se esperaba abrir: {otra:?}"),
    }
    assert_eq!(clave(&f), "agente-texto", "{:?}", f.avisos);
}
