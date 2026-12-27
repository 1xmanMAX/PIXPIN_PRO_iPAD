// El lienzo del iPad: las herramientas y la barra (datos, sin pantalla), el
// reloj del gesto de pararse (con un programador de mentira), y por el
// puente de verdad: dibujar, guardar 1 s despues y volver a abrir; la vista
// de UIKit que pinta; la miniatura; y el lienzo que nace con una foto.

import Foundation
import PixPinCore
@testable import PixPinKit
import SwiftUI
import UIKit
import XCTest

/// Una carpeta temporal nueva para una prueba.
private func carpetaTemporalLienzo(_ nombre: String) throws -> URL {
    let url = FileManager.default.temporaryDirectory
        .appendingPathComponent("pixpin-lienzo-\(nombre)-\(UUID().uuidString)", isDirectory: true)
    try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
    return url
}

/// Un trazo a mano de `pasos` avisos desde `(x, y)`.
private func trazo(_ ed: EditorLienzo, x: Float, y: Float, pasos: Int = 20) {
    _ = ed.puntero(fase: .pulsar, x: x, y: y, presion: 0.5, modificadores: 0, zoom: 1)
    for i in 1...pasos {
        let t = Float(i)
        _ = ed.puntero(fase: .mover, x: x + t * 5, y: y + sin(t * 0.6) * 15, presion: 0.6,
                       modificadores: 0, zoom: 1)
    }
    _ = ed.puntero(fase: .soltar, x: x + Float(pasos) * 5, y: y, presion: nil, modificadores: 0, zoom: 1)
}

/// Cuantos pixeles oscuros (y no transparentes) tiene una imagen, mirando
/// uno de cada `paso`.
private func oscuros(_ img: CGImage, paso: Int = 2) -> Int {
    let w = img.width, h = img.height
    guard let ctx = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4,
                              space: CGColorSpaceCreateDeviceRGB(),
                              bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue),
          let datos = ctx.data else { return 0 }
    ctx.draw(img, in: CGRect(x: 0, y: 0, width: w, height: h))
    let p = datos.bindMemory(to: UInt8.self, capacity: w * h * 4)
    var n = 0
    for y in stride(from: 0, to: h, by: paso) {
        for x in stride(from: 0, to: w, by: paso) {
            let i = (y * w + x) * 4
            let brillo = (Int(p[i]) + Int(p[i + 1]) + Int(p[i + 2])) / 3
            if p[i + 3] > 128, brillo < 128 { n += 1 }
        }
    }
    return n
}

/// Un programador que no espera: apunta lo programado y lo dispara a mano.
private final class ProgramadorDePrueba {
    struct Pendiente {
        let segundos: Double
        let accion: () -> Void
        var cancelada = false
    }

    var pendientes: [Pendiente] = []

    var programar: RelojFormaRapida.Programar {
        { [unowned self] segundos, accion in
            self.pendientes.append(Pendiente(segundos: segundos, accion: accion))
            let i = self.pendientes.count - 1
            return { self.pendientes[i].cancelada = true }
        }
    }

    var vivas: [Pendiente] { pendientes.filter { !$0.cancelada } }
}

final class LienzoHerramientasTests: XCTestCase {
    func testLaBarraDelIPadNoLlevaCerrarYTodaHerramientaSeAlcanza() {
        XCTAssertFalse(BotonBarraLienzo.barraIPad.contains(.salir), "cierra la ✕ de la barra del visor")
        var alcanzables = Set<String>()
        for b in BotonBarraLienzo.barraIPad {
            switch b {
            case let .herramienta(id): alcanzables.insert(id)
            case let .grupo(g): g.miembros.forEach { alcanzables.insert($0.id) }
            default: break
            }
        }
        // El marco no va en la barra (Windows 22-oct y el Mac): lo pone el
        // boton del riel de la derecha (`RielMarcasLienzo`) o la C.
        XCTAssertFalse(alcanzables.contains("marco"))
        alcanzables.insert("marco")
        // Compartir e imprimir, en la barra de arriba.
        XCTAssertFalse(alcanzables.contains("compartir"))
        alcanzables.formUnion(["compartir", "imprimir"])
        XCTAssertEqual(alcanzables, Set(HerramientaLienzo.todas.map(\.id)), "ninguna se queda sin boton")
        XCTAssertTrue(BotonBarraLienzo.barraIPad.contains(.deshacer))
        XCTAssertTrue(BotonBarraLienzo.barraIPad.contains(.rehacer))
    }

