// Pruebas de la camara para la reunion del PC (1-nov-2026): lo puro de
// Swift (a quien preguntar, los reintentos, el nombre de cada toma, el JPEG)
// y el reloj de la grabacion y el minuto, que estan en Rust (`RelojDeCamara`,
// `camaraRotulo`), con los numeros de Android.

import Foundation
import PixPinCore
@testable import PixPinKit
import XCTest

final class CamaraDelPcTests: XCTestCase {
    private func anuncio(_ grabacion: String, activa: Bool = true, pausa: Bool = false,
                         ms: Int64, duracion: Int64 = 0) -> AnuncioDeCamara {
        AnuncioDeCamara(grabacion: grabacion, titulo: "Clase", aparato: "PORTATIL", activa: activa,
                        enPausa: pausa, msActual: ms, duracion: duracion, reloj: 0, codecs: [])
    }

    func testElRelojCorreSeCongelaEnPausaYAcaba() {
        let r = RelojDeCamara.nuevo(anuncio: anuncio("g-1", ms: 754_000), ahora: 1_000, ida: 0)
        XCTAssertEqual(r.ms(ahora: 11_000), 764_000)
        r.alDia(anuncio: anuncio("g-1", pausa: true, ms: 764_000), ahora: 11_000, ida: 0)
        XCTAssertTrue(r.enPausa())
        XCTAssertEqual(r.ms(ahora: 60_000), 764_000)
        r.alDia(anuncio: anuncio("g-1", ms: 764_000), ahora: 60_000, ida: 0)
        XCTAssertEqual(r.ms(ahora: 65_000), 769_000)
        // Acabo: lo que duro, congelado.
        r.alDia(anuncio: anuncio("g-1", activa: false, ms: 0, duracion: 800_000), ahora: 70_000, ida: 0)
        XCTAssertTrue(r.acabado())
        XCTAssertEqual(r.ms(ahora: 999_000), 800_000)
    }

    func testElMinutoDeLaFotoEsElDelDisparoConLaIda() {
        // La pregunta tardo 80 ms en volver: el anuncio se escribio hace 40.
        let r = RelojDeCamara.nuevo(anuncio: anuncio("g-1", ms: 10_000), ahora: 0, ida: 40)
        XCTAssertEqual(r.ms(ahora: 0), 10_040)
        XCTAssertEqual(r.ms(ahora: 2_000), 12_040)
    }

    func testElRotuloYElMinutoComoAndroid() {
        XCTAssertEqual(camaraMinuto(ms: 754_000), "12:34")
        XCTAssertEqual(camaraMinuto(ms: 3_723_000), "1:02:03")
        XCTAssertEqual(camaraRotulo(ms: 754_000, enPausa: false, acabado: false), "● 12:34 grabando en el PC")
        XCTAssertEqual(camaraRotulo(ms: 754_000, enPausa: true, acabado: false), "‖ 12:34 en pausa")
        XCTAssertEqual(camaraDesfase(t0: 1_000, t1: 8_050, t2: 1_100), 7_000)
    }

    func testAQuienPreguntarPrimeroElDeAntesYALosDemasDeVezEnCuando() {
        let ahora: Int64 = 10_000_000
        // Con la pantalla abierta, a todos, el de antes primero.
        XCTAssertEqual(aQuienPreguntarCamara(ids: ["a", "pc", "b", "a"], todos: true, conCamara: [],
                                             preguntadoEn: [:], ahora: ahora, antes: "pc"),
                       ["pc", "a", "b"])
        // Sin ella: el que ya grabo, y el otro solo si hace mas de 5 min.
        let r = aQuienPreguntarCamara(ids: ["tel", "pc", "otro"], todos: false, conCamara: ["pc"],
                                      preguntadoEn: ["tel": ahora - 60_000, "otro": ahora - 6 * 60_000],
                                      ahora: ahora, antes: nil)
        XCTAssertEqual(r, ["pc", "otro"])
        // Caso negativo: sin nadie con direccion, a nadie.
        XCTAssertEqual(aQuienPreguntarCamara(ids: [], todos: true, conCamara: [], preguntadoEn: [:],
                                             ahora: ahora, antes: nil), [])
    }

    func testLosReintentosEsperanCadaVezMasHastaUnMinuto() {
        XCTAssertEqual(esperaDeReintento(fallos: 1), 2)
        XCTAssertEqual(esperaDeReintento(fallos: 3), 8)
        XCTAssertEqual(esperaDeReintento(fallos: 40), 60)
        XCTAssertEqual(esperaDeReintento(fallos: 0), 2)
    }

    func testElNombreDeLaTomaYLoQueNoSeReintenta() {
        let cuando = Date(timeIntervalSince1970: 1_761_559_512)
        let utc = TimeZone(identifier: "UTC")!
        XCTAssertEqual(nombreDeToma(cuando: cuando, zona: utc), "IMG_20251027_100512.jpg")
        XCTAssertTrue(camaraEsNoParaSiempre(error: "Solo se aceptan fotos (JPEG, PNG o WebP) y clips MP4"))
        XCTAssertFalse(camaraEsNoParaSiempre(error: "Está sincronizando con otro aparato"))
    }

    func testSoloSaleJpegHaciaElPc() {
        XCTAssertTrue(esJpeg(Data([0xFF, 0xD8, 0xFF, 0xE0])))
        XCTAssertFalse(esJpeg(Data([0x89, 0x50, 0x4E, 0x47])))
        XCTAssertEqual(jpegParaElPc(Data([0xFF, 0xD8, 0xFF, 0xE1, 1, 2])), Data([0xFF, 0xD8, 0xFF, 0xE1, 1, 2]))
        // Caso negativo: lo que no es una imagen no se convierte.
        XCTAssertNil(jpegParaElPc(Data("no es una foto".utf8)))
    }
}
