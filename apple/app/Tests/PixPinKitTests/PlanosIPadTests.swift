// Los visores de planos y modelos 3D del iPad: la disposicion de los
// buferes de Rust en Swift, abrir un DXF y un fichero de puntos por el
// puente de verdad, la camara del plano con la y de UIKit, lo anotado con el
// lapiz en la capa y, si hay tarjeta (el simulador la tiene), compilar los
// sombreadores y pintar el plano fuera de pantalla.

import Foundation
import Metal
import PixPinCore
@testable import PixPinKit
import XCTest

/// El DXF de las pruebas de Rust (`planos.rs`): «Muros» con 0,50 mm (dos
/// rayas en L) y «Ejes» apagada (un circulo).
private let dxfDePrueba = "0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n70\n2\n0\nLAYER\n2\nMuros\n70\n0\n62\n1\n6\nCONTINUOUS\n370\n50\n0\nLAYER\n2\nEjes\n70\n0\n62\n-5\n6\nCONTINUOUS\n0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLINE\n8\nMuros\n10\n0\n20\n0\n30\n0\n11\n100\n21\n0\n31\n0\n0\nLINE\n8\nMuros\n10\n100\n20\n0\n30\n0\n11\n100\n21\n60\n31\n0\n0\nCIRCLE\n8\nEjes\n10\n50\n20\n30\n30\n0\n40\n20\n0\nENDSEC\n0\nEOF\n"

/// Cinco puntos PNEZD (Civil 3D): un terreno con sus curvas.
private let puntosDePrueba = "1,100,200,10,A\n2,100,210,11,B\n3,110,200,12,C\n4,110,210,10,D\n5,105,205,15,E\n"

private func carpetaDePlanos(_ nombre: String) throws -> URL {
    let c = FileManager.default.temporaryDirectory
        .appendingPathComponent("pixpin-planos-\(nombre)-\(UUID().uuidString)", isDirectory: true)
    try FileManager.default.createDirectory(at: c, withIntermediateDirectories: true)
    return c
}

private func abrirPlanoDePrueba(_ carpeta: URL) throws -> (Nucleo, Plano, URL) {
    let ruta = carpeta.appendingPathComponent("planta.dxf")
    try dxfDePrueba.write(to: ruta, atomically: true, encoding: .utf8)
    let nucleo = try Nucleo.abrir(raiz: carpeta.appendingPathComponent("datos").path, nombreDelAparato: "iPad de prueba")
    return (nucleo, try nucleo.abrirPlano(ruta: ruta.path), ruta)
}

final class PlanosDisposicionIPadTests: XCTestCase {
    /// El paseo como en Minecraft: dos empujones seguidos hacia adelante
    /// corren; la palanca va hacia donde esta el dedo.
    func testLosMandosDelPaseo() {
        var d = DobleAdelante()
        XCTAssertFalse(d.empuje(adelante: true, ahora: 10))
        XCTAssertFalse(d.empuje(adelante: true, ahora: 10.1), "seguir empujando no es otro empujon")
        XCTAssertFalse(d.empuje(adelante: false, ahora: 10.15))
        XCTAssertTrue(d.empuje(adelante: true, ahora: 10.3))
        XCTAssertFalse(d.empuje(adelante: false, ahora: 10.4))
        XCTAssertFalse(d.empuje(adelante: true, ahora: 10.5), "ya corriendo, el tercero empieza de nuevo")
        XCTAssertFalse(d.empuje(adelante: false, ahora: 10.6))
        XCTAssertFalse(d.empuje(adelante: true, ahora: 12), "tarde")
        let c = CGPoint(x: 70, y: 70)
        let arriba = PalancaPaseo.mando(CGPoint(x: 70, y: 0), centro: c, radio: 60)
        XCTAssertEqual(arriba.dy, 1, accuracy: 1e-6)
        XCTAssertEqual(arriba.dx, 0, accuracy: 1e-6)
        XCTAssertEqual(PalancaPaseo.mando(CGPoint(x: 100, y: 70), centro: c, radio: 60).dx, 0.5, accuracy: 1e-6)
        XCTAssertEqual(PalancaPaseo.mando(CGPoint(x: 73, y: 70), centro: c, radio: 60), .zero)
    }

