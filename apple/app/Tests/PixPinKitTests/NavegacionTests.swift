import XCTest
@testable import PixPinKit

final class NavegacionTests: XCTestCase {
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
