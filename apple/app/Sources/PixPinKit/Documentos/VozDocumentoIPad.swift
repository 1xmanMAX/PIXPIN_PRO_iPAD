// **Escuchar un PDF en voz alta** en el iPad (la L del lector de Windows y
// del Mac): el texto de cada hoja (`PDFPage.string`) se corta en trozos con
// `VozAlta.cortes` (en UTF-16, lo que pide `PDFPage.selection(for:)`) y se
// dice trozo a trozo, resaltando en la hoja lo que suena y la palabra por la
// que va. Con las mismas voces que los demas lectores (`AltavozMicrosoft`: la
// natural del iPhone si la hay y, si no, las de Microsoft); antes iba siempre
// con la del sistema, que sonaba a robot.
//
// Es la voz del lector, no la de la app (`LeerEnVoz` del Mac, que en el iPad
// es de la zona de voz): suena mientras el visor esta abierto.

import AVFoundation
import Foundation
import PDFKit
import UIKit

@MainActor
final class VozDocumentoIPad: NSObject, ObservableObject {
    @Published private(set) var leyendo = false
    @Published private(set) var enPausa = false
    @Published private(set) var velocidad = VelocidadGuardada.leer(VelocidadGuardada.claveLeer, validas: VozAlta.velocidades)
    /// «Mónica · mejorada»: la voz que lee.
    @Published private(set) var nombreVoz = ""

    weak var vistaPDF: PDFView?
    /// Donde se paro (pagina y altura dentro de ella, 0 arriba): el lector
    /// pone ahi el marcador verde de la voz.
    var alParar: ((_ pagina: Int, _ altura: Double) -> Void)?

    private struct Trozo {
        let pagina: Int
        let rango: NSRange
        let texto: String
    }

    private let altavoz: Altavoz
    private var trozos: [Trozo] = []
    private var actual = 0
    private var voz: AVSpeechSynthesisVoice?
    /// Cada frase que se da es otra vuelta: lo que avise una vieja no cuenta.
    private var vuelta = 0
    /// En pausa a media frase: seguir es seguir ahi.
    private var aMedias = false

    init(altavoz: Altavoz? = nil) {
        self.altavoz = altavoz ?? AltavozMicrosoft()
        super.init()
    }

    var vivo: Bool { leyendo || enPausa }

