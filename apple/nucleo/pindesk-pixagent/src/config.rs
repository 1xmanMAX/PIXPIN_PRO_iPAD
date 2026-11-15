//! **La configuracion de PixAgent**, leida como la lee el
//! (`pixagent/config.py`): las variables de entorno mandan sobre
//! `~/.pixagent/config.json` (o `%PIXAGENT_HOME%\config.json`), y eso sobre
//! lo de fabrica. Aqui solo se lee: PinDesk nunca la escribe.
//!
//! **Instalado** quiere decir que hay `config.json` (lo crea `python -m
//! pixagent` la primera vez que guarda algo, `install-pixpin` o cualquier
//! ajuste) o la carpeta de trabajo con sus sesiones (`~/PixAgent/.sessions`,
//! que crea al arrancar). Si ademas contesta `GET /api/status`, **esta
//! abierto** (eso lo mira [`crate::cliente`]).

use std::path::{Path, PathBuf};

use serde_json::Value;

/// Su puerto de fabrica (`Settings.port`).
pub const PUERTO: u16 = 8765;

/// El modo de permisos de PixAgent (`permission_mode`). Lo decide el en su
/// lado: con `auto` pide permiso para la shell; con `ask`, tambien para
/// Python y los scripts de PixPin; con `full` no pregunta nada. PinDesk
/// solo lo ensena y contesta lo que la persona diga cuando pregunta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Permisos {
    Auto,
    Preguntar,
    Total,
    /// Uno que esta version no conoce, tal cual.
    Otro(String),
}

impl Permisos {
    pub fn de_texto(t: &str) -> Permisos {
        match t.trim() {
            "" | "auto" => Permisos::Auto,
            "ask" => Permisos::Preguntar,
            "full" => Permisos::Total,
            otro => Permisos::Otro(otro.to_string()),
        }
    }

    /// Como lo escribe PixAgent.
    pub fn texto(&self) -> &str {
        match self {
            Permisos::Auto => "auto",
            Permisos::Preguntar => "ask",
            Permisos::Total => "full",
            Permisos::Otro(t) => t,
        }
    }

    /// Si PixAgent pregunta antes de abrir una shell (todo menos `full`).
    pub fn pregunta_la_shell(&self) -> bool {
        !matches!(self, Permisos::Total)
    }
}

/// Lo que PinDesk necesita de su configuracion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// Donde escucha (`host`). `0.0.0.0` (con `--lan`) se oye tambien en
    /// `127.0.0.1`: ver [`Config::anfitrion_para_conectar`].
    pub host: String,
    pub puerto: u16,
    /// Su carpeta de trabajo (`workspace`, de fabrica `~/PixAgent`).
    pub workspace: Option<PathBuf>,
    pub permisos: Permisos,
    /// Si pide el token (`require_token`, que pone `--lan` o `--remote`).
    pub con_token: bool,
    /// El token (`access_token`); vacio si no hay.
    pub token: String,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            host: "127.0.0.1".into(),
            puerto: PUERTO,
            workspace: None,
            permisos: Permisos::Auto,
            con_token: false,
            token: String::new(),
        }
    }
}

fn verdad(v: &str) -> bool {
    matches!(
        v.trim().to_lowercase().as_str(),
        "1" | "true" | "yes" | "si" | "sí"
    )
}

impl Config {
    /// La de `config.json`. Lo que falta o no se entiende, de fabrica (como
    /// `load_settings`, que ignora un JSON roto).
    pub fn de_json(texto: &str) -> Config {
        let mut c = Config::default();
        let Ok(Value::Object(o)) = serde_json::from_str::<Value>(texto) else {
            return c;
        };
        if let Some(h) = o
            .get("host")
            .and_then(Value::as_str)
            .filter(|h| !h.is_empty())
        {
            c.host = h.to_string();
        }
        if let Some(p) = o
            .get("port")
            .and_then(Value::as_u64)
            .and_then(|p| u16::try_from(p).ok())
            .filter(|p| *p > 0)
        {
            c.puerto = p;
        }
        if let Some(w) = o
            .get("workspace")
            .and_then(Value::as_str)
            .filter(|w| !w.is_empty())
        {
            c.workspace = Some(PathBuf::from(w));
        }
        if let Some(m) = o.get("permission_mode").and_then(Value::as_str) {
            c.permisos = Permisos::de_texto(m);
        }
        c.con_token = o
            .get("require_token")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        c.token = o
            .get("access_token")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        c
    }

