// La pastilla de los lectores en el iPhone (1-nov, «como Android»): el
// icono del formato con el color de su familia y la extension, y cuando se
// ven la pastilla y el riel (se van al mover y vuelven con un toque).

@testable import PixPinKit
import XCTest

final class IPhoneDocumentosTests: XCTestCase {
    func testFamiliasConocidas() {
        XCTAssertEqual(FormatoDeArchivo.familia(de: "Informe.pdf"), FormatoDeArchivo.pdf)
        XCTAssertEqual(FormatoDeArchivo.familia(de: "carta.DOCX"), FormatoDeArchivo.word)
        XCTAssertEqual(FormatoDeArchivo.familia(de: "/a/b/libro.epub"), FormatoDeArchivo.libro)
        XCTAssertEqual(FormatoDeArchivo.familia(de: "cuentas.xlsx"), FormatoDeArchivo.hoja)
        XCTAssertEqual(FormatoDeArchivo.familia(de: "nota.md"), FormatoDeArchivo.texto)
        XCTAssertEqual(FormatoDeArchivo.familia(de: "pagina.html"), FormatoDeArchivo.codigo)
        XCTAssertTrue(FormatoDeArchivo.familia(de: "plano.dwg").textoOscuro)
    }

    func testSinExtensionYDesconocida() {
        XCTAssertEqual(FormatoDeArchivo.familia(de: "LEEME").nombre, "Archivo")
        XCTAssertEqual(FormatoDeArchivo.rotulo(de: "LEEME"), "")
        let rara = FormatoDeArchivo.familia(de: "x.qwe")
        XCTAssertEqual(rara.nombre, "QWE")
        // Siempre el mismo color para la misma extension.
        XCTAssertEqual(rara, FormatoDeArchivo.familia(de: "otro.qwe"))
    }

    func testRotulo() {
        XCTAssertEqual(FormatoDeArchivo.rotulo(de: "a.pdf"), "pdf")
        XCTAssertEqual(FormatoDeArchivo.rotulo(de: "a.xlsx"), "xlsx")
        XCTAssertEqual(FormatoDeArchivo.rotulo(de: "a.markdown"), "mark")
        XCTAssertNil(FormatoDeArchivo.extensionDe("a."))
        XCTAssertNil(FormatoDeArchivo.extensionDe("a.unaextensionlarguisima"))
    }

    func testBarrasDelLector() {
        // En el iPad, siempre.
        XCTAssertTrue(BarrasDelLector.visibles(compacto: false, aLaVista: false, ocupado: false))
        // En el iPhone, se van al mover...
        XCTAssertFalse(BarrasDelLector.visibles(compacto: true, aLaVista: false, ocupado: false))
        XCTAssertTrue(BarrasDelLector.visibles(compacto: true, aLaVista: true, ocupado: false))
        // ...salvo anotando, con un marcador o con los marcos.
        XCTAssertTrue(BarrasDelLector.visibles(compacto: true, aLaVista: false, ocupado: true))
    }
}