    /// Empieza a leer `doc` desde la altura `dentro` (0 arriba, 1 abajo) de
    /// la hoja `pagina`, o sigue si estaba en pausa. Los trozos se cortan
    /// fuera del hilo principal.
    func alternar(doc: PDFDocument?, pagina: Int, dentro: Double = 0) {
        if leyendo {
            pausar()
            return
        }
        if enPausa {
            seguir()
            return
        }
        guard let doc else { return }
        var textos: [(Int, String)] = []
        for i in 0..<doc.pageCount {
            if let s = doc.page(at: i)?.string, !s.isEmpty { textos.append((i, s)) }
        }
        let hojas = textos
        Task {
            let hechos = await Task.detached(priority: .userInitiated) { () -> [Trozo] in
                var t: [Trozo] = []
                for (i, s) in hojas {
                    let ns = s as NSString
                    for r in VozAlta.cortes(s, tope: VozAlta.tope) {
                        let dicho = VozAlta.paraDecir(ns.substring(with: r))
                        if !dicho.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                            t.append(Trozo(pagina: i, rango: r, texto: dicho))
                        }
                    }
                }
                return t
            }.value
            guard !hechos.isEmpty else { return }
            self.trozos = hechos
            let muestra = hechos.prefix(12).map(\.texto).joined(separator: " ")
            let idioma = VozAlta.idiomaParaLeer(muestra: muestra, lang: "",
                                                delEquipo: Locale.current.identifier)
            self.voz = VozAlta.voz(para: idioma, preferida: VozAlta.preferida(lengua: idioma))
                ?? AVSpeechSynthesisVoice(language: VozAlta.idiomaDeLaApp)
            if let m = self.altavoz as? AltavozMicrosoft {
                m.idioma = idioma
                self.nombreVoz = m.rotulo(self.voz)
            } else {
                self.nombreVoz = self.voz.map { VozAlta.nombre(de: $0) } ?? ""
            }
            self.actual = self.trozo(en: pagina, dentro: dentro)
            ReproductorVoz.sesionDeEscuchar()
            self.leyendo = true
            self.enPausa = false
            self.decir()
        }
    }

    func pausar() {
        guard leyendo else { return }
        altavoz.pausar()
        aMedias = true
        leyendo = false
        enPausa = true
    }

    func seguir() {
        guard enPausa else { return }
        enPausa = false
        leyendo = true
        if aMedias {
            aMedias = false
            altavoz.seguir()
        } else {
            decir()
        }
    }

    /// Para del todo y apunta donde se quedo.
    func parar() {
        let estaba = vivo
        callar()
        leyendo = false
        enPausa = false
        vistaPDF?.highlightedSelections = nil
        if estaba, actual < trozos.count { apuntar(trozos[actual]) }
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
    }

    /// La velocidad siguiente (1×, 1,25×...): sigue desde el trozo que sonaba.
    func otraVelocidad() {
        velocidad = VozAlta.siguienteVelocidad(velocidad)
        VelocidadGuardada.guardar(velocidad, clave: VelocidadGuardada.claveLeer)
        if leyendo { decir() } else { callar() }
    }

    func siguiente() { saltar(1) }
    func anterior() { saltar(-1) }

    private func saltar(_ d: Int) {
        guard !trozos.isEmpty else { return }
        actual = max(0, min(actual + d, trozos.count - 1))
        if leyendo { decir() } else { callar() }
    }

    /// **Seguir leyendo desde otro sitio** (se puso ahi el marcador verde).
    func irA(pagina: Int, dentro: Double) {
        guard vivo, !trozos.isEmpty else { return }
        actual = trozo(en: pagina, dentro: dentro)
        if leyendo { decir() } else { callar() }
    }

    /// El trozo por el que se empieza: el que pasa por esa altura o el
    /// siguiente.
    private func trozo(en pagina: Int, dentro: Double) -> Int {
        let deLaHoja = trozos.indices.filter { trozos[$0].pagina == pagina }
        if dentro > 0.001, !deLaHoja.isEmpty, let p = vistaPDF?.document?.page(at: pagina) {
            let b = p.bounds(for: .cropBox)
            if let i = deLaHoja.first(where: { i in
                guard b.height > 0, let s = p.selection(for: trozos[i].rango)?.bounds(for: p) else { return false }
                return Double((b.maxY - s.minY) / b.height) > dentro + 0.005
            }) { return i }
            return trozos.firstIndex { $0.pagina > pagina } ?? deLaHoja[0]
        }
        return trozos.firstIndex { $0.pagina >= pagina } ?? 0
    }

    private func callar() {
        vuelta += 1
        aMedias = false
        altavoz.callar()
    }

    private func decir() {
        guard actual < trozos.count else {
            acabar()
            return
        }
        callar()
        let t = trozos[actual], esta = vuelta
        resaltar(t, palabra: nil)
        altavoz.hablar(t.texto, voz: voz, tasa: VozAlta.tasaDeApple(velocidad),
                       alDecir: { [weak self] r in
                           guard let self, self.vuelta == esta else { return }
                           self.resaltar(t, palabra: NSRange(location: t.rango.location + r.location, length: r.length))
                       },
                       alAcabar: { [weak self] in
                           guard let self, self.vuelta == esta, self.leyendo else { return }
                           self.actual += 1
                           self.decir()
                       })
        if actual + 1 < trozos.count { altavoz.preparar(trozos[actual + 1].texto, voz: voz) }
    }

    /// Lo que suena, en amarillo, y la palabra, mas fuerte. (No como texto
    /// elegido: sacaba la barrita de marcar.)
    private func resaltar(_ t: Trozo, palabra: NSRange?) {
        guard let v = vistaPDF, let p = v.document?.page(at: t.pagina), let sel = p.selection(for: t.rango) else { return }
        sel.color = UIColor.systemYellow.withAlphaComponent(0.35)
        var todas = [sel]
        if let palabra, let s = p.selection(for: palabra) {
            s.color = UIColor.systemOrange.withAlphaComponent(0.6)
            todas.append(s)
        }
        v.highlightedSelections = todas
        // Solo se mueve la vista si lo que suena no se ve.
        let caja = v.convert((todas.last ?? sel).bounds(for: p), from: p)
        if !v.bounds.insetBy(dx: 0, dy: 60).intersects(caja) { v.go(to: todas.last ?? sel) }
    }

    private func apuntar(_ t: Trozo) {
        guard let p = vistaPDF?.document?.page(at: t.pagina), let sel = p.selection(for: t.rango) else {
            alParar?(t.pagina, 0)
            return
        }
        let b = p.bounds(for: .cropBox), s = sel.bounds(for: p)
        let altura = b.height > 0 ? Double(min(max((b.maxY - s.maxY) / b.height, 0), 1)) : 0
        alParar?(t.pagina, altura)
    }

    private func acabar() {
        leyendo = false
        enPausa = false
        vistaPDF?.highlightedSelections = nil
        actual = 0
    }
}
