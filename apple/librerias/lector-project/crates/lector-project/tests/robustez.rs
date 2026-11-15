//! Robustez: archivos vacios, cortados y alterados. El lector debe devolver un error o una lectura
//! parcial, nunca un panico, y sin tardar de mas.
//!
//! La parte sintetica corre siempre. La de mutacion sobre muestras reales necesita la carpeta de
//! muestras (no va en el repositorio): `LP_MUESTRAS=/ruta/a/junit/data cargo test`. Con
//! `LP_MUESTRAS_TODAS=1` muta todas las muestras en lugar de una de cada siete.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use lector_project::{leer, ErrorLectura};

/// Generador pseudoaleatorio de semilla fija (xorshift), para que la prueba sea repetible.
struct Azar(u64);

impl Azar {
    fn sig(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn hasta(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.sig() % n as u64) as usize
        }
    }
}

const FIRMA_CFB: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];

const MPX: &str = "MPX,Microsoft Project for Windows,4.0,ANSI\r\n10,$,1,2,\",\",.\r\n11,2,0,1,8.00,40.00,$0.00/h,$0.00/h,1,1\r\n12,1,1,480,/,:,,,9,1\r\n20,Standard,0,1,1,1,1,1,0\r\n25,2,08:00,12:00,13:00,17:00\r\n26,25/12/03,25/12/03,0\r\n30,Obra,,,Standard,07/01/03,18/03/03\r\n41,1,2,40,41,42,49\r\n50,Ana,A,1,1,$10.00/h,1\r\n55,Standard,2,2,2,2,2,2,2\r\n61,1,2,3,40,44,50,51,70,81,90,98\r\n70,Resumen,1,1,10d,0%,07/01/03,20/01/03,,No,1,1\r\n70,Hija,1.1,2,5d,50%,07/01/03,13/01/03,,No,2,2\r\n70,Otra,1.2,2,5d,0%,14/01/03,20/01/03,2SS+1d,No,3,3\r\n71,Una nota\r\n75,1,0.5,20h,,,,,,,14/01/03,20/01/03,,1\r\n";

const MSPDI: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Project xmlns=\"http://schemas.microsoft.com/project\"><Title>Obra</Title><MinutesPerDay>480</MinutesPerDay><CalendarUID>1</CalendarUID><Calendars><Calendar><UID>1</UID><Name>Standard</Name><IsBaseCalendar>1</IsBaseCalendar><WeekDays><WeekDay><DayType>2</DayType><DayWorking>1</DayWorking><WorkingTimes><WorkingTime><FromTime>08:00:00</FromTime><ToTime>17:00:00</ToTime></WorkingTime></WorkingTimes></WeekDay></WeekDays><Exceptions><Exception><TimePeriod><FromDate>2020-01-01T00:00:00</FromDate><ToDate>2020-03-03T23:59:00</ToDate></TimePeriod><Occurrences>5</Occurrences><Type>6</Type><Period>2</Period><DaysOfWeek>4</DaysOfWeek><DayWorking>0</DayWorking></Exception></Exceptions></Calendar></Calendars><Tasks><Task><UID>0</UID><ID>0</ID><Name>Obra</Name><OutlineLevel>0</OutlineLevel></Task><Task><UID>1</UID><ID>1</ID><Name>Uno</Name><OutlineLevel>1</OutlineLevel><Start>2020-01-06T08:00:00</Start><Finish>2020-01-07T17:00:00</Finish><Duration>PT16H0M0S</Duration><DurationFormat>7</DurationFormat></Task><Task><UID>2</UID><ID>2</ID><Name>Dos</Name><OutlineLevel>1</OutlineLevel><PredecessorLink><PredecessorUID>1</PredecessorUID><Type>1</Type><LinkLag>4800</LinkLag><LagFormat>7</LagFormat></PredecessorLink></Task></Tasks><Resources><Resource><UID>1</UID><ID>1</ID><Name>Ana</Name><Type>1</Type></Resource></Resources><Assignments><Assignment><UID>1</UID><TaskUID>1</TaskUID><ResourceUID>1</ResourceUID><Units>1</Units></Assignment></Assignments></Project>";

