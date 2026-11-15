/*
 * lector_cad.h — API en C de lector-cad (planos DWG R13-2018+ y DXF ASCII/binario R12-2018+).
 * Copyright (c) 2026 Max Anthony Mamani Maquera. Todos los derechos reservados.
 *
 * Escrito a mano y mantenido junto a crates/lector-cad-ffi/src/lib.rs: la prueba
 * `cargo test -p lector-cad-ffi --test prueba_c` compila un programa en C contra este archivo y compara cada
 * sizeof con lc_struct_size().
 *
 * Reglas:
 *  - LcDrawing* y LcMesh* son opacos; se liberan con lc_free() y lc_mesh_free(). Son de solo lectura: se pueden
 *    leer desde varios hilos.
 *  - Las cadenas (const char*) dentro de las estructuras son UTF-8 terminadas en NUL, propiedad del plano (o del
 *    teselado): valen hasta liberarlo y no se liberan. NULL = sin valor.
 *  - Los getters lc_X_get(p, i, &out) copian el elemento i en out y devuelven 1, o 0 si i esta fuera de rango.
 *  - Coordenadas en unidades del plano ($INSUNITS). Angulos en radianes.
 *  - Ningun panico cruza la frontera: un error interno da LC_ERR_PANIC.
 */
#ifndef LECTOR_CAD_H
#define LECTOR_CAD_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Codigos de error (LcError.code). */
#define LC_OK 0
#define LC_ERR_UNKNOWN_FORMAT 1
#define LC_ERR_TRUNCATED 2
#define LC_ERR_CORRUPT 3
#define LC_ERR_UNSUPPORTED_VERSION 4
#define LC_ERR_ENCRYPTED 5
#define LC_ERR_LIMIT 6
#define LC_ERR_IO 7
#define LC_ERR_INVALID_ARGUMENT 8
#define LC_ERR_PANIC 9

/* LcInfo.format */
#define LC_FORMAT_DWG 0
#define LC_FORMAT_DXF 1
#define LC_FORMAT_DXF_BINARY 2

/* Grosores especiales (lineweight, en centesimas de mm). */
#define LC_LW_BYLAYER (-1)
#define LC_LW_BYBLOCK (-2)
#define LC_LW_DEFAULT (-3)

/* LcPolyline.class: para el nivel de detalle. */
#define LC_CLASS_LINE 0
#define LC_CLASS_CURVE 1
#define LC_CLASS_FILL 2
#define LC_CLASS_HATCH 3
#define LC_CLASS_POINT 4

/* Bit en LcPolyline.color / LcText.color: el color 7 (blanco sobre fondo oscuro, negro sobre claro). */
#define LC_COLOR_7 0x01000000u

/* lc_struct_size(kind) */
#define LC_STRUCT_ERROR 0
#define LC_STRUCT_INFO 1
#define LC_STRUCT_LAYER 2
#define LC_STRUCT_LINETYPE 3
#define LC_STRUCT_STYLE 4
#define LC_STRUCT_BLOCK 5
#define LC_STRUCT_LAYOUT 6
#define LC_STRUCT_ENTITY 7
#define LC_STRUCT_TESS_OPTIONS 8
#define LC_STRUCT_POLYLINE 9
#define LC_STRUCT_TEXT 10
#define LC_STRUCT_MODEL3D_OPTIONS 11
#define LC_STRUCT_MODEL3D_INFO 12
#define LC_STRUCT_MESH3D 13
#define LC_STRUCT_PLACED3D 14

typedef struct LcDrawing LcDrawing;
typedef struct LcMesh LcMesh;
typedef struct LcModel3d LcModel3d;
typedef struct LcEntityMesh3d LcEntityMesh3d;

/* Opciones del modelo 3D: todo a 0 = lo de por defecto (salvo level y mesh_level: -1). */
typedef struct LcModel3dOptions {
    int32_t level;              /* detalle 0 (bajo) a 3 (maximo); -1 = 2 */
    int32_t mesh_level;         /* suavizado de los MESH; -1 = el del plano */
    double relative_tolerance;  /* desvio de las cuerdas / tamano de cada solido; 0 = el del nivel */
    double tolerance;           /* desvio absoluto maximo (unidades del plano); 0 = sin tope */
    double angle;               /* angulo maximo entre normales vecinas (radianes); 0 = el del nivel */
    uint64_t max_triangles;     /* 0 = 20 millones */
    uint8_t include_hidden_layers;
    uint8_t threads;            /* hilos para teselar los solidos ACIS: 0 = los de la maquina (hasta 8), 1 = sin hilos */
    uint8_t _reserved[6];
} LcModel3dOptions;

