// Prueba del modulo Wasm con Node: lee un archivo y escribe el resumen para el visor.
//   cargo build --release -p lector-project-ffi --target wasm32-unknown-unknown
//   node prueba.mjs <lector_project.wasm> <archivo>
import { readFileSync } from 'node:fs';

const [, , rutaWasm, rutaArchivo] = process.argv;
const { instance } = await WebAssembly.instantiate(readFileSync(rutaWasm), {});
const lp = instance.exports;

const datos = readFileSync(rutaArchivo);
const ptr = lp.lp_reservar(datos.length);
new Uint8Array(lp.memory.buffer, ptr, datos.length).set(datos);
const error = lp.lp_reservar(260); // LpError: int32 + char[256]
const cadena = (p) => {
    const m = new Uint8Array(lp.memory.buffer);
    let fin = p;
    while (m[fin] !== 0) fin++;
    return new TextDecoder().decode(m.subarray(p, fin));
};
const json = lp.lp_leer_json(ptr, datos.length, 0, 1, error);
if (json === 0) {
    const codigo = new Int32Array(lp.memory.buffer, error, 1)[0];
    console.log(`error ${codigo}: ${cadena(error + 4)}`);
} else {
    const r = JSON.parse(cadena(json));
    console.log(`${r.origen}: «${r.titulo}», ${r.tareas.length} tareas, ${r.libres?.length ?? 0} dias no laborables`);
    lp.lp_liberar_cadena(json);
}
lp.lp_soltar(error, 260);
lp.lp_soltar(ptr, datos.length);
