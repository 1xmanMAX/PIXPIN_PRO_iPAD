// Los visores a pantalla completa mientras se mueven y las herramientas del
// lienzo encima de un documento.

import PixPinCore
import SwiftUI
@testable import PixPinKit
import UIKit
import XCTest

final class PantallaCompletaTests: XCTestCase {
    // MARK: Moverse y quedarse quieto

    @MainActor func testAlMoverseSeVaYAlPararVuelve() {
        let q = QuietudDelVisor()
        var cambios: [Bool] = []
        let vuelve = expectation(description: "quieto otra vez")
        q.alCambiar = { m in
            cambios.append(m)
            if !m { vuelve.fulfill() }
        }
        XCTAssertFalse(q.moviendo)
        q.movido()
        q.movido()
        XCTAssertTrue(q.moviendo)
        wait(for: [vuelve], timeout: 3)
        XCTAssertFalse(q.moviendo)
        XCTAssertEqual(cambios, [true, false])
    }

    @MainActor func testAlAcercarSeQuedaLimpioHastaPedirlo() {
        let q = QuietudDelVisor()
        q.acercado()
        XCTAssertFalse(q.limpio, "editando, no")
        q.permitir(true)
        q.acercado()
        XCTAssertTrue(q.moviendo)
        XCTAssertTrue(q.conBoton)
        // Quieto o tocando la hoja, sigue limpio; su boton lo trae y lo quita.
        q.tocado()
        XCTAssertTrue(q.moviendo)
        q.alternarLimpio()
        XCTAssertFalse(q.moviendo)
        XCTAssertTrue(q.conBoton, "para volver a quitarlo")
        q.alternarLimpio()
        XCTAssertTrue(q.moviendo)
        q.permitir(false)
        XCTAssertFalse(q.moviendo, "al ponerse a anotar vuelven los mandos")
    }

    func testElBotonDeLimpioQuedaAlAlcanceYDentro() {
        XCTAssertEqual(BotonDeLimpio.altura(alto: 850, guardada: -1), 663, accuracy: 0.01)
        XCTAssertLessThanOrEqual(BotonDeLimpio.altura(alto: 390, guardada: -1), 390 - 23)
        XCTAssertEqual(BotonDeLimpio.altura(alto: 800, guardada: 0.5), 400)
        XCTAssertGreaterThanOrEqual(BotonDeLimpio.altura(alto: 800, guardada: 0), 150, "cabe la ✕ encima")
        // La ✕ esta en el mismo sitio con el boton debajo y sin el.
        let con = BotonDeLimpio.fondo(alto: 760, guardada: -1, conBoton: true)
        XCTAssertEqual(BotonDeLimpio.fondo(alto: 760, guardada: -1, conBoton: false), con - BotonDeLimpio.lado - 8, accuracy: 0.01)
        // Y por encima de una tarjeta o de un panel.
        XCTAssertEqual(BotonDeLimpio.fondo(alto: 760, guardada: -1, conBoton: false, tapado: 300), 452, accuracy: 0.01)
        XCTAssertEqual(BotonDeLimpio.fondo(alto: 760, guardada: -1, conBoton: false, tapado: 60),
                       BotonDeLimpio.fondo(alto: 760, guardada: -1, conBoton: false))
    }

    /// Dos planos abiertos a la vez, y de uno a otro.
    @MainActor func testVariosDocumentosAbiertos() {
        let nav = Navegacion()
        let a = Visor.plano(url: URL(fileURLWithPath: "/a.dwg"), titulo: "A")
        // El de coordenadas tambien se queda abierto.
        let b = Visor.puntos(url: URL(fileURLWithPath: "/b.csv"), titulo: "B")
        nav.abrir(a)
        nav.esconderVisor()
        XCTAssertNil(nav.visor)
        XCTAssertEqual(nav.abiertos.map(\.id), [a.id], "sigue abierto")
        nav.abrir(b)
        XCTAssertEqual(nav.abiertos.map(\.id), [a.id, b.id])
        nav.cambiar(a: a.id)
        XCTAssertEqual(nav.visor?.id, a.id)
        XCTAssertEqual(nav.abiertos.count, 2, "el otro no se cierra al pasar")
        nav.cerrarVisor()
        XCTAssertEqual(nav.abiertos.map(\.id), [b.id])
        // Abrirlo otra vez vuelve al que estaba.
        nav.abrir(b)
        XCTAssertEqual(nav.abiertos.count, 1)
        // Lo que se abre encima sin haberlo dejado lo sustituye, como siempre.
        nav.cerrarVisor()
        nav.abrir(a)
        nav.abrir(b)
        XCTAssertEqual(nav.abiertos.map(\.id), [b.id])
        // Un video no se queda sonando escondido.
        nav.abrir(.medio(url: URL(fileURLWithPath: "/v.mp4"), titulo: "V"))
        nav.esconderVisor()
        XCTAssertTrue(nav.abiertos.isEmpty)
        // Y nunca mas de cinco.
        for i in 0 ..< 8 {
            nav.abrir(.plano(url: URL(fileURLWithPath: "/\(i).dwg"), titulo: "\(i)"))
            nav.esconderVisor()
        }
        XCTAssertEqual(nav.abiertos.count, Navegacion.topeDeAbiertos)
    }

