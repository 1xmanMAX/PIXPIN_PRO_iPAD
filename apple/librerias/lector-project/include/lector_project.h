/*
 * lector_project.h — API en C de lector-project: cronogramas de MS Project (.mpp/.mpt de Project 98 a 2024,
 * MSPDI XML, MPX) y de Primavera P6 (XER), leidos desde los bytes del archivo.
 * Copyright (c) 2026 Max Anthony Mamani Maquera. Todos los derechos reservados.
 *
 * Escrito a mano y mantenido junto a crates/lector-project-ffi/src/lib.rs: la prueba
 * `cargo test -p lector-project-ffi --test prueba_c` compila un programa en C contra este archivo.
 *
 * Reglas:
 *  - LpProyecto* es opaco y se libera con lp_liberar(). Las cadenas que devuelven lp_json(),
 *    lp_cronograma_json() y lp_origen() son del proyecto: valen hasta liberarlo y no se liberan aparte.
 *    lp_json() y lp_cronograma_json() calculan el texto la primera vez: no llamarlas a la vez sobre el mismo
 *    proyecto desde dos hilos.
 *  - La cadena de lp_leer_json() es de quien llama: se libera con lp_liberar_cadena().
 *  - Todas las cadenas son UTF-8 terminadas en NUL; los mensajes de error van en espanol.
 *  - Un archivo malo da un codigo de error, nunca aborta el programa. Ningun panico cruza la frontera: un
 *    fallo interno da LP_ERR_INTERNO.
 *
 * El JSON de lp_json() es el modelo completo (propiedades, tareas, recursos, asignaciones, calendarios, alias);
 * el de lp_cronograma_json(), el resumen para un visor: ver el README.
 */
#ifndef LECTOR_PROJECT_H
#define LECTOR_PROJECT_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Codigos de error (LpError.codigo). */
#define LP_OK 0
#define LP_ERR_FORMATO_DESCONOCIDO 1 /* no es ninguno de los formatos admitidos */
#define LP_ERR_CORTADO 2             /* faltan datos imprescindibles */
#define LP_ERR_DANADO 3              /* una estructura no cuadra */
#define LP_ERR_VERSION 4             /* Project 4.x/95 u otra version no soportada */
#define LP_ERR_CONTRASENA 5          /* el .mpp tiene contrasena de lectura */
#define LP_ERR_XML 6                 /* XML mal formado, con DTD o con otra raiz */
#define LP_ERR_SIN_TAREAS 7          /* se entiende pero no hay nada que leer */
#define LP_ERR_ARGUMENTO 8           /* argumento invalido (datos NULL) */
#define LP_ERR_INTERNO 9             /* fallo interno del lector */

/* lp_detectar() */
#define LP_FORMATO_DESCONOCIDO 0
#define LP_FORMATO_MPP 1
#define LP_FORMATO_MSPDI 2
#define LP_FORMATO_MPX 3
#define LP_FORMATO_XER 4

typedef struct LpProyecto LpProyecto;

typedef struct LpError {
    int32_t codigo;
    char mensaje[256];
} LpError;

/* Lee un proyecto. `nombre` (el del archivo; puede ser NULL) solo sirve para reconocer el formato por la
 * extension cuando los bytes no bastan. Devuelve NULL si falla y llena `error` (que puede ser NULL). */
LpProyecto *lp_leer(const uint8_t *datos, size_t n, const char *nombre, LpError *error);
void lp_liberar(LpProyecto *p);

const char *lp_json(LpProyecto *p);
const char *lp_cronograma_json(LpProyecto *p);
/* «MSP 8», «MSP 9», «MSP 12», «MSP 14», «MSPDI», «MPX» o «P6 XER». */
const char *lp_origen(const LpProyecto *p);
size_t lp_numero_de_tareas(const LpProyecto *p);
size_t lp_numero_de_recursos(const LpProyecto *p);
size_t lp_numero_de_asignaciones(const LpProyecto *p);
size_t lp_numero_de_calendarios(const LpProyecto *p);

/* De una vez: leer y devolver el JSON (cronograma != 0: el resumen para el visor). Liberar con
 * lp_liberar_cadena(). */
char *lp_leer_json(const uint8_t *datos, size_t n, const char *nombre, int32_t cronograma, LpError *error);
void lp_liberar_cadena(char *s);

int32_t lp_detectar(const uint8_t *datos, size_t n, const char *nombre);
const char *lp_version(void);
size_t lp_tamano_de_error(void);

#ifdef __wasm__
/* Wasm: memoria del modulo para que el anfitrion copie el archivo. */
uint8_t *lp_reservar(size_t n);
void lp_soltar(uint8_t *ptr, size_t n);
#endif

#ifdef __cplusplus
}
#endif

#endif /* LECTOR_PROJECT_H */