    func testEnUnIPadDePieLaBarraSeParteEnDosFilas() {
        let botones = BotonBarraLienzo.barraIPad
        // Un iPad de 11" de pie: 834 puntos menos los bordes.
        let corte = BotonBarraLienzo.cortePara(ancho: 834 - 32, en: botones)
        XCTAssertLessThanOrEqual(corte, botones.count)
        if corte < botones.count {
            XCTAssertNotEqual(botones[corte - 1].seccion, botones[corte].seccion, "se parte por un separador")
        }
        // De lado (1194) cabe en una.
        XCTAssertEqual(BotonBarraLienzo.cortePara(ancho: 1194 - 32, en: botones), botones.count)
    }

    func testLasLetrasYLosNumerosDeLosCajetines() {
        XCTAssertEqual(HerramientaLienzo.deTecla("L")?.id, "lapiz")
        XCTAssertEqual(HerramientaLienzo.deTecla("b")?.id, "borrador")
        XCTAssertNil(HerramientaLienzo.deTecla("k"))
        // La «W» es del angulo (Windows); extender no tiene letra.
        XCTAssertEqual(HerramientaLienzo.deTecla("W")?.id, "angulo")
        XCTAssertNil(HerramientaLienzo.con(id: "extender")?.tecla)
        XCTAssertEqual(HerramientaLienzo.con(id: "angulo")?.grupo, .nombrar)
        // Ninguna letra elige dos herramientas.
        let letras = HerramientaLienzo.herramientas.compactMap(\.tecla)
        XCTAssertEqual(Set(letras).count, letras.count)
        XCTAssertEqual(CajetinesLienzo.numero(" 2,5 "), 2.5)
        XCTAssertEqual(CajetinesLienzo.numero("3.25"), 3.25)
        XCTAssertNil(CajetinesLienzo.numero("dos"))
        XCTAssertNil(CajetinesLienzo.numero(""))
    }

    func testElColorDelSelectorLlegaAlMotorEnSRGB() throws {
        let c = try XCTUnwrap(OpcionesEstiloLienzo.estilo(de: Color(.sRGB, red: 1, green: 0.5, blue: 0, opacity: 1)))
        XCTAssertEqual(c.r, 1, accuracy: 0.01)
        XCTAssertEqual(c.g, 0.5, accuracy: 0.01)
        XCTAssertEqual(c.b, 0, accuracy: 0.01)
        XCTAssertTrue(OpcionesEstiloLienzo.igual(OpcionesEstiloLienzo.hex(0xe03131), OpcionesEstiloLienzo.trazos[1].valor))
    }

    /// El punto del estilo: cada color del abanico se encuentra yendo hacia
    /// el, cabe en la pantalla y no se pisa con el de al lado.
    func testElAbanicoDelPuntoDelEstilo() {
        let n = MedidasDelPunto.colores + 1
        let sitios = MedidasDelPunto.sitios(n)
        for (i, p) in sitios.enumerated() {
            XCTAssertEqual(MedidasDelPunto.cual(p, de: n), i)
            XCTAssertEqual(MedidasDelPunto.cual(CGPoint(x: p.x * 0.7, y: p.y * 0.7), de: n), i, "basta con ir hacia el")
            XCTAssertGreaterThan(p.x, -MedidasDelPunto.margen)
            if i > 0 { XCTAssertGreaterThan(hypot(p.x - sitios[i - 1].x, p.y - sitios[i - 1].y), MedidasDelPunto.bola) }
        }
        XCTAssertNil(MedidasDelPunto.cual(CGPoint(x: 5, y: 5), de: n), "volver al punto no cambia nada")
        XCTAssertNil(MedidasDelPunto.cual(CGPoint(x: -90, y: 0), de: n))
        // Las barras: ida y vuelta, y los extremos.
        for v in [0.2, 1, 2, 7.5, 40] {
            XCTAssertEqual(MedidasDelPunto.deBarra(MedidasDelPunto.aBarra(v, MedidasDelPunto.grosores), MedidasDelPunto.grosores), v, accuracy: 1e-6)
        }
        XCTAssertEqual(MedidasDelPunto.deBarra(0, MedidasDelPunto.letras), 6)
        XCTAssertEqual(MedidasDelPunto.deBarra(2, MedidasDelPunto.letras), 240, accuracy: 1e-6)
        // Con poco alto (el iPhone tumbado) las propiedades encogen, no se cortan.
        XCTAssertEqual(MedidasDelPunto.mando(sitio: 600, cuantos: 7), 44)
        XCTAssertLessThanOrEqual(MedidasDelPunto.punto + 14 + 7 * MedidasDelPunto.mando(sitio: 260, cuantos: 7), 260)
        XCTAssertEqual(MedidasDelPunto.opcion(0, de: 4), 0)
        XCTAssertEqual(MedidasDelPunto.opcion(500, de: 4), 3)
        XCTAssertNil(MedidasDelPunto.opcion(-20, de: 4))
        // La fila mas larga cabe en un iPhone de 375 sin tapar el riel.
        let fila = MedidasDelPunto.margen + MedidasDelPunto.punto + MedidasDelPunto.hueco + 6 * MedidasDelPunto.opcion + 8
        XCTAssertLessThan(fila, 375 - 60)
    }