    func testLasEstructurasDeSwiftTienenElTamanoYLosDesplazamientosDeRust() {
        XCTAssertEqual(MemoryLayout<VerticeCAD>.stride, PasosCAD.vertice)
        XCTAssertEqual(MemoryLayout<VerticeCAD>.offset(of: \.color), 8)
        XCTAssertEqual(MemoryLayout<VerticeTramaCAD>.stride, PasosCAD.verticeTrama)
        XCTAssertEqual(MemoryLayout<TramaCAD>.stride, PasosCAD.trama)
        XCTAssertEqual(MemoryLayout<TramaCAD>.offset(of: \.desde), 28)
        XCTAssertEqual(MemoryLayout<FamiliaCAD>.stride, PasosCAD.familia)
        XCTAssertEqual(MemoryLayout<FamiliaCAD>.offset(of: \.trazos), 32)
        XCTAssertEqual(MemoryLayout<LetraCAD>.stride, PasosCAD.letra)
        XCTAssertEqual(MemoryLayout<ArcoCAD>.stride, PasosCAD.arco)
        XCTAssertEqual(MemoryLayout<TramoCAD>.stride, PasosCAD.tramo)
        XCTAssertEqual(MemoryLayout<TramoCAD>.offset(of: \.tamano), 24)
        XCTAssertEqual(MemoryLayout<V3CAD>.stride, PasosCAD.v3)
        XCTAssertEqual(MemoryLayout<V3CAD>.offset(of: \.elemento), 20)
    }

    func testLosUniformesTienenElTamanoDeLosSombreadores() {
        let g = GrupoPlano(indice: 0, capa: "0", grosor: -3, encendido: true, origenX: 0, origenY: 0,
                           caja: CajaPlano(x0: 0, y0: 0, x1: 1, y1: 1), bytes: 0)
        let u = PintorPlano.vista(CamaraPlano(centroX: 0, centroY: 0, px: 1), grupo: g, ancho: 100, alto: 100, oscuro: true)
        XCTAssertEqual(u.bytes, 48)
        let c = Camara3d(objetivo: Punto3d(x: 0, y: 0, z: 0), rumbo: -0.8, altura: 0.5, dist: 10)
        let u3 = VistaModeloMetal.vista(c, ancho: 800, alto: 600, radio: 10, corte: nil, elegido: 3, aislado: nil,
                                        claro: false, radioPuntos: 4)
        XCTAssertEqual(u3.bytes, 176)
        // El elegido va + 1 (0 es ninguno), tras la matriz y cinco float4.
        XCTAssertEqual(u3.palabras[36], 4)
        // Caso negativo: sin aislado, un 0.
        XCTAssertEqual(u3.palabras[40], 0)
    }
}

final class PlanosPuenteIPadTests: XCTestCase {
    func testUnDxfSeAbrePorCapasYSeEnciendenYApagan() throws {
        let carpeta = try carpetaDePlanos("capas")
        defer { try? FileManager.default.removeItem(at: carpeta) }
        let (_, plano, _) = try abrirPlanoDePrueba(carpeta)
        XCTAssertEqual(plano.capas().map(\.nombre), ["Ejes", "Muros"])
        XCTAssertFalse(plano.capas()[0].encendida, "Ejes esta apagada en el plano")
        let antes = Set(plano.gruposVisibles())
        XCTAssertTrue(plano.ponerCapa(nombre: "Ejes", encendida: true))
        XCTAssertGreaterThan(Set(plano.gruposVisibles()).count, antes.count)
        // Caso negativo: una capa que no existe no cambia nada.
        XCTAssertFalse(plano.ponerCapa(nombre: "No esta", encendida: true))
    }

