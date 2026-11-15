//! El modelo de salida: lo mismo para todos los formatos.
//!
//! Convenciones (docs/formato-project/12-modelo-de-salida.md): las referencias van por ID unico;
//! «sin valor» es `None`, nunca cero ni cadena vacia; las duraciones conservan la unidad del archivo;
//! porcentajes de 0 a 100; tasas por hora; semanas de lunes a domingo.

use crate::tiempo::{Fecha, FechaHora};

/// De que formato salio el proyecto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origen {
    Mpp8,
    Mpp9,
    Mpp12,
    Mpp14,
    Mspdi,
    Mpx,
    Xer,
}

impl Origen {
    /// El texto que espera la app.
    pub fn texto(self) -> &'static str {
        match self {
            Origen::Mpp8 => "MSP 8",
            Origen::Mpp9 => "MSP 9",
            Origen::Mpp12 => "MSP 12",
            Origen::Mpp14 => "MSP 14",
            Origen::Mspdi => "MSPDI",
            Origen::Mpx => "MPX",
            Origen::Xer => "P6 XER",
        }
    }
}

/// Unidad de una duracion. Las «T» son transcurridas (tiempo de reloj).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Unidad {
    Minutos,
    Horas,
    Dias,
    Semanas,
    Meses,
    Anios,
    Porcentaje,
    MinutosT,
    HorasT,
    DiasT,
    SemanasT,
    MesesT,
    AniosT,
    PorcentajeT,
}

impl Unidad {
    pub fn transcurrida(self) -> bool {
        matches!(
            self,
            Unidad::MinutosT
                | Unidad::HorasT
                | Unidad::DiasT
                | Unidad::SemanasT
                | Unidad::MesesT
                | Unidad::AniosT
                | Unidad::PorcentajeT
        )
    }

    pub fn es_porcentaje(self) -> bool {
        matches!(self, Unidad::Porcentaje | Unidad::PorcentajeT)
    }

    /// Abreviatura estable para el JSON.
    pub fn sigla(self) -> &'static str {
        match self {
            Unidad::Minutos => "min",
            Unidad::Horas => "h",
            Unidad::Dias => "d",
            Unidad::Semanas => "sem",
            Unidad::Meses => "mes",
            Unidad::Anios => "a",
            Unidad::Porcentaje => "%",
            Unidad::MinutosT => "mint",
            Unidad::HorasT => "ht",
            Unidad::DiasT => "dt",
            Unidad::SemanasT => "semt",
            Unidad::MesesT => "mest",
            Unidad::AniosT => "at",
            Unidad::PorcentajeT => "%t",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Duracion {
    pub valor: f64,
    pub unidad: Unidad,
    /// La que Project muestra con «?».
    pub estimada: bool,
}

impl Duracion {
    pub fn nueva(valor: f64, unidad: Unidad) -> Duracion {
        Duracion {
            valor,
            unidad,
            estimada: false,
        }
    }
}

/// Los tres parametros con que se convierten las unidades de tiempo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Conversion {
    pub minutos_dia: f64,
    pub minutos_semana: f64,
    pub dias_mes: f64,
}

impl Default for Conversion {
    fn default() -> Self {
        Conversion {
            minutos_dia: 480.0,
            minutos_semana: 2400.0,
            dias_mes: 20.0,
        }
    }
}

impl Conversion {
    /// Minutos (laborables, o de reloj en las transcurridas) que vale una unidad. Porcentajes: `None`.
    pub fn minutos_de(&self, u: Unidad) -> Option<f64> {
        Some(match u {
            Unidad::Minutos | Unidad::MinutosT => 1.0,
            Unidad::Horas | Unidad::HorasT => 60.0,
            Unidad::Dias => self.minutos_dia,
            Unidad::Semanas => self.minutos_semana,
            Unidad::Meses => self.minutos_dia * self.dias_mes,
            Unidad::Anios => self.minutos_semana * 52.0,
            Unidad::DiasT => 1440.0,
            Unidad::SemanasT => 10_080.0,
            Unidad::MesesT => 43_200.0,
            Unidad::AniosT => 524_160.0,
            Unidad::Porcentaje | Unidad::PorcentajeT => return None,
        })
    }

    /// Minutos expresados en la unidad `u`; 0 si la unidad vale 0 minutos.
    pub fn desde_minutos(&self, minutos: f64, u: Unidad) -> f64 {
        match self.minutos_de(u) {
            Some(m) if m > 0.0 => minutos / m,
            _ => 0.0,
        }
    }