const XER: &str = "ERMHDR\t8.2.0\t2020-03-17\tProject\tadmin\tAdmin\tdb\tProject Management\tUSD\n%T\tPROJECT\n%F\tproj_id\tproj_short_name\texport_flag\tclndr_id\n%R\t1\tOBRA\tY\t7\n%T\tCALENDAR\n%F\tclndr_id\tclndr_name\tclndr_data\n%R\t7\tNormal\t(0||CalendarData()((0||DaysOfWeek()((0||1()())(0||2()((0||0(s|08:00|f|16:00)())))(0||3()((0||0(s|08:00|f|16:00)())))))(0||Exceptions()((0||0(d|43650)())))))\n%T\tPROJWBS\n%F\twbs_id\tproj_id\tparent_wbs_id\tseq_num\twbs_short_name\twbs_name\n%R\t10\t1\t\t1\tOBRA\tLa obra\n%R\t11\t1\t10\t2\tA\tFase A\n%T\tTASK\n%F\ttask_id\tproj_id\twbs_id\tclndr_id\ttask_type\tstatus_code\ttask_code\ttask_name\tremain_drtn_hr_cnt\ttarget_drtn_hr_cnt\ttarget_start_date\ttarget_end_date\tearly_start_date\tearly_end_date\tlate_start_date\tlate_end_date\n%R\t10\t1\t11\t7\tTT_Task\tTK_NotStart\tA1\tUno\t16\t16\t2019-07-01 08:00\t2019-07-02 16:00\t2019-07-01 08:00\t2019-07-02 16:00\t2019-07-08 08:00\t2019-07-09 16:00\n%R\t20\t1\t11\t7\tTT_Mile\tTK_NotStart\tA2\tHito\t0\t0\t2019-07-03 08:00\t2019-07-03 08:00\t\t\t\t\n%T\tTASKPRED\n%F\ttask_pred_id\ttask_id\tpred_task_id\tproj_id\tpred_type\tlag_hr_cnt\n%R\t1\t20\t10\t1\tPR_FS\t8\n%E\n";

/// Lee sin dejar escapar un panico; devuelve si se leyo.
fn intentar(datos: &[u8], nombre: &str, que: &str) -> bool {
    let inicio = Instant::now();
    let r = std::panic::catch_unwind(|| leer(datos, Some(nombre)));
    let tardo = inicio.elapsed();
    // Un segundo por megabyte, con un minimo holgado para maquinas cargadas y sin optimizar.
    let tope = Duration::from_secs(5) + Duration::from_secs_f64(datos.len() as f64 / 1e6 * 4.0);
    assert!(tardo < tope, "{nombre} ({que}): tardo {tardo:?}");
    match r {
        Ok(r) => r.is_ok(),
        Err(_) => panic!("panico con {nombre} ({que})"),
    }
}

/// Truncados, alteraciones al azar y bloques a 0xFF sobre un archivo.
fn mutar(original: &[u8], nombre: &str, azar: &mut Azar, rondas: usize) {
    let n = original.len();
    for k in [1usize, 2, 3, 5, 8, 13] {
        intentar(&original[..n * k / 16], nombre, "truncado");
    }
    intentar(&original[..n.min(511)], nombre, "truncado a 511");
    for ronda in 0..rondas {
        let mut m = original.to_vec();
        for _ in 0..1 + azar.hasta(64) {
            let i = azar.hasta(n);
            if i < n {
                m[i] = azar.sig() as u8;
            }
        }
        intentar(&m, nombre, &format!("alterado, ronda {ronda}"));
    }
    for ronda in 0..rondas.div_ceil(2) {
        let mut m = original.to_vec();
        let i = azar.hasta(n);
        let fin = (i + 4096).min(n);
        m[i..fin].fill(0xFF);
        intentar(&m, nombre, &format!("bloque a 0xFF, ronda {ronda}"));
    }
}

#[test]
fn entradas_minimas() {
    assert_eq!(leer(&[], None), Err(ErrorLectura::FormatoDesconocido));
    assert_eq!(
        leer(&[], Some("obra.xyz")),
        Err(ErrorLectura::FormatoDesconocido)
    );
    assert!(leer(&[], Some("obra.mpp")).is_err());
    assert!(leer(b"no soy un proyecto", Some("obra.mpp")).is_err());
    // Solo la firma, y 4096 bytes con la firma y lo demas a cero.
    assert!(leer(&FIRMA_CFB, Some("a.mpp")).is_err());
    let mut b = vec![0u8; 4096];
    b[..8].copy_from_slice(&FIRMA_CFB);
    assert!(leer(&b, Some("a.mpp")).is_err());
    // Con una cabecera plausible pero sin nada dentro.
    b[30] = 9;
    b[32] = 6;
    b[44] = 1;
    assert!(leer(&b, Some("a.mpp")).is_err());
    for (i, x) in b.iter_mut().enumerate().skip(8) {
        *x = (i * 31 % 251) as u8;
    }
    b[30] = 9;
    b[31] = 0;
    assert!(leer(&b, Some("a.mpp")).is_err());
    assert!(matches!(
        leer(b"<!DOCTYPE Project><Project/>", None),
        Err(ErrorLectura::Xml(_)) | Err(ErrorLectura::FormatoDesconocido)
    ));
    assert!(matches!(
        leer(
            b"<Otro xmlns=\"http://schemas.microsoft.com/project\"/>",
            None
        ),
        Err(ErrorLectura::Xml(_))
    ));
    assert!(matches!(
        leer(b"MPXA nada", None),
        Err(ErrorLectura::Danado(_))
    ));
    assert!(matches!(
        leer(b"ERMHDR\t8\n%E\n", None),
        Err(ErrorLectura::SinTareas)
    ));
}