    func testElRelojDelGestoDePararse() {
        let p = ProgramadorDePrueba()
        let reloj = RelojFormaRapida(temblorPx: 8, programar: p.programar)
        reloj.pulsar(en: .zero, esperaMs: 550)
        XCTAssertEqual(p.vivas.count, 1)
        reloj.mover(a: CGPoint(x: 3, y: 3))
        XCTAssertEqual(p.vivas.count, 1, "el temblor de la mano no cuenta")
        reloj.mover(a: CGPoint(x: 40, y: 0))
        XCTAssertEqual(p.vivas.count, 1, "se reprograma: una sola viva")
        XCTAssertEqual(p.pendientes.count, 2)
        reloj.soltar()
        XCTAssertTrue(p.vivas.isEmpty)
        // Caso negativo: sin trazo a mano no hay espera.
        reloj.pulsar(en: .zero, esperaMs: nil)
        XCTAssertFalse(reloj.armado)
    }
}

final class LienzoEditorTests: XCTestCase {
    @MainActor
    func testDibujarConElModeloSeGuardaSoloYSeVuelveAAbrir() throws {
        let carpeta = try carpetaTemporalLienzo("guardar")
        defer { try? FileManager.default.removeItem(at: carpeta) }
        let ruta = carpeta.appendingPathComponent("a.excalidraw").path
        let ed = try EditorLienzo.deFichero(ruta: ruta, crear: true)
        let modelo = ModeloEditorLienzo(editor: ed, referencia: "a")
        let vista = VistaEditorLienzoIPad(modelo: modelo)
        vista.frame = CGRect(x: 0, y: 0, width: 400, height: 300)
        XCTAssertEqual(modelo.herramienta, "lapiz")

        trazo(ed, x: 20, y: 20)
        let guardado = expectation(forNotification: .pixpinLienzoGuardado, object: nil) { aviso in
            (aviso.object as? String) == "a"
        }
        vista.trasCambio()
        XCTAssertTrue(modelo.puedeDeshacer)
        wait(for: [guardado], timeout: 5)
        XCTAssertFalse(ed.sinGuardar())
        XCTAssertEqual(try EditorLienzo.deFichero(ruta: ruta, crear: false).cuantosElementos(), 1)
        let json = try String(contentsOfFile: ruta, encoding: .utf8)
        XCTAssertTrue(json.contains("\"freedraw\""), "el formato de Windows")

        // Deshacer desde la barra, y la goma con el doble toque del Pencil.
        modelo.deshacer()
        XCTAssertEqual(ed.cuantosElementos(), 0)
        modelo.alternarGoma()
        XCTAssertEqual(modelo.herramienta, "borrador")
        modelo.alternarGoma()
        XCTAssertEqual(modelo.herramienta, "lapiz")
    }

    @MainActor
    func testLaVistaPintaLoQueDibujaElEditor() throws {
        let carpeta = try carpetaTemporalLienzo("vista")
        defer { try? FileManager.default.removeItem(at: carpeta) }
        let ed = try EditorLienzo.deFichero(ruta: carpeta.appendingPathComponent("v.excalidraw").path, crear: true)
        trazo(ed, x: 20, y: 20, pasos: 30)
        let modelo = ModeloEditorLienzo(editor: ed)
        let vista = VistaEditorLienzoIPad(modelo: modelo)
        vista.frame = CGRect(x: 0, y: 0, width: 400, height: 300)
        vista.layoutIfNeeded()
        let formato = UIGraphicsImageRendererFormat()
        formato.scale = 1
        // `draw` pinta en el contexto de ahora (el del renderizador), con la
        // Y hacia abajo como en pantalla.
        let img = UIGraphicsImageRenderer(bounds: vista.bounds, format: formato).image { _ in
            if let ctx = UIGraphicsGetCurrentContext() { vista.pintarTodo(en: ctx, vista.bounds) }
        }
        let cg = try XCTUnwrap(img.cgImage)
        XCTAssertGreaterThan(oscuros(cg), 5, "el trazo tiene que verse")
    }

