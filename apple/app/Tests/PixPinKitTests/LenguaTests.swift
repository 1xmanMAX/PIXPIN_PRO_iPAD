// Los catorce idiomas de Windows en la interfaz (`Lengua.swift`, traido del
// Mac f0955fb): los textos salen del catalogo de `pixpin-store` por el
// puente, el selector guarda el mismo codigo que Windows, el de «sistema»
// dice el de este aparato y el arabe va de derecha a izquierda.

import Foundation
import PixPinCore
@testable import PixPinKit
import SwiftUI
import XCTest

@MainActor
final class LenguaTests: XCTestCase {
    func testEnLasPruebasLosTextosSonLosDeWindowsEnEspanol() {
        XCTAssertEqual(Lengua.t("ajustes-idioma"), "Idioma")
        XCTAssertEqual(Lengua.t("ajustes2-sec-general"), "General")
        XCTAssertEqual(Lengua.t("carpeta-paginas", ["n": 1]), "1 página")
        XCTAssertEqual(Lengua.t("carpeta-paginas", ["n": 3]), "3 páginas")
        XCTAssertEqual(Lengua.direccion, .leftToRight)
        // Lo que se migro a claves dice lo mismo que antes, en espanol.
        XCTAssertEqual(SeccionAjustes.asistente.titulo, "Asistente")
        XCTAssertEqual(FilasAjustes.dias(0), "Nunca")
        XCTAssertEqual(FilasAjustes.dias(1), "1 día")
        XCTAssertEqual(FilasAjustes.dias(30), "30 días")
    }

    func testElSelectorTieneElDelAparatoYLosCatorceConSuNombre() {
        let o = Lengua.opciones
        XCTAssertEqual(o.count, 15)
        XCTAssertEqual(o.first?.valor, "sistema")
        XCTAssertEqual(o.first?.nombre, "El de \(Lengua.sistemaDelAparato)")
        XCTAssertEqual(Lengua.codigos, ["es", "en", "zh-CN", "hi", "ar", "pt-BR", "fr", "de", "ja", "ru", "ko",
                                        "it", "id", "tr"])
        XCTAssertTrue(o.contains { $0.nombre == "日本語" })
        // Caso negativo: en el iPad no se habla de macOS.
        XCTAssertFalse(o.contains { $0.nombre.contains("macOS") })
    }

    func testOtroIdiomaTraduceYElArabeVaDeDerechaAIzquierda() {
        let en = CatalogoDeTextos.nuevo(idioma: "en", localeSistema: "es")
        XCTAssertEqual(en.t(clave: "ajustes-idioma"), "Language")
        let ar = CatalogoDeTextos.nuevo(idioma: "ar", localeSistema: "es")
        XCTAssertTrue(ar.deDerechaAIzquierda())
        XCTAssertEqual(ar.etiqueta(), "ar-SA")
        let sistema = CatalogoDeTextos.nuevo(idioma: "sistema", localeSistema: "fr-CA")
        XCTAssertTrue(sistema.sigueAlSistema())
        XCTAssertEqual(sistema.etiqueta(), "fr-FR")
    }

    func testElIdiomaPoneElDeIOSParaEstaApp() throws {
        let nombre = "pixpin-lengua-\(UUID().uuidString)"
        let d = try XCTUnwrap(UserDefaults(suiteName: nombre))
        ModeloAjustes.aplicar(idioma: "ja", en: d)
        XCTAssertEqual(d.stringArray(forKey: "AppleLanguages"), ["ja"])
        ModeloAjustes.aplicar(idioma: "zh-CN", en: d)
        XCTAssertEqual(d.stringArray(forKey: "AppleLanguages"), ["zh-Hans"])
        // `object(forKey:)` cae al dominio global (su AppleLanguages): lo
        // que cuenta es que el de la app ya no lo lleve (Mac 94dd3e5).
        ModeloAjustes.aplicar(idioma: "sistema", en: d)
        XCTAssertNil(d.persistentDomain(forName: nombre)?["AppleLanguages"])
        // Caso negativo: un codigo que no es de los catorce no se pone.
        ModeloAjustes.aplicar(idioma: "xx", en: d)
        XCTAssertNil(d.persistentDomain(forName: nombre)?["AppleLanguages"])
    }
}
