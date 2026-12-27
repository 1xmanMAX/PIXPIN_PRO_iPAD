import PixPinCore
import XCTest
@testable import PixPinKit

final class NavegacionTests: XCTestCase {
    @MainActor
    func testElFondoDeUnaPaginaSaleDeSuEstilo() {
        XCTAssertEqual(ControladorHtmlIPad.color(css: "rgb(255, 0, 0)"), UIColor(red: 1, green: 0, blue: 0, alpha: 1))
        XCTAssertNil(ControladorHtmlIPad.color(css: "rgba(0, 0, 0, 0)"))
        XCTAssertNil(ControladorHtmlIPad.color(css: ""))
    }

    /// La foto, entera en su burbuja: nunca recortada ni estirada.
    @MainActor
    func testLaFotoCabeEnteraEnSuBurbuja() {
        let h = EncajeDeFoto.hueco(escala: 1, tope: 320)
        XCTAssertEqual(h, CGSize(width: 320, height: 432))
        XCTAssertEqual(EncajeDeFoto.tamano(CGSize(width: 400, height: 300), en: h), CGSize(width: 320, height: 240))
        let alta = EncajeDeFoto.tamano(CGSize(width: 300, height: 1000), en: h)
        XCTAssertEqual(alta.height, 432, accuracy: 0.01)
        XCTAssertEqual(alta.width, 129.6, accuracy: 0.01)
        XCTAssertEqual(EncajeDeFoto.tamano(CGSize(width: 50, height: 40), en: h), CGSize(width: 50, height: 40))
        XCTAssertEqual(EncajeDeFoto.tamano(CGSize(width: 50, height: 40), en: h, minimo: 200), CGSize(width: 200, height: 160))
        // Al ampliar, lo que se cogio sigue bajo los dedos.
        let c = ZoomSobreElChat.centro(CGRect(x: 0, y: 0, width: 100, height: 100), desde: CGPoint(x: 20, y: 50),
                                       ahora: CGPoint(x: 30, y: 50), escala: 2)
        XCTAssertEqual(c, CGPoint(x: 90, y: 50))
    }

    /// El arco de enviar: el anillo dice la forma y el angulo la hora.
    func testElArcoDeLaHora() {
        let c = CGPoint(x: 340, y: 500)
        typealias A = ArcoDeAviso
        XCTAssertEqual(A.donde(CGPoint(x: 330, y: 495), centro: c, paradas: 6), .quieto)
        XCTAssertEqual(A.donde(CGPoint(x: 340 - A.dentro, y: 500), centro: c, paradas: 6), .en(.notificacion, 0))
        XCTAssertEqual(A.donde(CGPoint(x: 340, y: 500 - A.fuera), centro: c, paradas: 6), .en(.llamada, 5))
        for i in 0 ..< 6 {
            XCTAssertEqual(A.donde(A.sitio(i, de: 6, radio: A.fuera, centro: c), centro: c, paradas: 6), .en(.llamada, i))
        }
        XCTAssertEqual(A.donde(CGPoint(x: 340, y: 640), centro: c, paradas: 6), .nada, "por debajo se cancela")
        XCTAssertEqual(A.paradas(ahora: Date()).filter { $0.cuando == nil }.count, 1, "solo el calendario pregunta")
    }

    func testLoQueFaltaDeUnAviso() {
        let ahora = Date(timeIntervalSince1970: 1_800_000_000)
        func f(_ min: Double, _ llamada: Bool = false) -> String {
            HoraDelMensaje(cuando: ahora.addingTimeInterval(min * 60), llamada: llamada).falta(ahora: ahora)
        }
        XCTAssertEqual(f(15), "en 15 min")
        XCTAssertEqual(f(60), "en 1 h")
        let a = Date(timeIntervalSince1970: 1_799_999_990)
        XCTAssertEqual(HoraDelMensaje(cuando: a.addingTimeInterval(3600), llamada: false)
            .falta(ahora: Date(timeIntervalSince1970: 1_799_999_940)), "en 1 h", "con segundos sueltos, igual")
        XCTAssertEqual(f(125), "en 2 h 5 min")
        XCTAssertEqual(f(3 * 24 * 60), "en 3 días")
        XCTAssertEqual(f(-1, true), "ya llamó")
        XCTAssertEqual(f(-1), "ya avisó")
    }