    /// Con las variables de entorno encima (`_ENV_MAP` de PixAgent):
    /// `PIXAGENT_PORT`, `PIXAGENT_HOST`, `PIXAGENT_TOKEN`,
    /// `PIXAGENT_REQUIRE_TOKEN`, `PIXAGENT_WORKSPACE` y
    /// `PIXAGENT_PERMISSION_MODE`. `var` es `std::env::var` (en las pruebas,
    /// otra cosa).
    pub fn con_entorno(mut self, var: impl Fn(&str) -> Option<String>) -> Config {
        let var = |k: &str| var(k).filter(|v| !v.is_empty());
        if let Some(h) = var("PIXAGENT_HOST") {
            self.host = h;
        }
        if let Some(p) = var("PIXAGENT_PORT").and_then(|p| p.trim().parse::<u16>().ok()) {
            self.puerto = p;
        }
        if let Some(t) = var("PIXAGENT_TOKEN") {
            self.token = t;
        }
        if let Some(r) = var("PIXAGENT_REQUIRE_TOKEN") {
            self.con_token = verdad(&r);
        }
        if let Some(w) = var("PIXAGENT_WORKSPACE") {
            self.workspace = Some(PathBuf::from(w));
        }
        if let Some(m) = var("PIXAGENT_PERMISSION_MODE") {
            self.permisos = Permisos::de_texto(&m);
        }
        self
    }

    /// **A donde se conecta PinDesk**: lo que diga `host`, salvo «todas»
    /// (`0.0.0.0`, `::`), que desde este equipo es `127.0.0.1`.
    pub fn anfitrion_para_conectar(&self) -> String {
        match self.host.trim() {
            "" | "0.0.0.0" | "::" | "[::]" | "localhost" => "127.0.0.1".into(),
            h => h.to_string(),
        }
    }

    /// El token que hay que mandar, si lo pide y lo hay.
    pub fn token_a_mandar(&self) -> Option<&str> {
        (self.con_token && !self.token.is_empty()).then_some(self.token.as_str())
    }
}

/// **La carpeta de su configuracion**: `PIXAGENT_HOME` si esta, y si no
/// `<casa>/.pixagent` (en Windows, `%USERPROFILE%\.pixagent`, que es lo que
/// da `Path.home()` en Python).
pub fn carpeta(var: impl Fn(&str) -> Option<String>, casa: Option<&Path>) -> Option<PathBuf> {
    if let Some(h) = var("PIXAGENT_HOME").filter(|h| !h.is_empty()) {
        return Some(PathBuf::from(h));
    }
    casa.map(|c| c.join(".pixagent"))
}

/// La casa del usuario como la ve Python en Windows y en los demas:
/// `USERPROFILE` y si no `HOME`.
pub fn casa(var: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    var("USERPROFILE")
        .or_else(|| var("HOME"))
        .filter(|c| !c.is_empty())
        .map(PathBuf::from)
}

/// Lo que se sabe de PixAgent sin preguntarle nada por la red.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnElDisco {
    pub config: Config,
    /// Si parece instalado (ver el principio del modulo).
    pub instalado: bool,
}

