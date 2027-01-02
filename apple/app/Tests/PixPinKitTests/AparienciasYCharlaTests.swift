import PixPinCore
import SwiftUI
import XCTest
@testable import PixPinKit

/// Las apariencias, el entorno de un chat y la conversacion en vivo.
@MainActor
final class AparienciasYCharlaTests: XCTestCase {
    private func rgb(_ c: Color, noche: Bool) -> UInt32 {
        var (r, g, b, a): (CGFloat, CGFloat, CGFloat, CGFloat) = (0, 0, 0, 0)
        UIColor(c).resolvedColor(with: UITraitCollection(userInterfaceStyle: noche ? .dark : .light)).getRed(&r, green: &g, blue: &b, alpha: &a)
        return UInt32((r * 255).rounded()) << 16 | UInt32((g * 255).rounded()) << 8 | UInt32((b * 255).rounded())
    }

    func testCadaAparienciaPoneSusColoresYLaClasicaLosDeSiempre() {
        let antes = Apariencia.puesta
        defer { Apariencia.puesta = antes }
        Apariencia.puesta = .clasica
        XCTAssertEqual(rgb(Paleta.v2.tarjeta, noche: false), 0xFFFFFF)
        XCTAssertEqual(rgb(Paleta.v2.gris, noche: false), 0x6E6E73)
        let acento = rgb(Paleta.v2.acento, noche: false)
        Apariencia.puesta = .sencilla
        XCTAssertEqual(rgb(Paleta.v2.fondo, noche: false), 0xFAF9F6)
        XCTAssertEqual(rgb(Paleta.v2.texto, noche: true), 0xF1F0ED)
        // Lo que usan los visores no cambia con la apariencia.
        XCTAssertEqual(rgb(Paleta.v2.acento, noche: false), acento)
        Apariencia.puesta = .limpia
        XCTAssertEqual(rgb(Paleta.v2.fondo, noche: false), 0xF5F6F8)
    }

    func testSeLeeBienEnLasNuevas() throws {
        func luz(_ h: UInt32) -> Double {
            let v = [16, 8, 0].map { s -> Double in
                let c = Double((h >> UInt32(s)) & 0xFF) / 255
                return c <= 0.03928 ? c / 12.92 : pow((c + 0.055) / 1.055, 2.4)
            }
            return 0.2126 * v[0] + 0.7152 * v[1] + 0.0722 * v[2]
        }
        func contraste(_ a: UInt32, _ b: UInt32) -> Double {
            let (x, y) = (max(luz(a), luz(b)), min(luz(a), luz(b)))
            return (x + 0.05) / (y + 0.05)
        }
        for a in [Apariencia.limpia, .sencilla] {
            for noche in [false, true] {
                let p = try XCTUnwrap(a.paleta(noche: noche))
                for fondo in [p.fondo, p.superficie, p.superficieAlta, p.burbujaMia, p.burbujaAjena] {
                    XCTAssertGreaterThan(contraste(p.texto, fondo), 7, "\(a) \(noche)")
                    XCTAssertGreaterThan(contraste(p.apagado, fondo), 3.9, "\(a) \(noche) apagado")
                }
            }
        }
    }

    func testLaHoraDeCadaFila() throws {
        var c = Calendar(identifier: .gregorian)
        c.timeZone = .current
        let hoy = try XCTUnwrap(c.date(from: DateComponents(year: 2027, month: 1, day: 6, hour: 15)))
        func ms(_ dias: Int) -> Int64 { Int64((hoy.timeIntervalSince1970 - Double(dias) * 86_400) * 1000) }
        XCTAssertEqual(FilaProyecto.cuando(0, ahora: hoy, calendario: c), "")
        XCTAssertEqual(FilaProyecto.cuando(ms(1), ahora: hoy, calendario: c), "ayer")
        XCTAssertFalse(FilaProyecto.cuando(ms(0), ahora: hoy, calendario: c).isEmpty)
        XCTAssertNotEqual(FilaProyecto.cuando(ms(3), ahora: hoy, calendario: c), FilaProyecto.cuando(ms(30), ahora: hoy, calendario: c))
    }