    /// Los mensajes de video dicen su forma en el nombre, y salen cuadrados.
    func testElVideoCortoYSuForma() {
        let n = VideoCorto.nombre(.corazon, Date(timeIntervalSince1970: 0))
        XCTAssertTrue(n.hasPrefix("videomensaje-corazon-") && n.hasSuffix(".mp4"))
        XCTAssertEqual(FormaDeVideo.de(n), .corazon)
        XCTAssertEqual(FormaDeVideo.de("videomensaje-otra-1.mp4"), .circulo)
        // Tumbado (la camara de pie) llena el cuadrado, centrado.
        let giro = CGAffineTransform(a: 0, b: 1, c: -1, d: 0, tx: 720, ty: 0)
        let r = CGRect(x: 0, y: 0, width: 1280, height: 720).applying(VideoCorto.encuadre(CGSize(width: 1280, height: 720), giro, lado: 480))
        XCTAssertEqual(r.width, 480, accuracy: 0.01)
        XCTAssertEqual(r.midX, 240, accuracy: 0.01)
        XCTAssertEqual(r.midY, 240, accuracy: 0.01)
    }

    /// Un recorte con su fondo transparente es un sticker; una captura, no.
    func testUnRecorteEsUnSticker() throws {
        func png(_ opaca: Bool) -> Data {
            let f = UIGraphicsImageRendererFormat()
            f.scale = 1
            f.opaque = opaca
            return UIGraphicsImageRenderer(size: CGSize(width: 400, height: 300), format: f).pngData { c in
                UIColor.red.setFill()
                c.fill(opaca ? CGRect(x: 0, y: 0, width: 400, height: 300) : CGRect(x: 100, y: 60, width: 120, height: 200))
            }
        }
        XCTAssertFalse(Stickers.esRecorte(png(true)))
        let recorte = png(false)
        XCTAssertTrue(Stickers.esRecorte(recorte))
        let hecho = try XCTUnwrap(Stickers.imagen(recorte).flatMap(Stickers.png))
        let i = try XCTUnwrap(Stickers.imagen(hecho))
        XCTAssertEqual(Double(i.width), 120, accuracy: 6, "sin los bordes vacios")
        XCTAssertEqual(Double(i.height), 200, accuracy: 6)
        XCTAssertEqual(Stickers.nombre(hecho), Stickers.nombre(hecho))
    }

    /// Lo grabado o arrastrado espera en la caja hasta enviarlo o quitarlo.
    @MainActor
    func testLoQueEsperaEnLaCaja() throws {
        let p = PendientesDelChat.compartido, chat = "prueba-\(UUID().uuidString)"
        XCTAssertTrue(p.poner(datos: Data([1, 2]), como: "a.pdf", .archivo, en: chat))
        XCTAssertTrue(p.poner(datos: Data([3]), como: "voz.m4a", .voz, en: chat))
        XCTAssertEqual(p.porChat[chat]?.map(\.nombre), ["a.pdf", "voz.m4a"])
        let a = try XCTUnwrap(p.porChat[chat]?.first)
        XCTAssertTrue(FileManager.default.fileExists(atPath: a.url.path))
        p.quitar(a, de: chat)
        XCTAssertFalse(FileManager.default.fileExists(atPath: a.url.path))
        let van = p.tomar(chat)
        XCTAssertEqual(van.count, 1)
        XCTAssertNil(p.porChat[chat])
        van.forEach(p.borrar)
    }