/// **Lee lo que PixAgent tiene en el disco** con estas variables y esta
/// casa. Sin nada, la configuracion de fabrica e `instalado: false`.
pub fn en_el_disco(var: &dyn Fn(&str) -> Option<String>) -> EnElDisco {
    let casa = casa(var);
    let carpeta = carpeta(var, casa.as_deref());
    let fichero = carpeta.as_ref().map(|c| c.join("config.json"));
    let texto = fichero
        .as_ref()
        .and_then(|f| std::fs::read_to_string(f).ok());
    let hay_config = texto.is_some();
    let mut config = texto
        .as_deref()
        .map(Config::de_json)
        .unwrap_or_default()
        .con_entorno(var);
    if config.workspace.is_none() {
        config.workspace = casa.as_ref().map(|c| c.join("PixAgent"));
    }
    let hay_sesiones = config
        .workspace
        .as_ref()
        .is_some_and(|w| w.join(".sessions").is_dir());
    EnElDisco {
        config,
        instalado: hay_config || hay_sesiones,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::collections::HashMap;

    fn entorno(pares: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> + use<> {
        let m: HashMap<String, String> = pares
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |k| m.get(k).cloned()
    }

    #[test]
    fn el_config_json_de_pixagent_se_lee() {
        // Lo que escribe `Settings.save()` (asdict), recortado.
        let c = Config::de_json(
            r#"{"workspace": "C:\\Users\\Max\\PixAgent", "model": "claude-opus-5-5",
                "permission_mode": "ask", "host": "0.0.0.0", "port": 9000,
                "require_token": true, "access_token": "abc123", "allowed_dirs": []}"#,
        );
        assert_eq!(c.puerto, 9000);
        assert_eq!(c.permisos, Permisos::Preguntar);
        assert_eq!(
            c.workspace.as_deref(),
            Some(Path::new(r"C:\Users\Max\PixAgent"))
        );
        assert_eq!(c.anfitrion_para_conectar(), "127.0.0.1");
        assert_eq!(c.token_a_mandar(), Some("abc123"));
    }

    #[test]
    fn caso_negativo_json_roto_o_raro_es_de_fabrica() {
        assert_eq!(Config::de_json("no es json"), Config::default());
        assert_eq!(Config::de_json("[1,2]"), Config::default());
        let c = Config::de_json(r#"{"port": 70000, "host": "", "permission_mode": "rarisimo"}"#);
        assert_eq!(c.puerto, PUERTO);
        assert_eq!(c.host, "127.0.0.1");
        assert_eq!(c.permisos, Permisos::Otro("rarisimo".into()));
        // Pide token pero no hay ninguno: no se manda nada.
        let c = Config::de_json(r#"{"require_token": true}"#);
        assert_eq!(c.token_a_mandar(), None);
        // Hay token pero no se pide: tampoco.
        let c = Config::de_json(r#"{"access_token": "x"}"#);
        assert_eq!(c.token_a_mandar(), None);
    }

    #[test]
    fn el_entorno_manda_sobre_el_fichero() {
        let c = Config::de_json(r#"{"port": 9000, "permission_mode": "full"}"#).con_entorno(
            entorno(&[
                ("PIXAGENT_PORT", "8800"),
                ("PIXAGENT_PERMISSION_MODE", "auto"),
                ("PIXAGENT_REQUIRE_TOKEN", "sí"),
                ("PIXAGENT_TOKEN", "t"),
                ("PIXAGENT_HOST", "192.168.1.20"),
            ]),
        );
        assert_eq!(c.puerto, 8800);
        assert_eq!(c.permisos, Permisos::Auto);
        assert!(c.permisos.pregunta_la_shell());
        assert_eq!(c.token_a_mandar(), Some("t"));
        assert_eq!(c.anfitrion_para_conectar(), "192.168.1.20");
        // Un puerto que no es numero no cambia nada.
        let c = Config::default().con_entorno(entorno(&[("PIXAGENT_PORT", "ochenta")]));
        assert_eq!(c.puerto, PUERTO);
        assert!(!Permisos::Total.pregunta_la_shell());
    }

    #[test]
    fn la_carpeta_y_si_esta_instalado() {
        let base =
            std::env::temp_dir().join(format!("pindesk-pixagent-config-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let casa = base.join("casa");
        std::fs::create_dir_all(&casa).unwrap();
        let var = entorno(&[("USERPROFILE", casa.to_str().unwrap())]);
        assert_eq!(carpeta(&var, Some(&casa)), Some(casa.join(".pixagent")));
        // Nada en el disco: no instalado, la de fabrica con ~/PixAgent.
        let d = en_el_disco(&var);
        assert!(!d.instalado);
        assert_eq!(d.config.workspace, Some(casa.join("PixAgent")));
        // Solo la carpeta de trabajo con sus sesiones: instalado.
        std::fs::create_dir_all(casa.join("PixAgent").join(".sessions")).unwrap();
        assert!(en_el_disco(&var).instalado);
        // Con PIXAGENT_HOME y su config.json, manda ese.
        let home = base.join("otra");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(home.join("config.json"), r#"{"port": 8899}"#).unwrap();
        let var = entorno(&[
            ("USERPROFILE", casa.to_str().unwrap()),
            ("PIXAGENT_HOME", home.to_str().unwrap()),
        ]);
        let d = en_el_disco(&var);
        assert!(d.instalado);
        assert_eq!(d.config.puerto, 8899);
        let _ = std::fs::remove_dir_all(&base);
    }
}