    /// Mover y acercar sin volver a pintar: lo pintado cae donde toca.
    func testLoPintadoSeLlevaASuSitio() {
        typealias C = CuentasDelMovimiento
        let t = CGSize(width: 400, height: 800), centro = CGPoint(x: 200, y: 400)
        let o0 = CGPoint(x: 10, y: 20), o = CGPoint(x: 55, y: -30)
        let m = C.colocar(o0: o0, z0: 2, o: o, z: 3, t: t)
        for q in [CGPoint(x: 0, y: 0), CGPoint(x: 400, y: 800), CGPoint(x: 37, y: 512)] {
            // Donde estaba pintado `q`, en el mundo, y donde se ve ahora.
            let mundo = CGPoint(x: o0.x + q.x / 2, y: o0.y + q.y / 2)
            let ahora = CGPoint(x: (mundo.x - o.x) * 3, y: (mundo.y - o.y) * 3)
            let r = CGPoint(x: q.x - centro.x, y: q.y - centro.y).applying(m)
            XCTAssertEqual(r.x + centro.x, ahora.x, accuracy: 1e-6)
            XCTAssertEqual(r.y + centro.y, ahora.y, accuracy: 1e-6)
        }
        let vista = CGRect(origin: .zero, size: t)
        XCTAssertFalse(C.tocaPintar(k: 1, hoja: vista.offsetBy(dx: 100, dy: 0), lejana: nil, vista: vista))
        XCTAssertTrue(C.tocaPintar(k: 1, hoja: vista.offsetBy(dx: 300, dy: 0), lejana: nil, vista: vista))
        XCTAssertFalse(C.tocaPintar(k: 1, hoja: vista.offsetBy(dx: 300, dy: 0), lejana: vista.insetBy(dx: -50, dy: -50), vista: vista))
        XCTAssertTrue(C.tocaPintar(k: 3, hoja: vista, lejana: nil, vista: vista))
    }

    func testLasFotosSeGuardanALaMedidaDeLaPantalla() throws {
        XCTAssertEqual(FotosAMedida.escalon(natural: 2048, pedido: 3000), 2048)
        XCTAssertEqual(FotosAMedida.escalon(natural: 2048, pedido: 1024), 1024)
        let e = FotosAMedida.escalon(natural: 2048, pedido: 300)
        XCTAssertGreaterThanOrEqual(e, 300)
        XCTAssertLessThan(e, 430)
        let foto = try XCTUnwrap(MapaLienzo.mapa(800, 400)?.makeImage())
        let a = try XCTUnwrap(FotosAMedida.imagen(foto, recorte: nil, ancho: 200))
        XCTAssertEqual(a.width, 200)
        XCTAssertEqual(a.height, 100)
        XCTAssertTrue(FotosAMedida.imagen(foto, recorte: nil, ancho: 200) === a, "la segunda vez no se hace nada")
        XCTAssertEqual(FotosAMedida.imagen(foto, recorte: CGRect(x: 0, y: 0, width: 100, height: 50), ancho: 900)?.width, 100)
    }

    /// El lienzo se abre para mirarlo; el lapiz del riel edita y, otra vez,
    /// con la herramienta que sea, lo quita todo.
    @MainActor
    func testElLapizDelRielEditaYElMismoBotonLoDesactivaTodo() throws {
        let carpeta = try carpetaTemporalLienzo("mirar")
        defer { try? FileManager.default.removeItem(at: carpeta) }
        let ed = try EditorLienzo.deFichero(ruta: carpeta.appendingPathComponent("a.excalidraw").path, crear: true)
        let modelo = ModeloEditorLienzo(editor: ed)
        let vista = VistaEditorLienzoIPad(modelo: modelo)
        modelo.editando = false
        XCTAssertFalse(modelo.sePinta)
        modelo.alternarEdicion()
        XCTAssertTrue(modelo.editando)
        XCTAssertEqual(modelo.herramienta, "lapiz")
        trazo(ed, x: 20, y: 20)
        vista.trasCambio()
        modelo.elegir("seleccion")
        modelo.seleccionarTodo()
        modelo.desplegado = .formas
        XCTAssertEqual(ed.cuantosElegidos(), 1)
        modelo.alternarEdicion()
        XCTAssertFalse(modelo.editando)
        XCTAssertFalse(modelo.sePinta)
        XCTAssertNil(modelo.desplegado)
        XCTAssertEqual(ed.cuantosElegidos(), 0, "lo elegido se suelta")
        XCTAssertEqual(ed.cuantosElementos(), 1, "y el dibujo sigue")
        // El marco del riel, tambien mirando, y sin sacar la barra.
        modelo.alternarMarco()
        XCTAssertTrue(modelo.sePinta)
        XCTAssertFalse(modelo.editando)
        modelo.alternarMarco()
        XCTAssertFalse(modelo.sePinta)
    }