    @MainActor func testUnToqueLoDejaVerYa() {
        let q = QuietudDelVisor()
        q.movido()
        q.tocado()
        XCTAssertFalse(q.moviendo)
    }

    // MARK: Deslizar para responder sin quitarle el dedo a la lista

    @MainActor func testSoloDeLadoSeDejaDeDesplazar() {
        // De arriba abajo, y en diagonal, es de la lista.
        XCTAssertFalse(PanDeLado.vaDeLado(CGPoint(x: 0, y: 400), .izquierda))
        XCTAssertFalse(PanDeLado.vaDeLado(CGPoint(x: -300, y: -300), .izquierda))
        XCTAssertFalse(PanDeLado.vaDeLado(CGPoint(x: -120, y: 100), .losDos))
        XCTAssertFalse(PanDeLado.vaDeLado(.zero, .losDos))
        // A la izquierda, responder; a la derecha, solo donde valen los dos.
        XCTAssertTrue(PanDeLado.vaDeLado(CGPoint(x: -300, y: 40), .izquierda))
        XCTAssertFalse(PanDeLado.vaDeLado(CGPoint(x: 300, y: 40), .izquierda))
        XCTAssertTrue(PanDeLado.vaDeLado(CGPoint(x: 300, y: 40), .losDos))
    }

    @MainActor func testElGestoDeResponderEsperaALoQueSeDesplazaDeLado() {
        let d = PanDeLado.Delegado(.izquierda)
        let tabla = UIScrollView(frame: CGRect(x: 0, y: 0, width: 200, height: 100))
        tabla.contentSize = CGSize(width: 600, height: 100)
        XCTAssertTrue(d.gestureRecognizer(UIPanGestureRecognizer(), shouldRequireFailureOf: tabla.panGestureRecognizer))
        let chat = UIScrollView(frame: CGRect(x: 0, y: 0, width: 200, height: 100))
        chat.contentSize = CGSize(width: 200, height: 3000)
        XCTAssertFalse(d.gestureRecognizer(UIPanGestureRecognizer(), shouldRequireFailureOf: chat.panGestureRecognizer))
    }

    // MARK: La barra de abajo de la lista de chats

    func testLaBarraSeEscondeBajandoYVuelveSubiendo() {
        let b = SeguidorDeLaBarra()
        func sitio(_ y: CGFloat) -> SeguidorDeLaBarra.Sitio { .init(y: y, tope: 1000) }
        XCTAssertEqual(b.seVe(sitio(0)), true)
        // Despacio, de poco en poco, tambien cuenta.
        XCTAssertNil(b.seVe(sitio(15)))
        XCTAssertEqual(b.seVe(sitio(30)), false)
        XCTAssertNil(b.seVe(sitio(300)))
        XCTAssertNil(b.seVe(sitio(290)))
        XCTAssertEqual(b.seVe(sitio(270)), true)
        // El rebote de abajo no la cambia; arriba del todo, siempre.
        XCTAssertNil(b.seVe(sitio(1020)))
        XCTAssertEqual(b.seVe(sitio(-5)), true)
        // Si todo cabe, siempre.
        XCTAssertEqual(b.seVe(.init(y: 40, tope: 0)), true)
    }

    @MainActor func testCadaAccesoDeLaBarraTieneSuNombre() {
        let h = HuecosDeLaBarra.compartidos
        XCTAssertGreaterThan(h.accesos.count, 6)
        for a in h.accesos {
            XCTAssertNotEqual(Lengua.t(a.corta), a.corta, a.id)
            XCTAssertNotEqual(Lengua.t(a.nombre), a.nombre, a.id)
        }
    }

    // MARK: El hueco de las barras