typedef struct LcModel3dInfo {
    uint32_t mesh_count;
    uint32_t block_count;
    uint32_t placed_count;      /* partes colocadas en el mundo (lc_model3d_placed_get) */
    uint32_t layer_count;
    uint64_t triangle_count;          /* de las mallas, sin repetir */
    uint64_t placed_triangle_count;   /* de todo lo colocado */
    uint32_t has_bbox;
    uint32_t truncated;         /* 1 si se paro por max_triangles */
    double bbox_min[3];
    double bbox_max[3];
    double meters_per_unit;     /* de $INSUNITS (1 si no la trae) */
    uint32_t acis_faces_exact;
    uint32_t acis_faces_approx; /* caras sin superficie evaluable, en el plano de sus lazos */
    uint32_t acis_faces_failed;
    uint32_t acis_unreadable;   /* modelos ACIS que no se pudieron leer */
} LcModel3dInfo;

/* Una malla, en el sistema de su bloque (o del mundo si es del espacio modelo). */
typedef struct LcMesh3d {
    uint32_t vertex_count;
    uint32_t index_count;
    const double *positions;    /* x, y, z por vertice */
    const double *normals;      /* unitarias, una por vertice */
    const uint32_t *indices;    /* triangulos antihorarios vistos desde fuera */
    uint32_t double_sided;      /* 1: se ve por los dos lados (laminas, 3DFACE, espesores) */
    uint32_t _reserved;
} LcMesh3d;

/* Una malla colocada en el mundo: p' = M p + t. */
typedef struct LcPlaced3d {
    uint64_t handle;
    uint32_t mesh;
    uint32_t layer;
    uint32_t color;             /* 0xAARRGGBB ya resuelto (capa, PorBloque del INSERT...) */
    uint32_t _reserved;
    double matrix[12];          /* 3x3 por filas y la traslacion */
    const char *entity_type;    /* "3DSOLID", "MESH"... (propiedad del modelo) */
} LcPlaced3d;

typedef struct LcError {
    int32_t code;          /* LC_OK o LC_ERR_* */
    char message[256];     /* UTF-8, en espanol, terminado en NUL */
} LcError;

typedef struct LcInfo {
    int32_t format;        /* LC_FORMAT_* */
    int32_t version;       /* 12, 13, 14, 2000, 2004, 2007, 2010, 2013, 2018 */
    const char *version_code;  /* «AC1032»... */
    int32_t insunits;      /* $INSUNITS: 0 sin unidad, 1 pulgadas, 2 pies, 4 mm, 5 cm, 6 m... */
    int32_t lunits;
    int32_t measurement;   /* 0 imperial, 1 metrico, -1 sin dato */
    uint8_t has_extents;   /* 1 si ext_min/ext_max valen ($EXTMIN/$EXTMAX) */
    uint8_t _reserved[3];
    double ext_min[3], ext_max[3];
    double ltscale;
    uint32_t layer_count, linetype_count, style_count, block_count, layout_count;
    uint32_t model_block;  /* el indice del espacio modelo en lc_block_get */
    uint32_t warning_count;  /* lc_warning(p, i) */
    uint32_t _reserved2;
} LcInfo;

typedef struct LcLayer {
    const char *name;
    const char *linetype;
    uint32_t rgb;          /* 0xRRGGBB */
    int32_t aci;           /* indice ACI (para RGB, el mas cercano) */
    int16_t lineweight;    /* centesimas de mm o LC_LW_* */
    uint8_t on, frozen, locked, plot;
    uint8_t _reserved[2];
} LcLayer;

typedef struct LcLinetype {
    const char *name, *description;
    double length;
    uint32_t dash_count;   /* dashes[0..dash_count]: positivo raya, negativo hueco, 0 punto */
    uint32_t _reserved;
    const double *dashes;
} LcLinetype;

typedef struct LcTextStyle {
    const char *name;
    const char *font;      /* fichero: «romans.shx», «arial.ttf»... */
    const char *bigfont;
    const char *ttf_family;  /* familia TrueType («Arial») o NULL */
    double height, width_factor, oblique;
    uint8_t is_ttf, is_shape;
    uint8_t _reserved[6];
} LcTextStyle;

typedef struct LcBlock {
    const char *name;      /* «*Model_Space», «*Paper_Space», «*U12», «PUERTA»... */
    const char *xref_path;
    double base[3];
    uint32_t entity_count;
    uint8_t anonymous, xref, is_model, is_paper;
} LcBlock;

typedef struct LcLayout {
    const char *name;
    const char *block;     /* el bloque con su contenido */
    int32_t tab_order;
    int32_t _reserved;
    double lim_min[2], lim_max[2];
} LcLayout;

