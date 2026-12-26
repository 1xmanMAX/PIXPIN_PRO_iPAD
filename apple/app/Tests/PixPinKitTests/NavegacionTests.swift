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