    /// El recuadro de lo buscado en un plano sigue la direccion del texto.
    func testElRecuadroDeLoBuscadoVaGirado() {
        // Un texto que sube (90 grados en la pantalla), de 100 x 10.
        let r = RecuadroDeTexto.conAire([CGPoint(x: 50, y: 200), CGPoint(x: 50, y: 100), CGPoint(x: 40, y: 100), CGPoint(x: 40, y: 200)])
        XCTAssertEqual(r.map(\.x).max() ?? 0, 54, accuracy: 0.01)
        XCTAssertEqual(r.map(\.x).min() ?? 0, 36, accuracy: 0.01)
        XCTAssertEqual(r.map(\.y).max() ?? 0, 204, accuracy: 0.01)
        XCTAssertEqual(r.map(\.y).min() ?? 0, 96, accuracy: 0.01)
        // A 45 grados, sus lados siguen a 45.
        let g = RecuadroDeTexto.conAire([CGPoint(x: 0, y: 0), CGPoint(x: 70, y: -70), CGPoint(x: 63, y: -77), CGPoint(x: -7, y: -7)])
        XCTAssertEqual(g[1].x - g[0].x, -(g[1].y - g[0].y), accuracy: 0.01)
    }

    /// Lo anotado en una pagina compartida se guarda en su mismo archivo; y una
    /// que hizo la app no se toca.
    @MainActor
    func testLoAnotadoEnLaPaginaSeGuardaEnSuArchivo() async throws {
        let f = FileManager.default.temporaryDirectory.appendingPathComponent("pagina-\(UUID().uuidString).html")
        let antes = "<!DOCTYPE html><html><body><div id=\"lienzo\"></div></body></html>"
        let despues = "<!DOCTYPE html><html><body><div id=\"lienzo\">raya</div></body></html>"
        try Data(antes.utf8).write(to: f)
        let c = ControladorHtmlIPad()
        c.generada = true
        c.cargar(f)
        c.atenderGuardar(despues, pedido: false)
        try await Task.sleep(for: .milliseconds(400))
        XCTAssertEqual(try String(contentsOf: f, encoding: .utf8), antes)
        c.generada = false
        c.atenderGuardar("cualquier cosa", pedido: false)
        c.atenderGuardar(despues, pedido: true)
        for _ in 0 ..< 50 where c.aviso == nil { try await Task.sleep(for: .milliseconds(100)) }
        XCTAssertEqual(c.aviso, "Guardado en el chat")
        XCTAssertEqual(try String(contentsOf: f, encoding: .utf8), despues)
    }

    /// «Abrir con»: se trabaja con una copia, y el mismo archivo se reconoce.
    func testAbrirConTrabajaConUnaCopia() async throws {
        let f = FileManager.default.temporaryDirectory.appendingPathComponent("lienzo-\(UUID().uuidString).html")
        try Data("<p>hola</p>".utf8).write(to: f)
        let c = await AbrirFicheroDeFuera.copia(de: f)
        XCTAssertNotEqual(c, f)
        XCTAssertEqual(c.lastPathComponent, f.lastPathComponent)
        XCTAssertNotNil(AbrirFicheroDeFuera.huella(f))
        XCTAssertEqual(AbrirFicheroDeFuera.huella(c), AbrirFicheroDeFuera.huella(f))
        try Data("<p>otra</p>".utf8).write(to: c)
        XCTAssertNotEqual(AbrirFicheroDeFuera.huella(c), AbrirFicheroDeFuera.huella(f))
    }

    /// La lista de la isla, de tres en tres y sin salirse.
    func testLosAvisosDeLaIslaPorPaginas() {
        typealias E = ActividadDePinDesk.ContentState
        XCTAssertEqual(E.trozo(7, pagina: nil).cuales, 0 ..< 3)
        XCTAssertEqual(E.trozo(7, pagina: 2).cuales, 6 ..< 7)
        XCTAssertEqual(E.trozo(7, pagina: 9).pagina, 2)
        XCTAssertEqual(E.trozo(4, pagina: -1).de, 2)
        XCTAssertEqual(E.trozo(0, pagina: 1).cuales, 0 ..< 0)
        XCTAssertEqual(E.trozo(3, pagina: 0).de, 1)
        // Llena, cabe en lo que deja el sistema.
        let largo = String(repeating: "ñ", count: 48), id = String(repeating: "a", count: 74)
        let p = ActividadDePinDesk.Proximo(titulo: largo, cuando: Date(), llamada: true, marcar: id)
        let lleno = E(cuando: Date(), lista: Array(repeating: p, count: ActividadesEnVivo.enLaLista), pagina: 1)
        XCTAssertLessThan(try JSONEncoder().encode(lleno).count, 4000)
    }