typedef struct LcEntity {
    const char *type_name; /* nombre DXF: «LINE», «LWPOLYLINE», «INSERT», «HATCH»... */
    uint64_t handle;
    uint32_t layer;        /* indice en lc_layer_get */
    int32_t aci;           /* 256 por capa, 0 por bloque, 1-255; para RGB, el mas cercano */
    uint32_t rgb;          /* 0xRRGGBB si el color es concreto; si no, 0 */
    uint8_t true_color, invisible;
    int16_t lineweight;
    uint8_t has_bbox;
    uint8_t _reserved[7];
    double bbox_min[2], bbox_max[2];  /* en el sistema del bloque */
} LcEntity;

#define LC_TESS_NO_WIREFRAME_3D 1 /* no dibujar en alambre (sus aristas) los solidos, superficies y MESH */
#define LC_TESS_NO_JOIN 2         /* no unir en una polilinea los trazos seguidos que se tocan */

typedef struct LcTessOptions {
    double tolerance;      /* error de cuerda en unidades del plano; 0 = automatica (diagonal / 4000) */
    const char *layout;    /* nombre de la presentacion; NULL = el espacio modelo */
    uint8_t include_hidden_layers;
    uint8_t hatch_patterns;  /* 1: rayar los sombreados con su patron; 0: solo su contorno */
    uint8_t linetypes;       /* 1: trocear rectas y curvas con su tipo de linea (a rayas); 0: continuas */
    uint8_t flags;           /* LC_TESS_NO_WIREFRAME_3D | LC_TESS_NO_JOIN; 0 = lo de por defecto */
    uint32_t max_points;   /* 0 = 50 millones */
} LcTessOptions;

typedef struct LcPolyline {
    uint32_t layer;        /* capa efectiva (heredada del INSERT si era la 0) */
    uint32_t color;        /* 0xRRGGBB o LC_COLOR_7 */
    int16_t lineweight;
    uint8_t class_;        /* LC_CLASS_* */
    uint8_t closed, filled;
    uint8_t _reserved[3];
    uint32_t group;        /* los rellenos de un mismo HATCH comparten grupo (par-impar) */
    uint32_t point_count;
    const double *points;  /* x0, y0, x1, y1... en coordenadas del mundo */
    double bbox_min[2], bbox_max[2];
} LcPolyline;

typedef struct LcText {
    uint32_t layer, color;
    const char *text;      /* sin codigos de formato; '\n' entre lineas */
    const char *style;
    double pos[2];
    double height, rotation, width_factor;
    double bbox_min[2], bbox_max[2];  /* aproximada */
} LcText;

/* ── abrir / cerrar ── */
const char *lc_version(void);
/* Lee desde memoria. NULL si falla (detalle en err, que puede ser NULL). */
LcDrawing *lc_open_bytes(const uint8_t *data, size_t len, LcError *err);
#ifndef __wasm__
LcDrawing *lc_open_path(const char *path_utf8, LcError *err);
#endif
void lc_free(LcDrawing *p);
/* Mensaje del ultimo error de este hilo ("" si no hubo). Vale hasta el proximo error del hilo. */
const char *lc_error_message(void);

/* ── el plano ── */
int32_t lc_info(const LcDrawing *p, LcInfo *out);
const char *lc_warning(const LcDrawing *p, size_t i);
int32_t lc_layer_get(const LcDrawing *p, size_t i, LcLayer *out);
int32_t lc_linetype_get(const LcDrawing *p, size_t i, LcLinetype *out);
int32_t lc_style_get(const LcDrawing *p, size_t i, LcTextStyle *out);
int32_t lc_block_get(const LcDrawing *p, size_t i, LcBlock *out);
int64_t lc_block_index(const LcDrawing *p, const char *name);   /* -1 si no esta */
int32_t lc_layout_get(const LcDrawing *p, size_t i, LcLayout *out);
/* La entidad i del bloque block (indice de lc_block_get). */
int32_t lc_entity_get(const LcDrawing *p, size_t block, size_t i, LcEntity *out);
/* Su geometria completa en JSON. Liberar con lc_string_free. */
char *lc_entity_json(const LcDrawing *p, size_t block, size_t i);

/* ── JSON ── */
/* Todo el plano en JSON (modelo de la libreria, claves en espanol). Liberar con lc_string_free (no free). */
char *lc_to_json(const LcDrawing *p);
/* El plano como DXF R12 (ASCII), el que abre cualquier programa de CAD. Liberar con lc_string_free. */
char *lc_to_dxf(const LcDrawing *p);
void lc_string_free(char *s);

