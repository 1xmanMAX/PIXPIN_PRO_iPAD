//! **El esquema de `pindesk.db`** y sus migraciones: el de Android S2
//! (`EsquemaSqlite.kt`), **sentencia a sentencia**, para que los dos
//! aparatos compartan el mismo modelo y las mismas pruebas. Solo SQL de
//! SQLite 3.22 (sin UPSERT, sin funciones de ventana ni JSON, FTS4 y no
//! FTS5), aunque aqui SQLite va empaquetado.
//!
//! La version es `PRAGMA user_version`; cada paso `n-1 → n` va en una
//! transaccion. Nunca se borra una tabla con datos en una migracion.

use rusqlite::Connection;

/// La version que escribe este codigo.
pub const VERSION: i64 = 4;

pub const ARCHIVO: &str = "pindesk.db";

// Que se apunta en el diario.
pub const D_ALTA: i64 = 1;
pub const D_CAMBIO: i64 = 2;
pub const D_BAJA: i64 = 3;

/// Version 1, tal cual (las migraciones se prueban desde ella).
pub const V1: &[&str] = &[
    "CREATE TABLE mensajes(
            id INTEGER PRIMARY KEY,
            uid TEXT NOT NULL,
            mid TEXT NOT NULL,
            chat TEXT NOT NULL,
            cuando INTEGER NOT NULL,
            numero INTEGER NOT NULL DEFAULT 0,
            clase TEXT NOT NULL,
            doc TEXT,
            sha TEXT,
            sha_v INTEGER NOT NULL DEFAULT 0,
            json TEXT NOT NULL)",
    "CREATE INDEX m_uid ON mensajes(uid)",
    "CREATE INDEX m_chat ON mensajes(chat)",
    "CREATE INDEX m_cuando ON mensajes(chat, cuando)",
    "CREATE INDEX m_clase ON mensajes(clase, cuando)",
    "CREATE TABLE chats(
            chat TEXT PRIMARY KEY,
            cuantos INTEGER NOT NULL,
            ultimo INTEGER NOT NULL,
            mayor INTEGER NOT NULL,
            primero INTEGER NOT NULL,
            ultimo_uid TEXT,
            vista TEXT,
            cambio INTEGER NOT NULL DEFAULT 0) WITHOUT ROWID",
    "CREATE VIRTUAL TABLE busqueda USING fts4(texto, tokenize=simple)",
    "CREATE TABLE valores(
            coleccion TEXT NOT NULL,
            fila INTEGER NOT NULL,
            propiedad TEXT NOT NULL,
            n INTEGER NOT NULL,
            tipo INTEGER NOT NULL,
            num REAL,
            txt TEXT,
            aux TEXT,
            PRIMARY KEY(fila, propiedad, n)) WITHOUT ROWID",
    "CREATE INDEX v_txt ON valores(coleccion, propiedad, txt)",
    "CREATE INDEX v_num ON valores(coleccion, propiedad, num)",
    "CREATE TABLE diario(
            n INTEGER PRIMARY KEY AUTOINCREMENT,
            chat TEXT NOT NULL,
            uid TEXT NOT NULL,
            que INTEGER NOT NULL,
            cuando INTEGER NOT NULL)",
    "CREATE INDEX d_chat ON diario(chat, n)",
    "CREATE TABLE ilegibles(id INTEGER PRIMARY KEY, despues_de INTEGER NOT NULL, texto TEXT NOT NULL)",
];