    /// Acercar una hoja: con sus topes, al 100 % si queda cerca, y lo de debajo
    /// de los dedos no se mueve.
    func testAcercarLaHoja() {
        XCTAssertEqual(AcercarRejilla.aumento(1, por: 0.1, alSoltar: false), 0.4)
        XCTAssertEqual(AcercarRejilla.aumento(2, por: 5, alSoltar: true), 3)
        XCTAssertEqual(AcercarRejilla.aumento(1, por: 1.03, alSoltar: true), 1)
        XCTAssertEqual(AcercarRejilla.aumento(1, por: 1.03, alSoltar: false), 1.03, accuracy: 0.001)
        let o = CGPoint(x: 100, y: 40), p = CGPoint(x: 50, y: 60)
        let q = AcercarRejilla.sitio(o, dedos: p, por: 2)
        XCTAssertEqual((q.x + p.x) / 2, o.x + p.x)
        XCTAssertEqual((q.y + p.y) / 2, o.y + p.y)
    }

    /// Los aumentos que se ofrecen son los de cada iPhone, sin repetir.
    func testLosAumentosDeLaCamara() {
        XCTAssertEqual(CamaraDeVideoCorto.aumentos(desde: 0.5, hasta: 15, lentes: [1, 5]), [0.5, 1, 2, 5])
        XCTAssertEqual(CamaraDeVideoCorto.aumentos(desde: 1, hasta: 10, lentes: []), [1, 2])
        XCTAssertEqual(CamaraDeVideoCorto.aumentos(desde: 0.9, hasta: 4, lentes: [1]), [0.9, 2])
        XCTAssertEqual(CamaraDeVideoCorto.aumentos(desde: 1, hasta: 1, lentes: []), [])
    }

    /// Una nube de puntos de verdad: se lee, se sube a la tarjeta, sus
    /// sombreadores compilan y se mide.
    func testUnaNubeDePuntos() throws {
        let f = FileManager.default.temporaryDirectory.appendingPathComponent("nube-\(UUID().uuidString).xyz")
        let t = (0 ..< 500).map { "\($0 % 25) \($0 / 25) \(Double($0 % 7) * 0.5) 200 \($0 % 256) 40" }.joined(separator: "\n")
        try Data(t.utf8).write(to: f)
        XCTAssertTrue(esNubeDePuntos(ruta: f.path))
        XCTAssertEqual(TipoDeFichero(f), .modelo3d)
        let nube = try NubeApple.abrir(ruta: f.path, tope: 300)
        let r = nube.resumen()
        XCTAssertEqual([r.total, r.cuantos], [500, 300])
        XCTAssertEqual(ColorDeNube.de(r), [.foto, .altura])
        XCTAssertEqual(nube.vertices().count, 300 * 16)
        let m = VisorNube.medir(Punto3d(x: 0, y: 0, z: 0), Punto3d(x: 3, y: 4, z: 12))
        XCTAssertEqual([m.largo, m.planta, m.sube], [13, 5, 12])
        guard let motor = MotorMetal.compartido else { throw XCTSkip("sin tarjeta") }
        XCTAssertNotNil(NubeEnTarjeta(nube, motor: motor))
        let b = try motor.biblioteca(SombreadorNube.fuente, clave: "nube")
        for n in ["vs_nube", "ps_nube", "vs_relieve", "ps_relieve"] { XCTAssertNotNil(b.makeFunction(name: n), n) }
    }

    /// Lo que se comparte sabe de que mensaje sale.
    @MainActor
    func testDeDondeSaleLoQueSeComparte() {
        XCTAssertEqual(OrigenDeLoCompartido.de(.mensajes(chat: "obra", titulo: "", [])).chat, "obra")
        XCTAssertNil(OrigenDeLoCompartido.de(.mensajes(chat: "obra", titulo: "", [])).mensaje)
        let u = URL(fileURLWithPath: "/tmp/plano.pdf")
        XCTAssertEqual(OrigenDeLoCompartido.de(.documento(u)).fichero, u)
    }