/* ── teselado: polilineas listas para pintar ── */
/* opts puede ser NULL. */
LcMesh *lc_tessellate(const LcDrawing *p, const LcTessOptions *opts, LcError *err);
/* Nivel de detalle: otra version, simplificada a tolerance (liberarla tambien). */
LcMesh *lc_mesh_simplified(const LcMesh *m, double tolerance);
void lc_mesh_free(LcMesh *m);
size_t lc_mesh_polyline_count(const LcMesh *m);
size_t lc_mesh_point_count(const LcMesh *m);
double lc_mesh_tolerance(const LcMesh *m);
int32_t lc_mesh_bounds(const LcMesh *m, double min[2], double max[2]);
int32_t lc_mesh_polyline_get(const LcMesh *m, size_t i, LcPolyline *out);
size_t lc_mesh_text_count(const LcMesh *m);
int32_t lc_mesh_text_get(const LcMesh *m, size_t i, LcText *out);
/* Indices de lo que se pinta en una vista con px_per_unit pixeles por unidad. moving = 1 mientras se
 * arrastra; level 0-3 (como CalidadDelPlano de Android). Escribe hasta cap indices y devuelve cuantos hay. */
size_t lc_mesh_visible(const LcMesh *m, const double view_min[2], const double view_max[2], double px_per_unit,
                       int32_t moving, int32_t level, uint32_t *out, size_t cap);
/* Todo el teselado en un bufer «LCM1» (formato en crates/lector-cad-ffi/src/lib.rs, `empaquetar`). */
uint8_t *lc_mesh_pack(const LcMesh *m, size_t *len);
void lc_buffer_free(uint8_t *p, size_t len);

/* ── modelo 3D: solidos ACIS, MESH, mallas de caras, 3DFACE y espesores ── */
/* opts puede ser NULL. Los punteros que dan las funciones valen hasta lc_model3d_free. */
LcModel3d *lc_model3d(const LcDrawing *p, const LcModel3dOptions *opts, LcError *err);
void lc_model3d_free(LcModel3d *m);
int32_t lc_model3d_info(const LcModel3d *m, LcModel3dInfo *out);
int32_t lc_model3d_mesh_get(const LcModel3d *m, size_t i, LcMesh3d *out);
int32_t lc_model3d_placed_get(const LcModel3d *m, size_t i, LcPlaced3d *out);
/* La malla 3D de UNA entidad (la i del bloque block, como en lc_entity_get) en SUS coordenadas, las de su
 * bloque: no despliega INSERT ni aplica su matriz (eso lo hace quien recorre el plano por su cuenta). NULL si la
 * entidad no tiene nada 3D (err.code = LC_OK) o si su modelo ACIS no se puede leer (err.code = LC_ERR_*).
 * De opts usa level, mesh_level, las tolerancias, angle y max_triangles. */
LcEntityMesh3d *lc_entity_mesh3d(const LcDrawing *p, size_t block, size_t i, const LcModel3dOptions *opts,
                                 LcError *err);
/* La malla (punteros validos hasta lc_entity_mesh3d_free) y, si faces no es NULL, las caras ACIS exactas,
 * aproximadas (membrana entre sus aristas) y fallidas. 1 si hay malla. */
int32_t lc_entity_mesh3d_get(const LcEntityMesh3d *m, LcMesh3d *out, uint32_t faces[3]);
void lc_entity_mesh3d_free(LcEntityMesh3d *m);
/* El modelo en un bufer «LC3D» (little-endian; liberar con lc_buffer_free):
 *   "LC3D", u32 version (1), f64 metros_por_unidad, f64 origen[3], u32 tiene_caja, f64 caja[6],
 *   u32 n_capas  y por capa:  u32 largo + nombre UTF-8, u8 rgba[4], u32 flags (bit 0 visible),
 *   u32 n_mallas y por malla: u32 n_vert, u32 n_ind, u32 flags (bit 0 dos caras),
 *                             f32 pos[3n] (las del espacio modelo con el origen restado), f32 nor[3n], u32 ind[k],
 *   u32 n_bloques (el ultimo es el espacio modelo) y por bloque: u32 largo + nombre,
 *     u32 n_partes     y por parte:     u64 handle, u32 malla, i32 capa (-1 la del INSERT), u8 rgba[4],
 *                                       u32 flags (bit 0 color del INSERT),
 *     u32 n_ejemplares y por ejemplar:  u64 handle, u32 bloque, i32 capa, u8 rgba[4], u32 flags,
 *                                       f32 m[12] (3x3 por filas y la traslacion; la del espacio
 *                                       modelo con el origen restado). */
uint8_t *lc_model3d_pack(const LcModel3d *m, size_t *len);

/* ── Wasm ── */
#ifdef __wasm__
uint8_t *lc_alloc(size_t len);              /* memoria del modulo para copiar el archivo desde JavaScript */
void lc_dealloc(uint8_t *p, size_t len);
#endif

/* ── ABI ── */
size_t lc_struct_size(int32_t kind);   /* sizeof de cada estructura del lado de Rust (LC_STRUCT_*) */

#ifdef __cplusplus
}
#endif

#endif /* LECTOR_CAD_H */