    func testLaReglaSeEnganchaYLasCotasViajanEnLaCapa() throws {
        let carpeta = try carpetaDePlanos("cotas")
        defer { try? FileManager.default.removeItem(at: carpeta) }
        let (_, plano, _) = try abrirPlanoDePrueba(carpeta)
        let e = plano.enganchar(x: 100.3, y: 0.2, radio: 1, desde: nil)
        XCTAssertEqual(e.tipo, .punto)
        XCTAssertEqual(e.x, 100, accuracy: 1e-4)
        // Caso negativo: lejos de todo, libre.
        XCTAssertEqual(plano.enganchar(x: 40, y: 30, radio: 1, desde: nil).tipo, .libre)
        let cota = CotaPlano(puntos: [PuntoPlano(x: 0, y: 0), PuntoPlano(x: 100, y: 0)])
        XCTAssertTrue(try plano.guardarAnotado(anotado: AnotadoPlano(cotas: [cota], marcos: [])))
        XCTAssertEqual(plano.anotado().cotas.count, 1)
        XCTAssertGreaterThan(plano.encaje().u, 0)
    }

    @MainActor
    func testLoAnotadoConElLapizQuedaEnLaCapa() throws {
        let carpeta = try carpetaDePlanos("lapiz")
        defer { try? FileManager.default.removeItem(at: carpeta) }
        let (_, plano, _) = try abrirPlanoDePrueba(carpeta)
        let a = try AnotadorPlanoIPad(plano: plano)
        let vacio = a.leido?.figuras.count ?? 0
        a.puntero(.pulsar, x: 10, y: 10, presion: 0.5, zoom: 1)
        for i in 1 ... 10 { a.puntero(.mover, x: 10 + Double(i) * 5, y: 10 + Double(i) * 2, presion: 0.5, zoom: 1) }
        a.puntero(.soltar, x: 60, y: 30, presion: 0.5, zoom: 1)
        XCTAssertTrue(a.releer())
        XCTAssertGreaterThan(a.leido?.figuras.count ?? 0, vacio)
        XCTAssertTrue(a.puedeDeshacer)
        // Caso negativo: sin cambios no se vuelve a leer.
        XCTAssertFalse(a.releer())
        XCTAssertTrue(a.deshacer())
        XCTAssertEqual(a.leido?.figuras.count ?? 0, vacio)
    }

    func testUnFicheroDePuntosDaUnModelo3dQueSeEligeConUnRayo() throws {
        let carpeta = try carpetaDePlanos("puntos")
        defer { try? FileManager.default.removeItem(at: carpeta) }
        let csv = carpeta.appendingPathComponent("PNEZD.csv")
        try puntosDePrueba.write(to: csv, atomically: true, encoding: .utf8)
        let m = try Modelo3dApple.abrir(ruta: csv.path)
        let r = m.resumen()
        XCTAssertEqual(UInt64(leerEstructuras(m.vertices(), como: V3CAD.self).count), r.vertices)
        let c = r.caja
        let todo = Filtro3d(nivelesOcultos: [], tiposOcultos: [], aislado: nil)
        let e = m.elegir(origen: Punto3d(x: Double(c.x0 + c.x1) / 2, y: Double(c.y0 + c.y1) / 2, z: Double(c.z1) + 50),
                         direccion: Punto3d(x: 0, y: 0, z: -1), filtro: todo, corte: nil)
        XCTAssertNotNil(m.elemento(id: try XCTUnwrap(e).elemento))
        // Caso negativo: hacia arriba no hay nada.
        XCTAssertNil(m.elegir(origen: Punto3d(x: Double(c.x0 + c.x1) / 2, y: Double(c.y0 + c.y1) / 2, z: Double(c.z1) + 50),
                              direccion: Punto3d(x: 0, y: 0, z: 1), filtro: todo, corte: nil))
        XCTAssertThrowsError(try Modelo3dApple.abrir(ruta: carpeta.appendingPathComponent("no.ifc").path))
    }
}