    /// **El grafito se ve en los documentos** (antes, un cuadro gris) y de
    /// noche sale claro.
    func testElGrafitoSePintaEnUnDocumentoYSobrePapelDeNoche() throws {
        let carpeta = try carpetaTemporalLienzo("grafito")
        defer { try? FileManager.default.removeItem(at: carpeta) }
        let ed = try EditorLienzo.deFichero(ruta: carpeta.appendingPathComponent("g.excalidraw").path, crear: true)
        try ed.herramienta(nombre: "grafito")
        trazo(ed, x: 20, y: 20, pasos: 40)
        let leido = try leerLienzo(ed.plano())
        let caja = CGRect(x: 0, y: 0, width: 240, height: 160)
        func pintar(_ l: LienzoLeido, papel: CGFloat) throws -> [UInt8] {
            let ctx = try XCTUnwrap(MapaLienzo.mapa(240, 160))
            ctx.translateBy(x: 0, y: 160)
            ctx.scaleBy(x: 1, y: -1)
            ctx.setFillColor(gray: papel, alpha: 1)
            ctx.fill(caja)
            PintorTintaHoja(lienzo: l).pintar(en: ctx, limites: caja)
            let datos = try XCTUnwrap(ctx.data).assumingMemoryBound(to: UInt8.self)
            return (0 ..< 160).flatMap { y in (0 ..< 240).map { datos[y * ctx.bytesPerRow + $0 * 4] } }
        }
        let dia = try pintar(leido, papel: 1)
        // El grano cambia en cada trazo: se mira que haya raya (el cuadro gris
        // de antes era todo 236) y que el papel de alrededor siga blanco.
        XCTAssertGreaterThan(dia.filter { $0 < 200 }.count, 100, "el grafito, oscuro sobre blanco")
        let zona = try XCTUnwrap(leido.caja).intersection(caja)
        var blancos = 0
        for y in Int(zona.minY) ..< Int(zona.maxY) {
            for x in Int(zona.minX) ..< Int(zona.maxX) where dia[y * 240 + x] == 255 { blancos += 1 }
        }
        XCTAssertGreaterThan(Double(blancos), Double(zona.width * zona.height) * 0.3, "sin cuadro detras")
        var cache: [ColorLienzo: ColorLienzo] = [:]
        let negro = ColorLienzo(r: 0, g: 0, b: 0, a: 1)
        let noche = try pintar(leido.sobrePapel(negro, cache: &cache), papel: 0)
        XCTAssertGreaterThan(noche.filter { $0 > 60 }.count, 100, "y claro sobre negro")
    }

    /// De noche, la letra de dentro de una caja clara sigue oscura; la de
    /// fuera, sobre el papel, se aclara.
    func testLaLetraDeUnaCajaRellenaSeLeeSobreSuRelleno() {
        let tinta = ColorLienzo(r: 0.12, g: 0.12, b: 0.12, a: 1)
        let celeste = ColorLienzo(r: 0.65, g: 0.85, b: 1, a: 1)
        func texto(_ x: CGFloat) -> FiguraLienzo {
            .texto("Hola", origen: CGPoint(x: x, y: 20), tam: 20, anchoMax: 0, familia: "Excalifont",
                   negrita: false, cursiva: false, tinta, angulo: 0, centro: nil)
        }
        let l = LienzoLeido(fondo: ColorLienzo(r: 1, g: 1, b: 1, a: 1), caja: nil, figuras: [
            .relleno(CGPath(rect: CGRect(x: 0, y: 0, width: 100, height: 60), transform: nil), celeste),
            texto(10), texto(200),
        ])
        var cache: [ColorLienzo: ColorLienzo] = [:]
        let colores = l.sobrePapel(ColorLienzo(r: 0, g: 0, b: 0, a: 1), cache: &cache).figuras.compactMap { f -> CGFloat? in
            if case let .texto(_, _, _, _, _, _, _, c, _, _) = f { return c.r }
            return nil
        }
        XCTAssertEqual(colores.count, 2)
        XCTAssertLessThan(colores[0], 0.3, "dentro, oscura")
        XCTAssertGreaterThan(colores[1], 0.5, "fuera, clara")
    }