    /// Buscar en un visor: el siguiente da la vuelta, y sin tildes se encuentra.
    func testBuscarEnUnVisor() {
        XCTAssertEqual(BuscarEnElVisor.otro(nil, 1, de: 3), 0)
        XCTAssertEqual(BuscarEnElVisor.otro(2, 1, de: 3), 0)
        XCTAssertEqual(BuscarEnElVisor.otro(0, -1, de: 3), 2)
        XCTAssertNil(BuscarEnElVisor.otro(0, 1, de: 0))
        XCTAssertEqual(BuscarEnElTexto.sitios("jiron", en: "Jirón Áncash y jiron Lima").map(\.location), [0, 15])
        XCTAssertTrue(BuscarEnElTexto.sitios("", en: "algo").isEmpty)
    }

    /// La rueda: el tono por el angulo y lo vivo por la distancia, ida y vuelta.
    @MainActor
    func testLaRuedaYLaPaletaDelLienzo() {
        let c = RuedaDeColor.color(en: CGPoint(x: 0, y: 50), radio: 100)
        XCTAssertEqual(c.tono, 90, accuracy: 0.01)
        XCTAssertEqual(c.viveza, 0.5, accuracy: 0.01)
        let p = RuedaDeColor.punto(tono: 210, viveza: 0.8, radio: 100)
        XCTAssertEqual(RuedaDeColor.color(en: p, radio: 100).tono, 210, accuracy: 0.1)
        XCTAssertEqual(RuedaDeColor.color(en: CGPoint(x: 500, y: 0), radio: 100).viveza, 1)
        let guardado = UserDefaults(suiteName: "prueba-paleta")!
        guardado.removePersistentDomain(forName: "prueba-paleta")
        let paleta = PaletaDelLienzo(guardado), rojo = OpcionesEstiloLienzo.hex(0xff0000)
        XCTAssertFalse(paleta.cambiada(fondo: false))
        paleta.poner(rojo, en: 3, fondo: false)
        paleta.alternarFavorito(rojo)
        // Se recuerda.
        let otra = PaletaDelLienzo(guardado)
        XCTAssertTrue(OpcionesEstiloLienzo.igual(otra.trazos[3], rojo))
        XCTAssertTrue(otra.esFavorito(rojo) && otra.cambiada(fondo: false))
        otra.volver(fondo: false)
        otra.alternarFavorito(rojo)
        XCTAssertFalse(otra.cambiada(fondo: false) || otra.esFavorito(rojo))
        XCTAssertEqual(PaletaDelLienzo.deTrazo.count, PaletaDelLienzo.deFondo.count)
    }

    /// La letra en la isla: que linea va, cual viene y hasta cuando.
    func testLaLetraEnLaIsla() {
        let l = LetraEnVivo.conTiempo("[0:05] Uno\n\n[0:10] Dos\n\n[0:15] Tres")
        XCTAssertEqual(l.map(\.ms), [5000, 10_000, 15_000])
        let antes = LetraEnVivo.momento(l, ms: 1000, dura: 20_000)
        XCTAssertEqual(antes.ahora, "♪")
        XCTAssertEqual(antes.luego, "Uno")
        XCTAssertEqual(antes.hasta, 5000)
        let en = LetraEnVivo.momento(l, ms: 11_000, dura: 20_000)
        XCTAssertEqual([en.antes, en.ahora, en.luego], ["Uno", "Dos", "Tres"])
        XCTAssertEqual(en.hasta, 15_000)
        let fin = LetraEnVivo.momento(l, ms: 16_000, dura: 20_000)
        XCTAssertEqual(fin.luego, "")
        XCTAssertEqual(fin.hasta, 20_000)
    }

    func testElegirDeslizandoDosDedos() {
        let o = ["a", "b", "c", "d"]
        typealias E = ElegirConDosDedos
        XCTAssertEqual(E.resultado(base: [], orden: o, de: "b", a: "d", quitando: false), ["b", "c", "d"])
        XCTAssertEqual(E.resultado(base: ["d"], orden: o, de: "c", a: "a", quitando: false), ["a", "b", "c", "d"])
        XCTAssertEqual(E.resultado(base: ["a", "b", "c"], orden: o, de: "b", a: "c", quitando: true), ["a"])
        XCTAssertEqual(E.resultado(base: ["a"], orden: o, de: "x", a: "c", quitando: false), ["a"], "uno que ya no esta")
    }