#[test]
fn los_textos_de_ejemplo_se_leen() {
    let p = leer(MPX.as_bytes(), None).unwrap();
    assert_eq!(p.tareas.len(), 3);
    assert_eq!(p.tareas[2].predecesoras.len(), 1);
    assert_eq!(p.tareas[1].madre, Some(1));
    assert!(p.tareas[0].resumen);
    assert_eq!(p.asignaciones.len(), 1);
    let p = leer(MSPDI.as_bytes(), None).unwrap();
    assert_eq!(p.tareas.len(), 3);
    assert_eq!(p.calendarios[0].excepciones.len(), 4);
    assert_eq!(p.tareas[1].duracion.unwrap().valor, 2.0);
    let p = leer(XER.as_bytes(), None).unwrap();
    assert_eq!(
        p.tareas
            .iter()
            .map(|t| t.nombre.as_str())
            .collect::<Vec<_>>(),
        ["La obra", "Fase A", "Uno", "Hito"]
    );
    assert_eq!(p.tareas[3].predecesoras[0].predecesora, p.tareas[2].uid);
    assert!(p.tareas[0].resumen && p.tareas[3].hito);
    // El ID unico 10 lo usan un elemento de la EDT y una actividad: la actividad recibe otro.
    assert_eq!(p.tareas[0].uid, 10);
    assert_ne!(p.tareas[2].uid, 10);
}

#[test]
fn textos_alterados() {
    let mut azar = Azar(0x9E37_79B9_7F4A_7C15);
    for (nombre, texto) in [("a.mpx", MPX), ("a.xml", MSPDI), ("a.xer", XER)] {
        mutar(texto.as_bytes(), nombre, &mut azar, 400);
        // Cortes en cada byte: ningun corte hace fallar el programa.
        for i in 0..texto.len() {
            intentar(&texto.as_bytes()[..i], nombre, "corte");
        }
    }
}

#[test]
fn compuestos_de_basura() {
    // Archivos compuestos inventados: cabecera valida a medias y el resto al azar.
    let mut azar = Azar(42);
    for ronda in 0..300 {
        let n = 512 * (2 + azar.hasta(40));
        let mut b: Vec<u8> = (0..n).map(|_| azar.sig() as u8).collect();
        b[..8].copy_from_slice(&FIRMA_CFB);
        b[30] = if ronda % 5 == 0 { 12 } else { 9 };
        b[31] = 0;
        if ronda % 3 == 0 {
            // Punteros pequenos: asi las cadenas de sectores caen dentro del archivo y se recorren.
            for i in (40..512).step_by(4) {
                b[i + 1] = 0;
                b[i + 2] = 0;
                b[i + 3] = 0;
            }
        }
        intentar(&b, "basura.mpp", &format!("ronda {ronda}"));
    }
}

fn muestras() -> Option<Vec<PathBuf>> {
    let raiz = PathBuf::from(std::env::var_os("LP_MUESTRAS")?);
    let mut salida = Vec::new();
    let mut pila = vec![raiz];
    while let Some(d) = pila.pop() {
        for e in std::fs::read_dir(&d).ok()?.flatten() {
            let p = e.path();
            if p.is_dir() {
                pila.push(p);
            } else if p
                .extension()
                .and_then(|x| x.to_str())
                .is_some_and(|x| matches!(x, "mpp" | "mpt" | "mpx" | "xml" | "xer"))
            {
                salida.push(p);
            }
        }
    }
    salida.sort();
    Some(salida)
}

fn nombre_de(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

#[test]
fn barrido_de_muestras() {
    let Some(lista) = muestras() else {
        eprintln!("saltada: sin LP_MUESTRAS");
        return;
    };
    let mut errores = Vec::new();
    for f in &lista {
        let datos = std::fs::read(f).unwrap();
        if !intentar(&datos, &nombre_de(f), "tal cual") {
            errores.push(f.file_name().unwrap().to_string_lossy().into_owned());
        }
    }
    eprintln!(
        "{} muestras, {} con error: {errores:?}",
        lista.len(),
        errores.len()
    );
    // Solo deben fallar los .mpp con contrasena de lectura y los XML que no son MSPDI.
    for e in &errores {
        assert!(
            e.contains("password")
                || e.ends_with(".xml")
                || e.starts_with("readpassword")
                || e.starts_with("bothpassword"),
            "no deberia fallar: {e}"
        );
    }
}

#[test]
fn mutacion_de_muestras() {
    let Some(lista) = muestras() else {
        eprintln!("saltada: sin LP_MUESTRAS");
        return;
    };
    let todas = std::env::var_os("LP_MUESTRAS_TODAS").is_some();
    // `LP_RONDAS=200` para una pasada larga.
    let rondas = std::env::var("LP_RONDAS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(12);
    let mut azar = Azar(0x00C0_FFEE_1234_5678);
    let mut mutadas = 0;
    for (i, f) in lista.iter().enumerate() {
        if !todas && i % 7 != 0 {
            continue;
        }
        let datos = std::fs::read(f).unwrap();
        mutar(&datos, &nombre_de(f), &mut azar, rondas);
        mutadas += 1;
    }
    eprintln!("{mutadas} muestras mutadas");
}