    @MainActor func testElHuecoDejaElPrincipioALaVista() {
        let s = UIScrollView(frame: CGRect(x: 0, y: 0, width: 300, height: 400))
        s.contentSize = CGSize(width: 300, height: 4000)
        s.ponerHueco(arriba: 100, abajo: 34)
        XCTAssertEqual(s.contentOffset.y, -100)
        // A media lectura no se mueve nada.
        s.contentOffset.y = 900
        s.ponerHueco(arriba: 60, abajo: 34)
        XCTAssertEqual(s.contentOffset.y, 900)
        XCTAssertEqual(s.contentInset.top, 60)
    }

    // MARK: El modo noche del PDF

    /// El color de en medio de `v`, tal como sale en la pantalla.
    @MainActor private func color(de v: UIView) throws -> [CGFloat] {
        let f = UIGraphicsImageRendererFormat()
        f.scale = 1
        f.preferredRange = .standard
        let i = UIGraphicsImageRenderer(bounds: v.bounds, format: f).image { _ in
            v.drawHierarchy(in: v.bounds, afterScreenUpdates: true)
        }
        return try self.color(de: i)
    }

    private func color(de i: UIImage) throws -> [CGFloat] {
        let cg = try XCTUnwrap(i.cgImage)
        let c = try XCTUnwrap(CGContext(data: nil, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4,
                                        space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
        c.draw(cg, in: CGRect(x: -cg.width / 2, y: -cg.height / 2, width: cg.width, height: cg.height))
        let px = try XCTUnwrap(c.data).assumingMemoryBound(to: UInt8.self)
        return (0 ..< 4).map { CGFloat(px[$0]) / 255 }
    }

    /// Lo blanco de una vista de UIKit (como la del PDF) sale en el papel
    /// oscuro, y un rojo sigue siendo rojo.
    @MainActor func testDeNocheSeOscureceLaVistaEntera() throws {
        struct Hoja: UIViewRepresentable {
            let c: UIColor
            func makeUIView(context: Context) -> UIView {
                let v = UIView()
                v.backgroundColor = c
                return v
            }
            func updateUIView(_ v: UIView, context: Context) {}
        }
        func pintada(_ c: UIColor, noche: Bool = true) throws -> [CGFloat] {
            let h = UIHostingController(rootView: Hoja(c: c).modifier(NocheDeLasHojas(activa: noche)).ignoresSafeArea())
            let w = UIWindow(frame: CGRect(x: 0, y: 0, width: 120, height: 120))
            w.rootViewController = h
            w.isHidden = false
            w.layoutIfNeeded()
            RunLoop.main.run(until: Date().addingTimeInterval(0.3))
            defer { w.isHidden = true }
            return try color(de: w)
        }
        // Sin una app de verdad detras no se pinta nada: no hay que mirar.
        guard try pintada(.white, noche: false)[0] > 0.9 else { throw XCTSkip("la ventana no se pinta") }
        let papel = try pintada(.white)
        for k in 0 ..< 3 { XCTAssertEqual(papel[k], TonoHojas.papelOscuro.r, accuracy: 0.06) }
        let tinta = try pintada(.black)
        XCTAssertGreaterThan(tinta[0], 0.8)
        let rojo = try pintada(UIColor(red: 0.8, green: 0.1, blue: 0.1, alpha: 1))
        XCTAssertGreaterThan(rojo[0], rojo[1] + 0.2)
    }

    /// Una pegatina se pinta al reves para que el filtro la deje como era.
    @MainActor func testLaPegatinaVuelveASuColor() throws {
        let quiero: [CGFloat] = [0.7, 0.5, 0.4]
        let f = UIGraphicsImageRendererFormat()
        f.scale = 1
        f.preferredRange = .standard
        let i = UIGraphicsImageRenderer(size: CGSize(width: 8, height: 8), format: f).image { c in
            UIColor(red: quiero[0], green: quiero[1], blue: quiero[2], alpha: 1).setFill()
            c.fill(CGRect(x: 0, y: 0, width: 8, height: 8))
        }
        let v = try color(de: NocheDeLasHojas.alReves(i))
        // Lo mismo que hace el filtro: girar el tono y el contraste.
        let luz = 0.213 * v[0] + 0.715 * v[1] + 0.072 * v[2]
        for k in 0 ..< 3 {
            let sale = (2 * luz - v[k] - 0.5) * CGFloat(NocheDeLasHojas.contraste) + 0.5
            XCTAssertEqual(sale, quiero[k], accuracy: 0.03)
        }
    }

    /// «Negro puro»: el papel de noche y los fondos de la app, apagados.
    @MainActor func testElNegroPuroApagaLosFondos() throws {
        let antes = ModoNoche.compartido.negro
        defer { ModoNoche.compartido.negro = antes }
        ModoNoche.compartido.negro = false
        XCTAssertEqual(NegroPuro.deNoche(0x1C1C1E), 0x1C1C1E)
        XCTAssertGreaterThan(TonoHojas.papelOscuro.r, 0.1)
        ModoNoche.compartido.negro = true
        XCTAssertEqual(NegroPuro.deNoche(0x1C1C1E), 0)
        XCTAssertEqual(NegroPuro.deNoche(0xF5F5F7), 0xF5F5F7)
        XCTAssertEqual(TonoHojas.papelOscuro.r, 0)
        // El blanco de un PDF pasa a negro exacto, y el negro a blanco.
        XCTAssertEqual(NocheDeLasHojas.contraste, -1)
        let fondo = UIColor(Paleta.v2.fondo).resolvedColor(with: UITraitCollection(userInterfaceStyle: .dark))
        var blanco: CGFloat = 1, alfa: CGFloat = 0
        XCTAssertTrue(fondo.getWhite(&blanco, alpha: &alfa))
        XCTAssertEqual(blanco, 0, accuracy: 0.001)
    }

    // MARK: El chat, cargado por delante

    /// Lo de antes llega entero detras de la primera pagina, y releer (tras
    /// sincronizar) no lo quita.
    @MainActor func testElChatSeCargaEnteroDetrasDeLaPrimeraPagina() async throws {
        let raiz = FileManager.default.temporaryDirectory.appendingPathComponent("chat-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: raiz) }
        let a = try Almacen(raiz: raiz, nombreDelAparato: "iPhone")
        let chat = try a.nucleo.crearChat(nombre: "Largo").id
        for i in 0 ..< 700 { _ = try a.nucleo.escribirNota(chat: chat, texto: "nota \(i)", respondeA: nil) }
        await a.abrir(chat: chat)
        XCTAssertEqual(a.mensajes[chat]?.count, Int(Almacen.tamPagina))
        XCTAssertTrue(a.quedanAnteriores(chat: chat))
        // Dos a la vez no la traen dos veces.
        async let una: Void = a.cargarAnteriores(chat: chat)
        async let otra: Void = a.cargarAnteriores(chat: chat)
        _ = await (una, otra)
        XCTAssertEqual(a.mensajes[chat]?.map(\.texto), (0 ..< 700).map { "nota \($0)" })
        XCTAssertFalse(a.quedanAnteriores(chat: chat))
        await a.abrir(chat: chat)
        XCTAssertEqual(a.mensajes[chat]?.count, 700)
        // El que se ve no se suelta al faltar memoria.
        a.aligerar(visible: nil)
        XCTAssertEqual(a.mensajes[chat]?.count, 700)
    }

    /// El ancla, sola: aguanta que tarde en crecer, que crezca en dos pasos
    /// y que despues le vuelvan a poner la posicion de antes.
    @MainActor func testElAnclaSostieneLoQueSeLee() {
        let s = UIScrollView(frame: CGRect(x: 0, y: 0, width: 300, height: 600))
        s.contentSize = CGSize(width: 300, height: 3000)
        s.contentOffset.y = 1600
        let ancla = AnclaDelChat()
        ancla.seguir(s)
        ancla.guardar()
        // Antes de que entre nada, manda el dedo.
        s.contentOffset.y = 1500
        XCTAssertEqual(s.contentOffset.y, 1500, accuracy: 0.5)
        RunLoop.main.run(until: Date().addingTimeInterval(0.7))
        s.contentSize = CGSize(width: 300, height: 40_000)
        ancla.mirar()
        XCTAssertEqual(s.contentOffset.y, 38_500, accuracy: 0.5)
        s.contentSize = CGSize(width: 300, height: 53_000)
        ancla.mirar()
        XCTAssertEqual(s.contentOffset.y, 51_500, accuracy: 0.5)
        s.contentOffset = CGPoint(x: 0, y: 1500)
        ancla.mirar()
        XCTAssertEqual(s.contentOffset.y, 51_500, accuracy: 0.5)
        // Y pasado el momento, o soltada, ya no estorba.
        ancla.soltar()
        s.contentOffset.y = 200
        XCTAssertEqual(s.contentOffset.y, 200, accuracy: 0.5)
        ancla.guardar()
        s.contentSize.height = 60_000
        RunLoop.main.run(until: Date().addingTimeInterval(0.7))
        s.contentOffset.y = 900
        XCTAssertEqual(s.contentOffset.y, 900, accuracy: 0.5)
    }

    /// Lo que entra por arriba no mueve lo que se esta leyendo.
    @MainActor func testLoDeAntesNoMueveLoQueSeLee() throws {
        struct Chat: View {
            let n: [Int]
            let ancla: AnclaDelChat
            var body: some View {
                ScrollView {
                    LazyVStack(spacing: 0) {
                        ForEach(n, id: \.self) { i in Color(white: i % 2 == 0 ? 0 : 1).frame(height: 50).id(i) }
                    }
                    .background { SujetarElChat(ancla: ancla) }
                }
                .defaultScrollAnchor(.bottom)
            }
        }
        func deslizable(_ v: UIView) -> UIScrollView? {
            (v as? UIScrollView) ?? v.subviews.lazy.compactMap { deslizable($0) }.first
        }
        let ancla = AnclaDelChat()
        let pagina = UIHostingController(rootView: Chat(n: Array(1000 ..< 1060), ancla: ancla))
        let w = UIWindow(frame: CGRect(x: 0, y: 0, width: 300, height: 600))
        w.rootViewController = pagina
        w.isHidden = false
        defer { w.isHidden = true }
        func esperar() { RunLoop.main.run(until: Date().addingTimeInterval(0.5)); w.layoutIfNeeded() }
        esperar()
        guard let s = deslizable(w), s.contentSize.height > 1000 else { throw XCTSkip("la ventana no se pinta") }
        s.setContentOffset(CGPoint(x: 0, y: s.contentOffset.y - 800), animated: false)
        esperar()
        let antes = s.contentSize.height - s.contentOffset.y
        XCTAssertTrue(ancla.lista === s, "la sonda no encontro la lista: \(String(describing: ancla.lista))")
        ancla.guardar()
        pagina.rootView = Chat(n: Array(0 ..< 1060), ancla: ancla)
        for _ in 0 ..< 6 where s.contentSize.height < 20_000 {
            pagina.view.setNeedsLayout()
            esperar()
        }
        // Sin una app detras, la ventana no se pone al dia: no hay que mirar.
        guard s.contentSize.height > 20_000 else { throw XCTSkip("la lista no se repinta") }
        XCTAssertEqual(s.contentSize.height - s.contentOffset.y, antes, accuracy: 60)
    }

    /// El escaneo sale en un PDF con todas sus hojas.
    func testElEscaneoEsUnPdf() throws {
        let hoja = UIGraphicsImageRenderer(size: CGSize(width: 200, height: 300)).image { c in
            UIColor.white.setFill()
            c.fill(CGRect(x: 0, y: 0, width: 200, height: 300))
        }
        let url = try XCTUnwrap(EscanerDelChat.pdf(paginas: 3, nombre: "Escaneo") { _ in hoja })
        defer { try? FileManager.default.removeItem(at: url.deletingLastPathComponent()) }
        let doc = try XCTUnwrap(CGPDFDocument(url as CFURL))
        XCTAssertEqual(doc.numberOfPages, 3)
        XCTAssertEqual(url.lastPathComponent, "Escaneo.pdf")
        XCTAssertNil(EscanerDelChat.pdf(paginas: 0, nombre: "x") { _ in hoja })
    }

    // MARK: El zoom, sujeto a los dedos

    /// Al acercar los puntos, lo de debajo de los dedos no se mueve.
    @MainActor func testElZoomDeLosPuntosSeQuedaBajoLosDedos() throws {
        let raiz = FileManager.default.temporaryDirectory.appendingPathComponent("zoom-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: raiz, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: raiz) }
        let nucleo = try Nucleo.abrir(raiz: raiz.path, nombreDelAparato: "iPhone")
        let url = raiz.appendingPathComponent("puntos.csv")
        try "1,1000.0,2000.0,100.0,EJ\n2,1008.0,2001.5,100.2,BC\n3,1016.0,2003.0,100.4,TN\n"
            .write(to: url, atomically: true, encoding: .utf8)
        let m = ModeloReplanteo(r: try nucleo.abrirReplanteo(ruta: url.path, nombre: "puntos.csv"), nombre: "puntos.csv",
                                url: url, nucleo: nucleo)
        defer { m.cerrar() }
        let t = CGSize(width: 375, height: 700)
        m.encuadrar(t)
        let dedos = CGPoint(x: 90, y: 510)
        let antes = m.aTerreno(dedos, t)
        m.acercarElPlano(2.5, en: dedos, t)
        let luego = m.aTerreno(dedos, t)
        XCTAssertEqual(antes.0, luego.0, accuracy: 1e-6)
        XCTAssertEqual(antes.1, luego.1, accuracy: 1e-6)
        // Y si los dedos se van, el terreno va con ellos.
        m.moverElPlano(CGSize(width: 40, height: -25))
        let movido = m.aTerreno(CGPoint(x: dedos.x + 40, y: dedos.y - 25), t)
        XCTAssertEqual(antes.0, movido.0, accuracy: 1e-6)
        XCTAssertEqual(antes.1, movido.1, accuracy: 1e-6)
        // En 3D, lo mismo con el punto que quede bajo los dedos.
        func donde() throws -> CGPoint {
            let v = m.r.vista3d(c: m.camara3D, ancho: 375, alto: 700, exageracion: 1, porCota: false)
            let p = try XCTUnwrap(v.puntos.first { $0.nombre == "1" })
            return CGPoint(x: CGFloat(p.x), y: CGFloat(p.y))
        }
        let sitio = try donde()
        m.acercar3D(1.8, en: sitio, t)
        let despues = try donde()
        XCTAssertEqual(sitio.x, despues.x, accuracy: 0.5)
        XCTAssertEqual(sitio.y, despues.y, accuracy: 0.5)
    }

    /// Al elegirlo en la lista se ve donde esta: a la vista, por encima de su
    /// tarjeta, y separado del de al lado.
    func testUnPuntoPedidoSeDistingueDeSuVecino() {
        XCTAssertEqual(ModeloReplanteo.aumento(10, vecino: 8), 10, "ya se distingue")
        XCTAssertEqual(ModeloReplanteo.aumento(2, vecino: 11), 4, accuracy: 1e-9)
        XCTAssertEqual(ModeloReplanteo.aumento(1, vecino: 0.1), 8, "sin perder de vista lo demas")
        XCTAssertEqual(ModeloReplanteo.aumento(3, vecino: nil), 3)
    }

    func testTocarLejosDelTecladoLoBaja() {
        XCTAssertTrue(OcultarTeclado.baja(y: 200, teclado: 500))
        XCTAssertFalse(OcultarTeclado.baja(y: 440, teclado: 500), "ahi van enviar y el micro")
        XCTAssertFalse(OcultarTeclado.baja(y: 200, teclado: .infinity), "sin teclado, nada")
        // Mover la lista de detras lo baja tambien pegado a el.
        XCTAssertTrue(OcultarTeclado.baja(y: 440, teclado: 500, enLista: true))
        XCTAssertFalse(OcultarTeclado.baja(y: 440, teclado: .infinity, enLista: true))
    }

    // MARK: Las tintas sobre un documento

    func testLaBarraDelDocumentoLlevaLasHerramientasDelLienzo() {
        let barra = HerramientasDeTinta.barra
        XCTAssertGreaterThan(barra.count, 6)
        XCTAssertFalse(barra.contains(.piezas))
        XCTAssertFalse(barra.contains(.herramienta("imagen")))
        XCTAssertTrue(HerramientasDeTinta.queNoSirven.isSuperset(of: ["mosaico", "lupa", "laser", "imagen"]))
    }

    func testQueDibujaYQueLlevaTiradores() {
        XCTAssertTrue(HerramientasDeTinta.dibuja("lapiz"))
        XCTAssertFalse(HerramientasDeTinta.dibuja("leer"))
        XCTAssertFalse(HerramientasDeTinta.dibuja("borrador"))
        XCTAssertFalse(HerramientasDeTinta.conTiradores("lapiz"))
        XCTAssertFalse(HerramientasDeTinta.conTiradores("leer"))
        XCTAssertTrue(HerramientasDeTinta.conTiradores("rectangulo"))
    }

    func testElColorDePartida() {
        XCTAssertEqual(HerramientasDeTinta.color(de: "lapiz").r, ColorTinta.todos[0].r)
        XCTAssertEqual(HerramientasDeTinta.color(de: "resaltador").r, ColorTinta.todos[4].r)
    }

    func testCadaCambioDeEstiloConSuClase() {
        XCTAssertEqual(HerramientasDeTinta.clase(.opacidad(valor: 50)), "opacidad")
        XCTAssertEqual(HerramientasDeTinta.clase(.rugosidad(valor: 1)), "rugosidad")
    }
}