/// Pasos: el de indice `i` lleva de la version `i + 1` a la `i + 2`.
pub const MIGRACIONES: &[&[&str]] = &[
    &[
        "CREATE INDEX m_id ON mensajes(mid)",
        "CREATE TABLE ajustes(clave TEXT PRIMARY KEY, valor TEXT) WITHOUT ROWID",
    ],
    &[
        "ALTER TABLE mensajes ADD COLUMN borrado INTEGER NOT NULL DEFAULT 0",
        "ALTER TABLE mensajes ADD COLUMN extra INTEGER NOT NULL DEFAULT 0",
        "ALTER TABLE mensajes ADD COLUMN orden INTEGER NOT NULL DEFAULT 0",
        "UPDATE mensajes SET orden = id",
        "DROP INDEX m_chat",
        "DROP INDEX m_cuando",
        "CREATE INDEX m_chat ON mensajes(chat, borrado, orden)",
        "CREATE INDEX m_cuando ON mensajes(chat, borrado, cuando, orden)",
        "CREATE INDEX m_numero ON mensajes(chat, borrado, numero)",
        "CREATE INDEX m_papelera ON mensajes(borrado) WHERE borrado > 0",
        "CREATE INDEX m_extra ON mensajes(extra) WHERE extra > 0",
        "CREATE INDEX m_sha ON mensajes(chat, borrado, uid, sha, sha_v)",
        "ALTER TABLE chats ADD COLUMN ultimo_json TEXT",
        "CREATE TABLE pendientes(
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                tipo TEXT NOT NULL,
                clave TEXT NOT NULL,
                datos TEXT NOT NULL,
                creado INTEGER NOT NULL,
                intentos INTEGER NOT NULL DEFAULT 0)",
        "CREATE UNIQUE INDEX p_tipo ON pendientes(tipo, clave)",
    ],
    // 3 -> 4 (Android 878942df/eacd3324): `firmas` (la firma de trigramas
    // de cada mensaje, para buscar por subcadena) e `indices` (su estado).
    // La migracion no firma nada: deja el indice «sin construir».
    &[
        "CREATE TABLE firmas(id INTEGER PRIMARY KEY, cuando INTEGER NOT NULL, f BLOB NOT NULL)",
        "CREATE TABLE indices(nombre TEXT PRIMARY KEY, version INTEGER NOT NULL, entorno TEXT NOT NULL DEFAULT '', hasta INTEGER NOT NULL, listo INTEGER NOT NULL) WITHOUT ROWID",
        "INSERT INTO indices(nombre, version, hasta, listo) VALUES('firmas', 1, 0, 0)",
    ],
];

/// Da por construido el indice de busqueda: solo en una base recien creada
/// (sin mensajes). Como `INDICE_LISTO` de Android.
pub const INDICE_LISTO: &str = "UPDATE indices SET listo = 1 WHERE nombre = 'firmas'";

/// Indices diferidos (parciales): en una base nueva se crean al crearla.
pub const DIFERIDOS: &[(&str, &str)] = &[
    (
        "m_filas",
        "CREATE INDEX IF NOT EXISTS m_filas ON mensajes(chat, orden) WHERE doc = 'fila' AND borrado = 0",
    ),
    (
        "m_c_imagen",
        "CREATE INDEX IF NOT EXISTS m_c_imagen ON mensajes(chat, cuando) WHERE clase = 'IMAGEN' AND borrado = 0",
    ),
    (
        "m_c_archivo",
        "CREATE INDEX IF NOT EXISTS m_c_archivo ON mensajes(chat, cuando) WHERE clase = 'ARCHIVO' AND borrado = 0",
    ),
    (
        "m_c_voz",
        "CREATE INDEX IF NOT EXISTS m_c_voz ON mensajes(chat, cuando) WHERE clase = 'VOZ' AND borrado = 0",
    ),
    (
        "m_c_dibujo",
        "CREATE INDEX IF NOT EXISTS m_c_dibujo ON mensajes(chat, cuando) WHERE clase = 'DIBUJO' AND borrado = 0",
    ),
];

const _: () = assert!(MIGRACIONES.len() as i64 == VERSION - 1);

/// Crea el esquema actual en una base vacia (V1 y todos los pasos).
pub fn crear(db: &Connection) -> rusqlite::Result<()> {
    let tx = db.unchecked_transaction()?;
    for s in V1 {
        tx.execute_batch(s)?;
    }
    for paso in MIGRACIONES {
        for s in *paso {
            tx.execute_batch(s)?;
        }
    }
    for (_, s) in DIFERIDOS {
        tx.execute_batch(s)?;
    }
    // Una base nueva nace vacia: su indice de busqueda esta entero.
    tx.execute_batch(INDICE_LISTO)?;
    tx.pragma_update(None, "user_version", VERSION)?;
    tx.commit()
}

/// De `desde` a [`VERSION`], paso a paso, cada uno en su transaccion.
pub fn migrar(db: &Connection, desde: i64) -> rusqlite::Result<()> {
    for v in desde..VERSION {
        let tx = db.unchecked_transaction()?;
        for s in MIGRACIONES[(v - 1) as usize] {
            tx.execute_batch(s)?;
        }
        tx.pragma_update(None, "user_version", v + 1)?;
        tx.commit()?;
    }
    for (_, s) in DIFERIDOS {
        db.execute_batch(s)?;
    }
    Ok(())
}

/// Todo el SQL del esquema (para la prueba de compatibilidad con 3.22).
pub fn todo_el_sql() -> Vec<&'static str> {
    let mut v: Vec<&str> = V1.to_vec();
    for p in MIGRACIONES {
        v.extend_from_slice(p);
    }
    v.extend(DIFERIDOS.iter().map(|(_, s)| *s));
    v.push(INDICE_LISTO);
    v
}