    func testLasTareasDeUnChatSoloSonLasSuyas() async throws {
        let raiz = FileManager.default.temporaryDirectory.appendingPathComponent("pindesk-chat-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: raiz) }
        let nucleo = try Nucleo.abrir(raiz: raiz.path, nombreDelAparato: "iPad")
        let chat = try nucleo.crearChat(nombre: "Obra").id
        _ = try nucleo.apuntarTarea(texto: "Comprar pan", desfaseMs: 0)
        let m = ModeloTareas(nucleo: nucleo, soloChat: chat)
        await m.cargar()
        XCTAssertTrue(m.listas.isEmpty)
        await m.apuntar("Pedir cemento")
        await m.cargar()
        XCTAssertEqual(m.listas.map(\.chat), [chat])
        XCTAssertEqual(m.listas.flatMap(\.tareas).map(\.texto), ["Pedir cemento"])
        let todas = ModeloTareas(nucleo: nucleo)
        await todas.cargar()
        XCTAssertEqual(todas.listas.flatMap(\.tareas).count, 2)
    }

    func testLoHabladoConLaIaNoSaleEnElChat() throws {
        let raiz = FileManager.default.temporaryDirectory.appendingPathComponent("pindesk-ia-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: raiz) }
        let nucleo = try Nucleo.abrir(raiz: raiz.path, nombreDelAparato: "iPad")
        let chat = try nucleo.crearChat(nombre: "Obra").id
        let nota = try nucleo.escribirNota(chat: chat, texto: "medir la viga", respondeA: nil)
        let pregunta = try nucleo.escribirNota(chat: chat, texto: "@asistente ¿cuánto mide?", respondeA: nil)
        let lienzo = try nucleo.crearLienzo(chat: chat, nombre: nil)
        XCTAssertFalse(VistaChat.soloDeLaIa(nota))
        XCTAssertTrue(VistaChat.soloDeLaIa(pregunta))
        XCTAssertFalse(VistaChat.soloDeLaIa(lienzo))
        // Mandado desde el lado de la IA, se queda con ella.
        XCTAssertEqual(try nucleo.iaLoNuevoEsSuyo(chat: chat, desdeMs: lienzo.cuando), 1)
        let suyo = try nucleo.ultimosMensajes(chat: chat, cuantos: 10).mensajes.first { $0.id == lienzo.id }
        XCTAssertTrue(VistaChat.soloDeLaIa(try XCTUnwrap(suyo)))
    }

    func testLoQueSeDiceSaleFraseAFrase() {
        var f = FrasesParaDecir()
        XCTAssertEqual(f.dar("Es una grá"), [])
        XCTAssertEqual(f.dar("fica de esfuerzo. El pico"), ["Es una gráfica de esfuerzo."])
        XCTAssertEqual(f.dar(" está en 3.5 MPa, en plano.dwg. ¿Lo"), ["El pico está en 3.5 MPa, en plano.dwg."])
        XCTAssertEqual(f.acabar(), "¿Lo")
        XCTAssertTrue(f.hubo)
        XCTAssertEqual(FrasesParaDecir.limpia("**Carga** `viva`"), "Carga viva")
    }

    func testEmpiezaAHablarConLasPrimerasPalabras() {
        var f = FrasesParaDecir()
        XCTAssertEqual(f.dar("Claro"), [])
        XCTAssertEqual(f.dar(" que sí, el pico"), ["Claro que sí,"])
        XCTAssertEqual(f.dar(" está en el centro"), [])
        XCTAssertEqual(f.dar(". ¿Algo más?"), ["el pico está en el centro."])
        XCTAssertEqual(f.acabar(), "¿Algo más?")
    }

    func testElAgenteManejaSoloLoSuyo() {
        // Lo que no es de aqui sigue su camino.
        XCTAssertNil(ManejarLaApp.atender(#"{"pindesk":1,"accion":"ventana","cual":"tareas"}"#))
        XCTAssertNil(ManejarLaApp.atender("no es json"))
        // Un documento que ya no esta abierto, y algo que no existe: lo dice.
        for json in [#"{"accion":"manejar_app","que":"cerrar","ventana":9}"#, #"{"accion":"manejar_app","que":"volar"}"#] {
            guard case let .some(motivo) = ManejarLaApp.atender(json) else { XCTFail(json); continue }
            XCTAssertFalse((motivo ?? "").isEmpty, json)
        }
    }

    func testSabeDondeEsta() {
        let nav = Navegacion.compartida
        let (v, s, c, f) = (nav.visor, nav.seccion, nav.chatAbierto, nav.enFunciones)
        defer { (nav.visor, nav.seccion, nav.chatAbierto, nav.enFunciones) = (v, s, c, f) }
        (nav.visor, nav.chatAbierto, nav.enFunciones) = (nil, nil, false)
        nav.seccion = .tareas
        XCTAssertEqual(ManejarLaApp.donde(nil).sitio, "la pantalla Tareas")
        nav.seccion = .proyectos
        XCTAssertEqual(ManejarLaApp.donde(nil).sitio, "la lista de chats")
        nav.visor = .plano(url: URL(fileURLWithPath: "/x/casa.dwg"), titulo: "casa.dwg")
        XCTAssertEqual(ManejarLaApp.donde(nil).sitio, "el plano «casa.dwg»")
    }

    func testElDesenfoqueSePoneYSeQuitaSinRomperse() {
        // Una animacion a medias que se suelta sin pararla tumba la app.
        for _ in 0 ..< 3 {
            let w = UIWindow(frame: CGRect(x: 0, y: 0, width: 300, height: 200))
            let d = VistaDesenfoque(arriba: true)
            d.frame = w.bounds
            w.addSubview(d)
            w.isHidden = false
            d.layoutIfNeeded()
            NotificationCenter.default.post(name: UIApplication.didBecomeActiveNotification, object: nil)
            d.removeFromSuperview()
        }
    }

    func testPulsandoParaHablarSoloSeGuardaLoDelBoton() {
        let p = LoPulsado()
        // Manos libres: no se queda con nada.
        XCTAssertFalse(p.oir([1, 2]))
        p.poner(true)
        XCTAssertTrue(p.oir([9, 9, 9]))
        _ = p.empezar()
        XCTAssertTrue(p.oir([1, -2]))
        XCTAssertTrue(p.oir([3]))
        let d = p.acabar() ?? Data()
        XCTAssertEqual(d.count, 44 + 6)
        XCTAssertEqual(String(decoding: d.prefix(4), as: UTF8.self), "RIFF")
        XCTAssertEqual(Array(d.suffix(6)), [1, 0, 254, 255, 3, 0])
        // Soltado, otra vez nada.
        XCTAssertTrue(p.oir([7]))
        XCTAssertEqual(p.acabar()?.count, 44)
    }

    func testLosMotoresDePinDeskSonLosDePorDefecto() {
        let d = UserDefaults.standard
        let (a, b) = (d.string(forKey: MotorDeVoz.clave), d.string(forKey: VozDeLaApp.clave))
        defer { d.set(a, forKey: MotorDeVoz.clave); d.set(b, forKey: VozDeLaApp.clave) }
        d.removeObject(forKey: MotorDeVoz.clave)
        d.removeObject(forKey: VozDeLaApp.clave)
        XCTAssertEqual(MotorDeVoz.puesto, .tinyasr)
        XCTAssertEqual(VozDeLaApp.puesta, .pokka)
        // Sin bajar, se sigue oyendo y hablando con los de Apple.
        if !HablaDePokka.faltan.isEmpty { XCTAssertFalse(HablaDePokka.lista) }
        if TinyAsr.faltan(["es"])?.isEmpty == false { XCTAssertEqual(MotorDeVoz.deAhora(["es"]), .apple) }
        XCTAssertEqual(MotorDeVoz.deAhora(["xx"]), .apple)
        XCTAssertTrue(HablaDePokka.idiomas.isSuperset(of: ["es", "en"]))
    }

    func testLaSalidaDeVozSuenaYSeVacia() async {
        let s = SalidaDeVoz()
        let vacia = expectation(description: "vacia")
        s.alVaciarse = { vacia.fulfill() }
        s.poner(velocidad: 1, volumen: 0)
        s.meter(Data(count: 2_400 * 4))
        s.meter(Data(count: 2_400 * 4))
        XCTAssertFalse(s.vacia)
        let mira = Task { @MainActor in
            while !Task.isCancelled { try? await Task.sleep(nanoseconds: 100_000_000); s.vigilar() }
        }
        await fulfillment(of: [vacia], timeout: 15)
        mira.cancel()
        XCTAssertEqual(s.posicion, 4_800)
        s.callar()
    }

    func testLoQueSenalaNoSeLeeYVaConSuFrase() {
        let m = MarcasDelAgente.sacar("Mira.\u{E000} Es esta de acá.")
        XCTAssertEqual(m.texto, "Mira. Es esta de acá.")
        XCTAssertEqual(m.marcas.map(\.marca), [0xE000])
        XCTAssertEqual(m.marcas[0].a, 5.0 / 21.0, accuracy: 0.001)
        XCTAssertEqual(MarcasDelAgente.sin("\u{E001}Hola 👋"), "Hola 👋")
        // Partido en frases, la marca sigue con la suya.
        var f = FrasesParaDecir()
        let dichas = f.dar("Son tres partes. \u{E002}Esta es la zapata. ") + [f.acabar()]
        XCTAssertEqual(dichas.filter { !MarcasDelAgente.sacar($0).marcas.isEmpty }.map { MarcasDelAgente.sin($0) }, ["Esta es la zapata."])
    }

    func testEncuentraLoQueSenalaEntreLoLeido() {
        let p = ["El", "cuadrado", "a²", "+", "b²", "=", "c²", "de", "Pitágoras"].enumerated().map { i, t in
            PalabraLeida(texto: t, x: Float(i * 50), y: 10, ancho: 40, alto: 20, renglon: 0)
        }
        XCTAssertEqual(BuscarEnLoLeido.sitio(de: "a² + b² = c²", en: p), CGRect(x: 100, y: 10, width: 240, height: 20))
        XCTAssertEqual(BuscarEnLoLeido.sitio(de: "PITAGORAS", en: p)?.minX, 400)
        XCTAssertNil(BuscarEnLoLeido.sitio(de: "momento flector", en: p))
        XCTAssertNil(BuscarEnLoLeido.sitio(de: "", en: p))
    }

    private func esquinas(_ c: CGPoint, _ w: CGFloat, _ h: CGFloat, giro g: CGFloat = 0) -> [CGPoint] {
        [(-1, -1), (1, -1), (1, 1), (-1, 1)].map { (a: CGFloat, b: CGFloat) in
            let (x, y) = (a * w / 2, b * h / 2)
            return CGPoint(x: c.x + x * cos(g) - y * sin(g), y: c.y + x * sin(g) + y * cos(g))
        }
    }

    func testLaMarcaQuedaCentradaEnLoQueSenala() {
        let c = CGPoint(x: 160, y: 220)
        for g in [GestoDelAgente.caja, .circulo, .resalta] {
            for giro in [0, 0.6, -1.2] as [CGFloat] {
                let p = esquinas(c, 120, 30, giro: giro)
                let r = GeometriaDeMarca(p).trazo(g, 1).boundingRect
                XCTAssertEqual(r.midX, c.x, accuracy: 0.6, "\(g) \(giro)")
                XCTAssertEqual(r.midY, c.y, accuracy: 0.6, "\(g) \(giro)")
                XCTAssertTrue(r.insetBy(dx: -0.5, dy: -0.5).contains(GeometriaDeMarca.caja(p)), "\(g) \(giro)")
            }
        }
        // En diagonal ocupa lo suyo, no el cuadro que lo abarca.
        let d = GeometriaDeMarca(esquinas(c, 200, 10, giro: 0.785)).trazo(.resalta, 1)
        XCTAssertTrue(d.contains(c))
        XCTAssertFalse(d.contains(CGPoint(x: c.x + 60, y: c.y - 60)))
        // Algo diminuto tambien se ve.
        XCTAssertGreaterThanOrEqual(GeometriaDeMarca(esquinas(c, 2, 2)).trazo(.caja, 1).boundingRect.width, 24)
    }

    func testElPunteroNoSeSaleNiTapaLoQueSenala() {
        let t = CGSize(width: 375, height: 667)
        let q = GeometriaDeMarca(esquinas(CGPoint(x: 160, y: 220), 120, 40)).punta(.caja, en: t)
        XCTAssertFalse(CGRect(x: 100, y: 200, width: 120, height: 40).contains(q))
        let esquina = GeometriaDeMarca(esquinas(CGPoint(x: 380, y: 680), 40, 40)).punta(.caja, en: t)
        XCTAssertLessThan(esquina.x, 360)
        XCTAssertLessThan(esquina.y, 620)
        let l = GeometriaDeMarca([CGPoint(x: 50, y: 300), CGPoint(x: 200, y: 150)])
        XCTAssertEqual(l.punta(.flecha, en: t), CGPoint(x: 200, y: 150))
        XCTAssertEqual(l.trazo(.linea, 0.5).boundingRect.maxX, 125, accuracy: 0.5)
    }

    func testLosPasosSeQuedanYLoDemasDejaElSitio() {
        let a = PunteroDelAgente.Ancla(donde: { nil })
        var v: [PunteroDelAgente.Marca] = []
        for (i, g) in [GestoDelAgente.numero, .resalta, .numero, .flecha, .caja].enumerated() {
            v = PunteroDelAgente.con(.init(id: i, gesto: g, ancla: a), en: v)
        }
        XCTAssertEqual(v.map(\.gesto), [.numero, .numero, .flecha, .caja])
        XCTAssertEqual(v.map(\.numero), [1, 2, 0, 0])
        for i in 10 ..< 30 { v = PunteroDelAgente.con(.init(id: i, gesto: .numero, ancla: a), en: v) }
        XCTAssertEqual(v.count, 6)
        XCTAssertEqual(v.last?.numero, 22)
    }

    func testSoloSeMueveLoQueNoSeVe() {
        let libre = CGRect(x: 8, y: 90, width: 359, height: 350)
        XCTAssertEqual(PunteroDelAgente.loQueFalta(CGRect(x: 50, y: 120, width: 80, height: 30), libre), .zero)
        let abajo = PunteroDelAgente.loQueFalta(CGRect(x: 50, y: 600, width: 80, height: 30), libre)
        XCTAssertEqual(abajo, CGVector(dx: 0, dy: libre.midY - 615))
        XCTAssertEqual(PunteroDelAgente.loQueFalta(CGRect(x: -700, y: 100, width: 900, height: 30), libre).dx, 708)
    }

    func testLaPestanaNoLlegaALasBarras() {
        XCTAssertEqual(PestanaDeCharla.altura(0), 0.16)
        XCTAssertEqual(PestanaDeCharla.altura(1), 0.74)
        XCTAssertEqual(PestanaDeCharla.altura(0.6), 0.6)
    }

    func testLasOrdenesDeLaCharla() {
        XCTAssertEqual(OrdenDeLaCharla.de("¡Para!"), .callar)
        XCTAssertEqual(OrdenDeLaCharla.de("Adiós."), .terminar)
        XCTAssertEqual(OrdenDeLaCharla.de("Gracias, eso es todo"), .terminar)
        XCTAssertNil(OrdenDeLaCharla.de("Para mañana crea una tarea"))
        XCTAssertNil(OrdenDeLaCharla.de("¿Qué significa esta palabra?"))
    }
}