final class PlanosCamaraIPadTests: XCTestCase {
    func testLaCamaraDelPlanoEncuadraYAcercaSinMoverElPuntoFijo() {
        let caja = CajaPlano(x0: 500_000, y0: 8_000_000, x1: 500_100, y1: 8_000_060)
        let c = CamaraPlano.encuadrar(caja, ancho: 2048, alto: 1536)
        let a = c.aPixel(PuntoPlano(x: caja.x0, y: caja.y0), ancho: 2048, alto: 1536)
        let b = c.aPixel(PuntoPlano(x: caja.x1, y: caja.y1), ancho: 2048, alto: 1536)
        XCTAssertTrue(a.x >= 0 && a.y >= 0 && b.x <= 2048 && b.y <= 1536, "\(a) \(b)")
        let p = c.aDibujo(x: 123, y: 456, ancho: 2048, alto: 1536)
        let z = c.zoom(2, x: 123, y: 456, ancho: 2048, alto: 1536)
        XCTAssertEqual(z.aDibujo(x: 123, y: 456, ancho: 2048, alto: 1536).x, p.x, accuracy: 1e-6)
        // Caso negativo: un factor imposible no cambia nada.
        XCTAssertEqual(c.zoom(.nan, x: 0, y: 0, ancho: 800, alto: 600), c)
    }

    /// La tinta: de la capa a la vista (y hacia abajo) y de vuelta, como
    /// hace el lapiz (`x = cero_x + x_capa * u`, `y = cero_y - y_capa * u`).
    func testLaTintaCaeDondeElLapizLaPuso() {
        let camara = CamaraPlano(centroX: 50, centroY: 30, px: 0.05)
        let e = EncajePlano(u: 0.1, ceroX: -20, ceroY: 90)
        let escala = 2.0, tamano = CGSize(width: 1000, height: 700)
        let s = camara.px * escala
        let t = PintorTintaPlano.transformacion(camara: camara, s: s, encaje: e, tamano: tamano)
        let capa = CGPoint(x: 600, y: 650)
        let enVista = capa.applying(t)
        // Lo mismo por la camara del plano, con la y de UIKit.
        let dibujo = PuntoPlano(x: e.ceroX + Double(capa.x) * e.u, y: e.ceroY - Double(capa.y) * e.u)
        let px = camara.aPixel(dibujo, ancho: Double(tamano.width) * escala, alto: Double(tamano.height) * escala)
        XCTAssertEqual(enVista.x, px.x / escala, accuracy: 1e-6)
        XCTAssertEqual(enVista.y, tamano.height - px.y / escala, accuracy: 1e-6)
        // Y de vuelta.
        let vuelta = enVista.applying(t.inverted())
        XCTAssertEqual(vuelta.x, capa.x, accuracy: 1e-6)
        XCTAssertEqual(vuelta.y, capa.y, accuracy: 1e-6)
    }

    func testLasHerramientasDelLapizSonLasDelLienzo() {
        XCTAssertEqual(HerramientaTintaPlano.allCases.map(\.rawValue), ["lapiz", "resaltador", "borrador"])
        for h in HerramientaTintaPlano.allCases {
            XCTAssertFalse(h.titulo.isEmpty)
            XCTAssertFalse(h.simbolo.isEmpty)
        }
    }
}

final class PlanosMetalIPadTests: XCTestCase {
    private func motor() throws -> MotorMetal {
        guard let m = MotorMetal(dispositivo: MTLCreateSystemDefaultDevice()) else {
            throw XCTSkip("Sin tarjeta con Metal")
        }
        return m
    }

    func testLosSombreadoresCompilan() throws {
        let m = try motor()
        let plano = try m.biblioteca(SombreadoresCAD.plano, clave: "plano")
        for f in SombreadoresCAD.funcionesPlano { XCTAssertNotNil(plano.makeFunction(name: f), f) }
        let modelo = try m.biblioteca(SombreadoresCAD.modelo, clave: "modelo")
        for f in SombreadoresCAD.funcionesModelo { XCTAssertNotNil(modelo.makeFunction(name: f), f) }
        try PintorPlano(motor: m, color: .bgra8Unorm, muestras: m.muestras).preparar()
        // Caso negativo: una funcion que no existe.
        XCTAssertThrowsError(try m.tuberia(fuente: SombreadoresCAD.plano, claveFuente: "plano", vertice: "vs_no_esta",
                                           fragmento: "ps_color", color: .bgra8Unorm, profundidad: .invalid,
                                           muestras: 1, mezcla: true))
    }

