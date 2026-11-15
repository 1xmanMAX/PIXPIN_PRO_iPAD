/* Prueba de la API en C: lee el archivo de argv[1] e imprime un resumen. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "lector_project.h"

int main(int argc, char **argv) {
    if (argc < 2) return 2;
    if (lp_tamano_de_error() != sizeof(LpError)) {
        fprintf(stderr, "LpError no mide lo mismo que en la biblioteca\n");
        return 3;
    }
    FILE *f = fopen(argv[1], "rb");
    if (!f) return 4;
    fseek(f, 0, SEEK_END);
    long n = ftell(f);
    fseek(f, 0, SEEK_SET);
    uint8_t *datos = malloc(n > 0 ? (size_t)n : 1);
    if (fread(datos, 1, (size_t)n, f) != (size_t)n) return 5;
    fclose(f);

    LpError e;
    LpProyecto *p = lp_leer(datos, (size_t)n, argv[1], &e);
    if (!p) {
        printf("error %d: %s\n", e.codigo, e.mensaje);
        free(datos);
        return 0;
    }
    printf("version %s\n", lp_version());
    printf("formato %d origen %s tareas %zu recursos %zu asignaciones %zu calendarios %zu\n", lp_detectar(datos, (size_t)n, argv[1]),
           lp_origen(p), lp_numero_de_tareas(p), lp_numero_de_recursos(p), lp_numero_de_asignaciones(p), lp_numero_de_calendarios(p));
    printf("json %zu cronograma %s\n", strlen(lp_json(p)), lp_cronograma_json(p));
    lp_liberar(p);

    char *s = lp_leer_json(datos, (size_t)n, NULL, 1, &e);
    printf("de una vez %s\n", s ? "si" : "no");
    lp_liberar_cadena(s);

    /* Un archivo que no es de Project. */
    const uint8_t basura[] = "hola";
    p = lp_leer(basura, 4, NULL, &e);
    printf("basura %s %d\n", p ? "leida" : "rechazada", e.codigo);
    free(datos);
    return 0;
}
