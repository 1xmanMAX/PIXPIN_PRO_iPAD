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
        // Al ampliar, lo que se cogio sigue bajo los dedos.
        let c = ZoomSobreElChat.centro(CGRect(x: 0, y: 0, width: 100, height: 100), desde: CGPoint(x: 20, y: 50),
                                       ahora: CGPoint(x: 30, y: 50), escala: 2)
        XCTAssertEqual(c, CGPoint(x: 90, y: 50))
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
