/*
 * pixpinpdf.h — la interfaz C de lector-pdf (opción `c` de la crate; ver src/capi.rs y docs/teselas.md).
 *
 * Compilar la DLL en Windows:   cargo build --release --no-default-features --features "paralelo c"
 *   -> target/release/pixpinpdf.dll (+ pixpinpdf.dll.lib con MSVC, libpixpinpdf.dll.a con GNU)
 *
 * Códigos: >= 0 bien (avisos PXPDF_AVISO_*), -1 fallo (pxpdf_ultimo_error), -2 cancelado, -3 falta la contraseña.
 * Píxeles: RGBA premultiplicado (BGRA con en_bgra != 0, el de los mapas de bits de Windows).
 * Un PxPdf* se puede usar desde varios hilos a la vez; se cierra una vez, cuando nadie lo usa.
 *
 * Teselas: el píxel (px, py) de la tesela (tx, ty) de `lado` px a `escala` px por punto cubre los puntos de la vista
 * [(tx*lado + px)/escala, (tx*lado + px + 1)/escala). Dibujarlas en ese rectángulo (en coma flotante) hace que encajen
 * entre ellas, entre niveles y con la página entera, sin que el texto se mueva al cambiar de aumento.
 * Niveles de la pirámide: escala = escala_base * pxpdf_factor(n), n = pxpdf_nivel_para(aumento, 1.08, maximo).
 */
#ifndef PIXPINPDF_H
#define PIXPINPDF_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct PxPdf PxPdf;

#define PXPDF_AVISO_JPX 1
#define PXPDF_AVISO_JBIG2 2
#define PXPDF_AVISO_IMAGEN 4
#define PXPDF_AVISO_FUENTE 8
#define PXPDF_AVISO_LIMITE 16
#define PXPDF_AVISO_SOMBREADO 32

const char *pxpdf_version(void);
PxPdf *pxpdf_abrir(const char *ruta_utf8, const char *clave_utf8_o_null);
void pxpdf_cerrar(PxPdf *d);
size_t pxpdf_ultimo_error(char *buf, size_t cap);

int pxpdf_paginas(const PxPdf *d);
int pxpdf_tamano(const PxPdf *d, int pagina, double *ancho_pt, double *alto_pt);

int pxpdf_dibujar(const PxPdf *d, int pagina, double escala_x, double escala_y, double desp_x, double desp_y,
                  uint8_t *destino, int ancho, int alto, uint32_t fondo_argb, int en_bgra);

int pxpdf_nivel_para(double aumento, double tolerancia, int maximo);
double pxpdf_factor(int nivel);

/* Funciones de la CPU, detectadas al ejecutar (dic-2026, docs/procesadores.md). */
#define PXPDF_CPU_NEON 1u
#define PXPDF_CPU_DOTPROD 2u
#define PXPDF_CPU_FP16 4u
#define PXPDF_CPU_I8MM 8u
#define PXPDF_CPU_SVE 16u
#define PXPDF_CPU_CRC 32u
#define PXPDF_CPU_AES 64u
#define PXPDF_CPU_LSE 128u
#define PXPDF_CPU_COMPILADA_CON_NEON 256u
#define PXPDF_CPU_SSE41 512u
#define PXPDF_CPU_AVX2 1024u
uint32_t pxpdf_funciones_cpu(void);
int pxpdf_tesela(const PxPdf *d, int pagina, double escala, int lado, int64_t tx, int64_t ty,
                 uint8_t *destino, uint32_t fondo_argb, int en_bgra);
int pxpdf_teselas(const PxPdf *d, int pagina, double escala, int lado, int n, const int64_t *xs, const int64_t *ys,
                  uint8_t *destino, uint32_t fondo_argb, int en_bgra, int hilos);

void pxpdf_tope(const PxPdf *d, uint64_t bytes);
uint64_t pxpdf_memoria(const PxPdf *d);
void pxpdf_vaciar(const PxPdf *d);
void pxpdf_cancelar(const PxPdf *d);
void pxpdf_seguir(const PxPdf *d);

/* Tomar del PDF (dic-2026, ver docs/tomar.md). Coordenadas en puntos de la vista (desde arriba a la izquierda de lo
 * que se ve). Devuelven memoria de la librería (NULL si falla: ver pxpdf_ultimo_error) que se suelta con
 * pxpdf_liberar(p, largo, es_cadena); las cadenas (JSON y texto) acaban en 0, que no cuenta en *largo. */
#define PXPDF_TOMAR_SVG 0
#define PXPDF_TOMAR_PDF 1
#define PXPDF_TOMAR_PNG 2
char *pxpdf_tomar_tocar(const PxPdf *d, int pagina, double x, double y, double tol, int nivel, size_t *largo);
char *pxpdf_tomar_region(const PxPdf *d, int pagina, const double *xy, int n_puntos, size_t *largo);
char *pxpdf_tomar_elementos(const PxPdf *d, int pagina, double x0, double y0, double x1, double y1, int max, size_t *largo);
uint8_t *pxpdf_tomar_exportar(const PxPdf *d, int pagina, const uint32_t *ordenes, int n, const double *recorte_xy, int n_recorte,
                              int formato, double escala, uint32_t color_argb, int sin_blanco, double grosor_min, int texto,
                              size_t *largo);
uint8_t *pxpdf_tomar_original(const PxPdf *d, int pagina, uint32_t orden, size_t *largo);
char *pxpdf_tomar_texto(const PxPdf *d, int pagina, const uint32_t *ordenes, int n, const double *recorte_xy, int n_recorte,
                        size_t *largo);
void pxpdf_liberar(void *p, size_t largo, int es_cadena);

#ifdef __cplusplus
}
#endif
#endif