    func testElPlanoSePintaFueraDePantalla() throws {
        let m = try motor()
        let carpeta = try carpetaDePlanos("pintar")
        defer { try? FileManager.default.removeItem(at: carpeta) }
        let ruta = carpeta.appendingPathComponent("planta.dxf")
        try dxfDePrueba.write(to: ruta, atomically: true, encoding: .utf8)
        let nucleo = try Nucleo.abrir(raiz: carpeta.appendingPathComponent("datos").path, nombreDelAparato: "iPad")
        let datos = try PlanoEnTarjeta.cargar(ruta: ruta.path, nucleo: nucleo, motor: m)
        XCTAssertEqual(datos.grupos.count, 2)

        func pintados(grosor: Double) throws -> Int {
            let lado = 128
            let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm, width: lado, height: lado, mipmapped: false)
            d.usage = [.renderTarget, .shaderRead]
            d.storageMode = .shared
            let tex = try XCTUnwrap(m.dispositivo.makeTexture(descriptor: d))
            let pasada = MTLRenderPassDescriptor()
            pasada.colorAttachments[0].texture = tex
            pasada.colorAttachments[0].loadAction = .clear
            pasada.colorAttachments[0].storeAction = .store
            pasada.colorAttachments[0].clearColor = MTLClearColor(red: 1, green: 1, blue: 1, alpha: 1)
            let cb = try XCTUnwrap(m.cola.makeCommandBuffer())
            let enc = try XCTUnwrap(cb.makeRenderCommandEncoder(descriptor: pasada))
            let camara = CamaraPlano.encuadrar(datos.resumen.cajaUtil, ancho: Double(lado), alto: Double(lado))
            try PintorPlano(motor: m, color: .bgra8Unorm, muestras: 1)
                .pintar(datos, visibles: Set(datos.plano.gruposVisibles()), camara: camara,
                        ancho: Double(lado), alto: Double(lado), oscuro: false, grosor: grosor, en: enc)
            enc.endEncoding()
            cb.commit()
            cb.waitUntilCompleted()
            XCTAssertNil(cb.error)
            var pixeles = [UInt8](repeating: 0, count: lado * lado * 4)
            tex.getBytes(&pixeles, bytesPerRow: lado * 4, from: MTLRegionMake2D(0, 0, lado, lado), mipmapLevel: 0)
            return stride(from: 0, to: pixeles.count, by: 4).filter { pixeles[$0] < 200 || pixeles[$0 + 1] < 200 }.count
        }
        let finas = try pintados(grosor: 1)
        XCTAssertGreaterThan(finas, 20)
        // En una pantalla de tres pixeles por punto, las lineas engordan.
        XCTAssertGreaterThan(try pintados(grosor: 3), finas * 3 / 2)
    }

    /// **Dos caras casi pegadas no se mezclan** (el piso y su losa, el panel y
    /// su muro): gana la de delante en todos los pixeles; y si estan en el
    /// mismo plano, siempre la misma.
    func testDosCarasCasiPegadasNoSalenADientes() throws {
        let m = try motor()
        // El plano cercano sale de la matriz.
        let c = Camara3d(objetivo: Punto3d(x: 3, y: -2, z: 1), rumbo: 0.7, altura: 0.35, dist: 40)
        let matriz = camaraMatriz(camara: c, ancho: 128, alto: 128, radio: 60)
        XCTAssertEqual(VistaModeloMetal.cerca(matriz), 0.4, accuracy: 1e-3)

        // Un cuadrado (de 80 m) a la altura `z`, partido por una diagonal u otra.
        func cara(z: Float, color: UInt32, elem: UInt32, otra: Bool, medio: Float = 40) -> [UInt32] {
            let e: [(Float, Float)] = [(-medio, -medio), (medio, -medio), (medio, medio), (-medio, medio)]
            let orden = otra ? [1, 2, 3, 1, 3, 0] : [0, 1, 2, 0, 2, 3]
            return orden.flatMap { i -> [UInt32] in
                [e[i].0.bitPattern, e[i].1.bitPattern, z.bitPattern, 127 << 16, color, elem]
            }
        }
        let rojo: UInt32 = 0xFF00_00FF, verde: UInt32 = 0xFF00_FF00

        /// Cuantos pixeles salen rojos y cuantos verdes.
        func pintar(_ datos: [UInt32]) throws -> (rojos: Int, verdes: Int) {
            let lado = 128
            func textura(_ f: MTLPixelFormat, _ donde: MTLStorageMode) throws -> MTLTexture {
                let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: f, width: lado, height: lado, mipmapped: false)
                d.usage = .renderTarget
                d.storageMode = donde
                return try XCTUnwrap(m.dispositivo.makeTexture(descriptor: d))
            }
            let tex = try textura(.bgra8Unorm, .shared)
            let pasada = MTLRenderPassDescriptor()
            pasada.colorAttachments[0].texture = tex
            pasada.colorAttachments[0].loadAction = .clear
            pasada.colorAttachments[0].storeAction = .store
            pasada.depthAttachment.texture = try textura(.depth32Float, .private)
            pasada.depthAttachment.loadAction = .clear
            pasada.depthAttachment.clearDepth = 0
            let u = VistaModeloMetal.vista(c, ancho: 128, alto: 128, radio: 60, corte: nil, elegido: nil, aislado: nil,
                                           claro: true, radioPuntos: 4)
            let vb = try XCTUnwrap(datos.withUnsafeBytes { m.bufer(Data($0)) })
            let cb = try XCTUnwrap(m.cola.makeCommandBuffer())
            let enc = try XCTUnwrap(cb.makeRenderCommandEncoder(descriptor: pasada))
            enc.setRenderPipelineState(try m.tuberia(fuente: SombreadoresCAD.modelo, claveFuente: "modelo", vertice: "vs_3d",
                                                     fragmento: "ps_3d", color: .bgra8Unorm, profundidad: .depth32Float,
                                                     muestras: 1, mezcla: false))
            enc.setDepthStencilState(m.profundidad(escribe: true))
            enc.setDepthBias(0, slopeScale: -1, clamp: 0)
            enc.setVertexBuffer(vb, offset: 0, index: 0)
            u.palabras.withUnsafeBytes { b in
                if let base = b.baseAddress {
                    enc.setVertexBytes(base, length: u.bytes, index: 1)
                    enc.setFragmentBytes(base, length: u.bytes, index: 0)
                }
            }
            enc.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: datos.count / 6)
            enc.endEncoding()
            cb.commit()
            cb.waitUntilCompleted()
            XCTAssertNil(cb.error)
            var px = [UInt8](repeating: 0, count: lado * lado * 4)
            tex.getBytes(&px, bytesPerRow: lado * 4, from: MTLRegionMake2D(0, 0, lado, lado), mipmapLevel: 0)
            var r = (rojos: 0, verdes: 0)
            for i in stride(from: 0, to: px.count, by: 4) {
                if px[i + 2] > px[i + 1], px[i + 2] > 60 { r.rojos += 1 }
                if px[i + 1] > px[i + 2], px[i + 1] > 60 { r.verdes += 1 }
            }
            return r
        }
        // El verde, un centimetro por encima (se mira desde arriba); en los
        // dos ordenes de dibujo.
        let abajo = cara(z: 0, color: rojo, elem: 7, otra: false, medio: 38)
        let arriba = cara(z: 0.01, color: verde, elem: 9, otra: true)
        for datos in [abajo + arriba, arriba + abajo] {
            let n = try pintar(datos)
            XCTAssertGreaterThan(n.verdes, 2_000)
            XCTAssertEqual(n.rojos, 0, "asoma la de debajo")
        }
        // En el mismo plano: solo se ve una de las dos.
        // Del mismo tamano: si no, el borde de la mayor asoma, y con razon.
        let mismo = try pintar(abajo + cara(z: 0, color: verde, elem: 9, otra: true, medio: 38))
        // (Estos triangulos cruzan el ojo: algun pixel suelto del horizonte.)
        XCTAssertLessThan(min(mismo.rojos, mismo.verdes), 12, "\(mismo)")
        XCTAssertGreaterThan(max(mismo.rojos, mismo.verdes), 2_000)
    }

    func testElGrosorVaConLaPantalla() {
        XCTAssertEqual(PintorPlano.grosor(escala: 1), 1)
        XCTAssertEqual(PintorPlano.grosor(escala: 2), 1.5)
        XCTAssertEqual(PintorPlano.grosor(escala: 3), 2.25)
    }
}