    /// Gratis: tres proyectos y veinte cosas; y sin tienda no se corta nunca.
    @MainActor
    func testLoGratisTieneTopeYSinTiendaNo() {
        var l = LimiteGratis()
        l.apuntar(.proyecto, 2)
        l.apuntar(.cosa, 19)
        XCTAssertTrue(l.puede(.proyecto) && l.puede(.cosa))
        l.apuntar(.cosa, 5)
        XCTAssertFalse(l.puede(.cosa))
        XCTAssertTrue(l.puede(.proyecto), "cada tope va por su lado")
        XCTAssertEqual(l.quedanCosas, 0)
        l.apuntar(.proyecto, -4)
        XCTAssertEqual(l.quedanProyectos, 1)
        // La de la App Store no lleva lo que otros no dejan vender.
        XCTAssertFalse(VersionDeLaApp.conVocesDeMicrosoft(tienda: true))
        XCTAssertTrue(VersionDeLaApp.conVocesDeMicrosoft(tienda: false))
        XCTAssertFalse(VersionDeLaApp.guionesDeAnuncios("www.youtube.com", tienda: true))
        XCTAssertTrue(VersionDeLaApp.guionesDeAnuncios("elpais.com", tienda: true))
        XCTAssertTrue(VersionDeLaApp.guionesDeAnuncios("www.youtube.com", tienda: false))
        XCTAssertFalse(Compra.activa, "en las pruebas no cobra")
        XCTAssertTrue(Compra.deja(.proyecto))
    }

    /// Lo que se manda a una nube de IA tiene nombre y pide permiso; lo demas
    /// (Drive, una web) no es de esta lista. Y los avisos van en la app.
    func testLasNubesQuePidenPermiso() {
        XCTAssertEqual(PermisoDeTerceros(servidor: "api.anthropic.com"), .claude)
        XCTAssertEqual(PermisoDeTerceros(servidor: "API.deepseek.com"), .deepseek)
        XCTAssertEqual(PermisoDeTerceros(servidor: "api.typesafe.ai"), .typesafe)
        XCTAssertNil(PermisoDeTerceros(servidor: "www.googleapis.com"))
        XCTAssertNil(PermisoDeTerceros(servidor: "api.anthropic.com.malo.com"))
        XCTAssertNil(PermisoDeTerceros(servidor: nil))
        XCTAssertTrue(HojaDeLicencias.texto.contains("uniffi"), "Licencias.txt no va en la app")
        XCTAssertFalse(HojaDeLicencias.texto.contains("GNU GENERAL PUBLIC LICENSE"))
        XCTAssertNotNil(Bundle.main.url(forResource: "PrivacyInfo", withExtension: "xcprivacy"))
    }

    func testCadaFicheroVaASuVisor() {
        XCTAssertEqual(TipoDeFichero(extension: "DWG"), .plano)
        XCTAssertEqual(TipoDeFichero(extension: "ifc"), .modelo3d)
        XCTAssertEqual(TipoDeFichero(extension: "pdf"), .documento)
        XCTAssertEqual(TipoDeFichero(extension: "xlsx"), .documento)
        // Los cronogramas y presupuestos: al visor de paginas, no a Vista Rapida.
        for e in ["mpp", "mpt", "mpx", "XER", "bc3"] {
            XCTAssertEqual(TipoDeFichero(extension: e), .documento, e)
        }
        XCTAssertEqual(TipoDeFichero(extension: "m4a"), .medio)
        XCTAssertEqual(TipoDeFichero(extension: "heic"), .imagen)
        XCTAssertEqual(TipoDeFichero(extension: "zip"), .otro)
    }

    func testCadaSeccionTieneTituloEIcono() {
        for s in Seccion.allCases {
            XCTAssertFalse(s.titulo.isEmpty)
            XCTAssertFalse(s.icono.isEmpty)
        }
    }
}