    func testLaMiniaturaPintaElDibujoEnUnMapaDeBits() throws {
        let carpeta = try carpetaTemporalLienzo("mini")
        defer { try? FileManager.default.removeItem(at: carpeta) }
        let ed = try EditorLienzo.deFichero(ruta: carpeta.appendingPathComponent("m.excalidraw").path, crear: true)
        trazo(ed, x: 0, y: 0, pasos: 40)
        let leido = try leerLienzo(ed.plano())
        let img = try XCTUnwrap(MapaLienzo.imagen(leido, ancho: 440, alto: 308, margen: 16) { _ in nil })
        XCTAssertEqual(img.width, 440)
        XCTAssertEqual(img.height, 308)
        XCTAssertGreaterThan(oscuros(img), 10)
        // Caso negativo: un lienzo vacio es solo papel.
        let vacio = try EditorLienzo.deFichero(ruta: carpeta.appendingPathComponent("v.excalidraw").path, crear: true)
        let enBlanco = try XCTUnwrap(MapaLienzo.imagen(try leerLienzo(vacio.plano()), ancho: 100, alto: 70,
                                                       margen: 4) { _ in nil })
        XCTAssertEqual(oscuros(enBlanco), 0)
    }

    func testElLienzoNaceConLaFotoASuTamano() throws {
        let carpeta = try carpetaTemporalLienzo("foto")
        defer { try? FileManager.default.removeItem(at: carpeta) }
        // Una foto de 300 x 200 (un PNG de verdad).
        let formato = UIGraphicsImageRendererFormat()
        formato.scale = 1
        let foto = UIGraphicsImageRenderer(size: CGSize(width: 300, height: 200), format: formato).pngData { c in
            UIColor.systemTeal.setFill()
            c.fill(CGRect(x: 0, y: 0, width: 300, height: 200))
        }
        let url = carpeta.appendingPathComponent("foto.png")
        try foto.write(to: url)
        let ed = try EditorLienzo.deFichero(ruta: carpeta.appendingPathComponent("f.excalidraw").path, crear: true)
        try CargaLienzoIPad.ponerFoto(url, en: ed)
        XCTAssertEqual(ed.cuantosElementos(), 1)
        let caja = try XCTUnwrap(ed.caja())
        XCTAssertEqual(caja.x1 - caja.x0, 300, accuracy: 1, "a su tamano, sin reducir")
        XCTAssertEqual(caja.y1 - caja.y0, 200, accuracy: 1)
        XCTAssertTrue(try ed.guardar())
        // `imagenes()` es lo que habia al abrir: la foto se ve al volver a
        // abrir lo guardado (su fichero en `imagenes/` y su entrada en `files`).
        let otra = try EditorLienzo.deFichero(ruta: carpeta.appendingPathComponent("f.excalidraw").path, crear: false)
        XCTAssertEqual(otra.imagenes().count, 1)
        // Caso negativo: lo que no es una imagen no entra.
        let texto = carpeta.appendingPathComponent("nota.png")
        try Data("hola".utf8).write(to: texto)
        try CargaLienzoIPad.ponerFoto(texto, en: ed)
        XCTAssertEqual(ed.cuantosElementos(), 1)
    }

    func testUnLienzoNuevoEnElChatSeEditaYSeGuardaEnSuSitio() throws {
        let raiz = try carpetaTemporalLienzo("chat")
        defer { try? FileManager.default.removeItem(at: raiz) }
        let nucleo = try Nucleo.abrir(raiz: raiz.path, nombreDelAparato: "iPad")
        let chat = try nucleo.crearChat(nombre: "Obra")
        let m = try nucleo.crearLienzo(chat: chat.id, nombre: nil)
        XCTAssertEqual(m.clase, "DIBUJO")
        let referencia = try XCTUnwrap(m.referencia)
        let ed = try nucleo.editarLienzo(chat: chat.id, dibujo: referencia)
        trazo(ed, x: 0, y: 0)
        XCTAssertTrue(try ed.guardar())
        XCTAssertEqual(try nucleo.abrirLienzo(chat: chat.id, dibujo: referencia).cuantosElementos(), 1)
    }
}
