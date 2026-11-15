// Mutacion de muestras sobre el modulo Wasm (32 bits): truncados, bytes cambiados y bloques a
// 0xFF con un generador de semilla fija. Un panico detiene el modulo (trap) y aqui se cuenta.
//   node mutacion.mjs <lector_project.wasm> <carpeta de muestras> [rondas=8] [una de cada N=1]
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';

const [, , rutaWasm, raiz, rondasTxt = '8', cadaTxt = '1'] = process.argv;
const modulo = new WebAssembly.Module(readFileSync(rutaWasm));
const rondas = Number(rondasTxt);
const cada = Number(cadaTxt);

function archivos(dir) {
    const salida = [];
    for (const n of readdirSync(dir).sort()) {
        const p = join(dir, n);
        if (statSync(p).isDirectory()) salida.push(...archivos(p));
        else if (/\.(mpp|mpt|mpx|xml|xer)$/i.test(n)) salida.push(p);
    }
    return salida;
}

let semilla = 0x12345678;
const azar = (n) => {
    semilla ^= semilla << 13; semilla >>>= 0;
    semilla ^= semilla >>> 17;
    semilla ^= semilla << 5; semilla >>>= 0;
    return n > 0 ? semilla % n : 0;
};

let lp = new WebAssembly.Instance(modulo, {}).exports;
let pruebas = 0, fallos = 0, leidos = 0;
function probar(datos, que) {
    pruebas++;
    try {
        const ptr = lp.lp_reservar(datos.length);
        new Uint8Array(lp.memory.buffer, ptr, datos.length).set(datos);
        const json = lp.lp_leer_json(ptr, datos.length, 0, 1, 0);
        if (json !== 0) { leidos++; lp.lp_liberar_cadena(json); }
        lp.lp_soltar(ptr, datos.length);
    } catch (e) {
        fallos++;
        if (fallos <= 20) console.log(`PANICO: ${que}: ${e.message}`);
        lp = new WebAssembly.Instance(modulo, {}).exports; // el modulo quedo inservible
    }
}

const lista = archivos(raiz).filter((_, i) => i % cada === 0);
for (const f of lista) {
    const original = readFileSync(f);
    const n = original.length;
    probar(original, `${f} tal cual`);
    for (const k of [1, 2, 3, 5, 8, 13]) probar(original.subarray(0, Math.floor(n * k / 16)), `${f} truncado ${k}/16`);
    probar(original.subarray(0, Math.min(n, 511)), `${f} truncado a 511`);
    for (let r = 0; r < rondas; r++) {
        const m = Uint8Array.from(original);
        const cuantos = 1 + azar(64);
        for (let j = 0; j < cuantos; j++) m[azar(n)] = azar(256);
        probar(m, `${f} alterado ronda ${r}`);
        if (r % 2 === 0) {
            const b = Uint8Array.from(original);
            const i = azar(n);
            b.fill(0xFF, i, Math.min(n, i + 4096));
            probar(b, `${f} bloque 0xFF ronda ${r}`);
        }
    }
}
console.log(`${lista.length} archivos, ${pruebas} pruebas, ${leidos} leidas, ${fallos} panicos`);
process.exit(fallos === 0 ? 0 : 1);
