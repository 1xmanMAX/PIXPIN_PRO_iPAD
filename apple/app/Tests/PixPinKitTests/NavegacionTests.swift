import XCTest
@testable import PixPinKit

final class NavegacionTests: XCTestCase {
    @MainActor
    func testElFondoDeUnaPaginaSaleDeSuEstilo() {
        XCTAssertEqual(ControladorHtmlIPad.color(css: "rgb(255, 0, 0)"), UIColor(red: 1, green: 0, blue: 0, alpha: 1))
        XCTAssertNil(ControladorHtmlIPad.color(css: "rgba(0, 0, 0, 0)"))
        XCTAssertNil(ControladorHtmlIPad.color(css: ""))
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