    /// Una duracion «en dias» como la presenta la app: las transcurridas, en dias de calendario.
    pub fn en_dias(&self, d: Duracion) -> f64 {
        let mpd = self.minutos_dia.max(1.0);
        let mps = self.minutos_semana.max(1.0);
        let dpm = self.dias_mes.max(1.0);
        let v = d.valor;
        match d.unidad {
            Unidad::Minutos => v / mpd,
            Unidad::Horas => v * 60.0 / mpd,
            Unidad::Dias => v,
            Unidad::Semanas => v * mps / mpd,
            Unidad::Meses => v * dpm,
            Unidad::Anios => v * dpm * 12.0,
            Unidad::MinutosT => v / 1440.0,
            Unidad::HorasT => v / 24.0,
            Unidad::DiasT => v,
            Unidad::SemanasT => v * 7.0,
            Unidad::MesesT => v * 30.0,
            Unidad::AniosT => v * 365.0,
            Unidad::Porcentaje | Unidad::PorcentajeT => 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Propiedades {
    pub titulo: Option<String>,
    pub asunto: Option<String>,
    pub autor: Option<String>,
    pub empresa: Option<String>,
    pub responsable: Option<String>,
    pub comentarios: Option<String>,
    pub categoria: Option<String>,
    pub palabras_clave: Option<String>,
    pub inicio: Option<FechaHora>,
    pub fin: Option<FechaHora>,
    pub fecha_estado: Option<FechaHora>,
    pub creado: Option<FechaHora>,
    pub guardado: Option<FechaHora>,
    pub conversion: Conversion,
    pub moneda: Option<String>,
    pub codigo_moneda: Option<String>,
    /// ID unico del calendario del proyecto, si hay alguno.
    pub calendario: Option<i32>,
    pub origen: Origen,
    /// Version de la aplicacion que guardo el archivo (8, 9, 12, 14, 15, 16), si se sabe.
    pub version_aplicacion: Option<u32>,
    /// Limite de holgura (en dias) por debajo del cual una tarea es critica.
    pub limite_critica: i32,
    pub unidad_duracion: Unidad,
    pub desde_el_comienzo: bool,
}

impl Propiedades {
    pub fn nuevas(origen: Origen) -> Propiedades {
        Propiedades {
            titulo: None,
            asunto: None,
            autor: None,
            empresa: None,
            responsable: None,
            comentarios: None,
            categoria: None,
            palabras_clave: None,
            inicio: None,
            fin: None,
            fecha_estado: None,
            creado: None,
            guardado: None,
            conversion: Conversion::default(),
            moneda: None,
            codigo_moneda: None,
            calendario: None,
            origen,
            version_aplicacion: None,
            limite_critica: 0,
            unidad_duracion: Unidad::Dias,
            desde_el_comienzo: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TipoVinculo {
    /// Fin-comienzo.
    FC,
    /// Comienzo-comienzo.
    CC,
    /// Fin-fin.
    FF,
    /// Comienzo-fin.
    CF,
}

impl TipoVinculo {
    pub fn sigla(self) -> &'static str {
        match self {
            TipoVinculo::FC => "FC",
            TipoVinculo::CC => "CC",
            TipoVinculo::FF => "FF",
            TipoVinculo::CF => "CF",
        }
    }

    /// El codigo de Project (.mpp y MSPDI): 0 FF, 1 FC, 2 CF, 3 CC; otro = FC.
    pub fn de_codigo(c: u32) -> TipoVinculo {
        match c {
            0 => TipoVinculo::FF,
            2 => TipoVinculo::CF,
            3 => TipoVinculo::CC,
            _ => TipoVinculo::FC,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Vinculo {
    pub predecesora: i32,
    pub sucesora: i32,
    pub tipo: TipoVinculo,
    /// Negativa = adelanto; puede ser un porcentaje.
    pub posposicion: Duracion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Restriccion {
    LoAntesPosible,
    LoMasTardePosible,
    DebeComenzarEl,
    DebeFinalizarEl,
    NoComenzarAntesDel,
    NoComenzarDespuesDel,
    NoFinalizarAntesDel,
    NoFinalizarDespuesDel,
}

impl Restriccion {
    pub fn de_codigo(c: u32) -> Restriccion {
        use Restriccion::*;
        match c {
            1 => LoMasTardePosible,
            2 => DebeComenzarEl,
            3 => DebeFinalizarEl,
            4 => NoComenzarAntesDel,
            5 => NoComenzarDespuesDel,
            6 => NoFinalizarAntesDel,
            7 => NoFinalizarDespuesDel,
            _ => LoAntesPosible,
        }
    }

    pub fn clave(self) -> &'static str {
        use Restriccion::*;
        match self {
            LoAntesPosible => "lo_antes_posible",
            LoMasTardePosible => "lo_mas_tarde_posible",
            DebeComenzarEl => "debe_comenzar_el",
            DebeFinalizarEl => "debe_finalizar_el",
            NoComenzarAntesDel => "no_comenzar_antes_del",
            NoComenzarDespuesDel => "no_comenzar_despues_del",
            NoFinalizarAntesDel => "no_finalizar_antes_del",
            NoFinalizarDespuesDel => "no_finalizar_despues_del",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LineaBase {
    /// 0 a 10.
    pub numero: u8,
    pub inicio: Option<FechaHora>,
    pub fin: Option<FechaHora>,
    pub duracion: Option<Duracion>,
    /// Horas.
    pub trabajo: Option<f64>,
    pub costo: Option<f64>,
}

impl LineaBase {
    pub fn vacia(&self) -> bool {
        self.inicio.is_none()
            && self.fin.is_none()
            && self.duracion.is_none()
            && self.trabajo.unwrap_or(0.0) == 0.0
            && self.costo.unwrap_or(0.0) == 0.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Valor {
    Texto(String),
    Numero(f64),
    Fecha(FechaHora),
    SiNo(bool),
    Costo(f64),
    Duracion(Duracion),
}

/// Un campo personalizado con valor: «Text1», «Number3», «Flag2», «OutlineCode1»...
#[derive(Debug, Clone, PartialEq)]
pub struct Campo {
    pub nombre: String,
    pub valor: Valor,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tarea {
    pub uid: i32,
    pub id: i32,
    pub nombre: String,
    pub edt: Option<String>,
    pub numero_esquema: Option<String>,
    pub nivel: i32,
    /// ID unico de la tarea resumen que la contiene; `None` en el primer nivel.
    pub madre: Option<i32>,
    pub inicio: Option<FechaHora>,
    pub fin: Option<FechaHora>,
    pub duracion: Option<Duracion>,
    pub trabajo: Option<Duracion>,
    pub inicio_real: Option<FechaHora>,
    pub fin_real: Option<FechaHora>,
    pub inicio_temprano: Option<FechaHora>,
    pub fin_temprano: Option<FechaHora>,
    pub inicio_tardio: Option<FechaHora>,
    pub fin_tardio: Option<FechaHora>,
    pub porcentaje: Option<f64>,
    pub porcentaje_trabajo: Option<f64>,
    pub hito: bool,
    pub resumen: bool,
    pub critica: bool,
    pub activa: bool,
    pub manual: bool,
    /// Fila en blanco: solo valen `uid` e `id`.
    pub nula: bool,
    /// Proyecto insertado (sus subtareas estan en otro archivo).
    pub subproyecto: bool,
    /// Tarea «fantasma» de otro proyecto (extremo de un vinculo externo).
    pub externa: bool,
    pub holgura_total: Option<Duracion>,
    pub holgura_libre: Option<Duracion>,
    pub costo: Option<f64>,
    pub costo_real: Option<f64>,
    pub costo_fijo: Option<f64>,
    pub restriccion: Restriccion,
    pub fecha_restriccion: Option<FechaHora>,
    pub fecha_limite: Option<FechaHora>,
    pub prioridad: Option<i32>,
    pub calendario: Option<i32>,
    pub notas: Option<String>,
    pub hipervinculo: Option<String>,
    pub lineas_base: Vec<LineaBase>,
    pub campos: Vec<Campo>,
    /// Los vinculos cuya sucesora es esta tarea.
    pub predecesoras: Vec<Vinculo>,
}

impl Tarea {
    pub fn nueva(uid: i32, id: i32) -> Tarea {
        Tarea {
            uid,
            id,
            nombre: String::new(),
            edt: None,
            numero_esquema: None,
            nivel: 0,
            madre: None,
            inicio: None,
            fin: None,
            duracion: None,
            trabajo: None,
            inicio_real: None,
            fin_real: None,
            inicio_temprano: None,
            fin_temprano: None,
            inicio_tardio: None,
            fin_tardio: None,
            porcentaje: None,
            porcentaje_trabajo: None,
            hito: false,
            resumen: false,
            critica: false,
            activa: true,
            manual: false,
            nula: false,
            subproyecto: false,
            externa: false,
            holgura_total: None,
            holgura_libre: None,
            costo: None,
            costo_real: None,
            costo_fijo: None,
            restriccion: Restriccion::LoAntesPosible,
            fecha_restriccion: None,
            fecha_limite: None,
            prioridad: None,
            calendario: None,
            notas: None,
            hipervinculo: None,
            lineas_base: Vec::new(),
            campos: Vec::new(),
            predecesoras: Vec::new(),
        }
    }

    pub fn nula(uid: i32, id: i32) -> Tarea {
        let mut t = Tarea::nueva(uid, id);
        t.nula = true;
        t
    }

    pub fn linea_base(&self, n: u8) -> Option<&LineaBase> {
        self.lineas_base.iter().find(|l| l.numero == n)
    }

    pub fn campo(&self, nombre: &str) -> Option<&Valor> {
        self.campos
            .iter()
            .find(|c| c.nombre == nombre)
            .map(|c| &c.valor)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoRecurso {
    Trabajo,
    Material,
    Costo,
}

impl TipoRecurso {
    pub fn clave(self) -> &'static str {
        match self {
            TipoRecurso::Trabajo => "trabajo",
            TipoRecurso::Material => "material",
            TipoRecurso::Costo => "costo",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Recurso {
    pub uid: i32,
    pub id: i32,
    pub nombre: String,
    pub tipo: TipoRecurso,
    pub iniciales: Option<String>,
    pub grupo: Option<String>,
    pub correo: Option<String>,
    pub etiqueta_material: Option<String>,
    pub codigo: Option<String>,
    /// Porcentaje: 100 = una persona a tiempo completo.
    pub capacidad: Option<f64>,
    /// Por hora.
    pub tasa: Option<f64>,
    pub tasa_extra: Option<f64>,
    pub costo_por_uso: Option<f64>,
    pub costo: Option<f64>,
    pub trabajo: Option<Duracion>,
    pub calendario: Option<i32>,
    pub notas: Option<String>,
    pub campos: Vec<Campo>,
}

impl Recurso {
    pub fn nuevo(uid: i32, id: i32) -> Recurso {
        Recurso {
            uid,
            id,
            nombre: String::new(),
            tipo: TipoRecurso::Trabajo,
            iniciales: None,
            grupo: None,
            correo: None,
            etiqueta_material: None,
            codigo: None,
            capacidad: None,
            tasa: None,
            tasa_extra: None,
            costo_por_uso: None,
            costo: None,
            trabajo: None,
            calendario: None,
            notas: None,
            campos: Vec::new(),
        }
    }

    pub fn campo(&self, nombre: &str) -> Option<&Valor> {
        self.campos
            .iter()
            .find(|c| c.nombre == nombre)
            .map(|c| &c.valor)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Asignacion {
    pub uid: i32,
    pub tarea: i32,
    /// `None` = trabajo asignado a la tarea sin recurso.
    pub recurso: Option<i32>,
    pub unidades: Option<f64>,
    /// Horas.
    pub trabajo: Option<f64>,
    pub trabajo_real: Option<f64>,
    pub trabajo_restante: Option<f64>,
    pub costo: Option<f64>,
    pub costo_real: Option<f64>,
    pub inicio: Option<FechaHora>,
    pub fin: Option<FechaHora>,
    pub notas: Option<String>,
    pub campos: Vec<Campo>,
}

impl Asignacion {
    pub fn nueva(uid: i32, tarea: i32, recurso: Option<i32>) -> Asignacion {
        Asignacion {
            uid,
            tarea,
            recurso,
            unidades: None,
            trabajo: None,
            trabajo_real: None,
            trabajo_restante: None,
            costo: None,
            costo_real: None,
            inicio: None,
            fin: None,
            notas: None,
            campos: Vec::new(),
        }
    }
}

/// Tramo horario [desde, hasta) en minutos desde medianoche; `hasta` puede ser 1440.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tramo {
    pub desde: u16,
    pub hasta: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dia {
    Laborable(Vec<Tramo>),
    NoLaborable,
    /// Vale lo que diga el calendario base (o, en una semana laboral, la semana tipo).
    Heredado,
}

/// Siete dias, de lunes a domingo.
pub type Semana = [Dia; 7];

pub fn semana_heredada() -> Semana {
    std::array::from_fn(|_| Dia::Heredado)
}

/// Lunes a viernes de 08:00 a 12:00 y de 13:00 a 17:00.
pub fn semana_estandar() -> Semana {
    std::array::from_fn(|i| {
        if i < 5 {
            Dia::Laborable(tramos_estandar())
        } else {
            Dia::NoLaborable
        }
    })
}

pub fn tramos_estandar() -> Vec<Tramo> {
    vec![
        Tramo {
            desde: 480,
            hasta: 720,
        },
        Tramo {
            desde: 780,
            hasta: 1020,
        },
    ]
}

#[derive(Debug, Clone, PartialEq)]
pub struct Excepcion {
    pub nombre: Option<String>,
    pub desde: Fecha,
    /// Inclusive.
    pub hasta: Fecha,
    /// Vacio = no laborable.
    pub tramos: Vec<Tramo>,
    /// Sale del despliegue de una excepcion periodica.
    pub periodica: bool,
}

impl Excepcion {
    pub fn laborable(&self) -> bool {
        !self.tramos.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SemanaLaboral {
    pub nombre: Option<String>,
    pub desde: Option<Fecha>,
    pub hasta: Option<Fecha>,
    pub dias: Semana,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Calendario {
    pub uid: i32,
    pub nombre: String,
    /// ID unico del calendario del que hereda; `None` en los calendarios base.
    pub base: Option<i32>,
    /// El recurso dueno de un calendario derivado.
    pub recurso: Option<i32>,
    pub semana: Semana,
    /// Ordenadas por precedencia: para una fecha manda la primera que la cubre.
    pub excepciones: Vec<Excepcion>,
    pub semanas: Vec<SemanaLaboral>,
}

impl Calendario {
    pub fn nuevo(uid: i32, nombre: &str) -> Calendario {
        Calendario {
            uid,
            nombre: nombre.to_string(),
            base: None,
            recurso: None,
            semana: semana_estandar(),
            excepciones: Vec::new(),
            semanas: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Entidad {
    Tarea,
    Recurso,
    Asignacion,
}

impl Entidad {
    pub fn clave(self) -> &'static str {
        match self {
            Entidad::Tarea => "tarea",
            Entidad::Recurso => "recurso",
            Entidad::Asignacion => "asignacion",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Alias {
    pub entidad: Entidad,
    pub campo: String,
    pub alias: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Proyecto {
    pub propiedades: Propiedades,
    /// En orden de ID; incluye la tarea 0 (resumen del proyecto) y las nulas.
    pub tareas: Vec<Tarea>,
    pub recursos: Vec<Recurso>,
    pub asignaciones: Vec<Asignacion>,
    pub calendarios: Vec<Calendario>,
    pub alias: Vec<Alias>,
    /// Cosas raras que se encontraron y se toleraron (para diagnostico; no son errores).
    pub avisos: Vec<String>,
}

impl Proyecto {
    pub fn nuevo(origen: Origen) -> Proyecto {
        Proyecto {
            propiedades: Propiedades::nuevas(origen),
            tareas: Vec::new(),
            recursos: Vec::new(),
            asignaciones: Vec::new(),
            calendarios: Vec::new(),
            alias: Vec::new(),
            avisos: Vec::new(),
        }
    }

    pub fn tarea(&self, uid: i32) -> Option<&Tarea> {
        self.tareas.iter().find(|t| t.uid == uid)
    }

    pub fn recurso(&self, uid: i32) -> Option<&Recurso> {
        self.recursos.iter().find(|r| r.uid == uid)
    }

    pub fn calendario(&self, uid: i32) -> Option<&Calendario> {
        self.calendarios.iter().find(|c| c.uid == uid)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn duraciones_en_dias() {
        let c = Conversion::default();
        assert_eq!(c.en_dias(Duracion::nueva(1.0, Unidad::MesesT)), 30.0);
        assert_eq!(c.en_dias(Duracion::nueva(48.0, Unidad::HorasT)), 2.0);
        assert_eq!(c.en_dias(Duracion::nueva(16.0, Unidad::Horas)), 2.0);
        assert_eq!(c.en_dias(Duracion::nueva(2.0, Unidad::Semanas)), 10.0);
        assert_eq!(c.en_dias(Duracion::nueva(50.0, Unidad::Porcentaje)), 0.0);
        // Parametros a cero no dividen por cero.
        let cero = Conversion {
            minutos_dia: 0.0,
            minutos_semana: 0.0,
            dias_mes: 0.0,
        };
        assert!(cero
            .en_dias(Duracion::nueva(8.0, Unidad::Horas))
            .is_finite());
        assert_eq!(cero.desde_minutos(480.0, Unidad::Dias), 0.0);
    }
}
