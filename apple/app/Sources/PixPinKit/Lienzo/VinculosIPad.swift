// **Los vinculos**: dos zonas que no se ven y llevan la una a la otra, en un
// lienzo, entre las hojas de un PDF o dentro de un texto. Lo que son y como
// se guardan esta en Rust (`pindesk_motor2d::vinculo`, `vinculos.rs`).
//
// - **Poner**: con la herramienta «Vínculo», se arrastra una zona o se toca
//   un elemento (una foto, una figura, un texto), y luego el destino. Entre
//   uno y otro se puede mover el papel o pasar de hoja.
// - **Modalidad**: de ida, o de ida y vuelta, en la barrita de abajo.
// - **Cambiar o quitar**: con la herramienta, tocar una zona ya puesta.
// - **Usar**: leyendo, un toque en la zona lleva a la otra.
//
// Solo se ven (un recuadro azul a trazos) editando, con esta herramienta o
// con la de seleccionar.

import PixPinCore
import SwiftUI
import UIKit

extension IconoLienzo {
    /// El eslabon (Tabler Icons, `link`, MIT).
    static let vinculo = IconoLienzo(vista: CGRect(x: 0, y: 0, width: 24, height: 24), trazos: [
        "M9 15l6 -6",
        "M11 6l.463 -.536a5 5 0 0 1 7.071 7.072l-.534 .464",
        "M13 18l-.397 .534a5.068 5.068 0 0 1 -7.127 0a4.972 4.972 0 0 1 0 -7.071l.524 -.463",
    ].map {
        TrazoIconoLienzo(d: $0, relleno: .nada, trazo: .actual, grosor: 1.5, redondo: true, opacidad: 1.0, parImpar: false,
              matriz: nil, mascara: nil)
    })
}

extension ZonaVinculada {
    var caja: CGRect { CGRect(x: CGFloat(x0), y: CGFloat(y0), width: CGFloat(x1 - x0), height: CGFloat(y1 - y0)) }
    /// Si tocandola se va a la otra.
    var sale: Bool { vuelta || !llegada }
    var nombre: String { "\(par)-\(llegada ? "b" : "a")" }
    var nombreDeLaOtra: String { "\(par)-\(llegada ? "a" : "b")" }

    /// Su pareja en `todas`.
    func pareja(en todas: [ZonaVinculada]) -> ZonaVinculada? {
        todas.first { $0.par == par && $0.llegada != llegada }
    }
}

/// **Lo que se esta vinculando.** Uno por visor.
@MainActor
final class ModeloVinculos: ObservableObject {
    struct Extremo {
        let editor: EditorLienzo
        let hoja: Int
        let zona: ZonaNueva
    }

    /// De ida y vuelta (se recuerda).
    @Published private(set) var vuelta = UserDefaults.standard.bool(forKey: ModeloVinculos.clave)
    /// La primera zona, a la espera de la segunda.
    @Published private(set) var primera: Extremo?
    /// La zona ya puesta que se toco.
    @Published private(set) var elegida: ZonaVinculada?
    /// Adonde se acaba de llegar: se ve un momento.
    private(set) var destello: ZonaVinculada?

    /// Todas las zonas del documento, con su hoja.
    var todas: () -> [ZonaVinculada] = { [] }
    /// La tinta de una hoja (abriendola si hace falta).
    var editor: (Int) -> EditorLienzo? = { _ in nil }
    /// Cambio la tinta de esas hojas: a guardar y a pintar.
    var alCambiar: ([Int]) -> Void = { _ in }
    var repintar: () -> Void = {}
    /// Lleva la vista a una zona.
    var irA: (ZonaVinculada) -> Void = { _ in }

    private static let clave = "pindesk-vinculo-de-vuelta"

    /// **Lo que marco la herramienta** en la hoja `hoja`: la primera zona, la
    /// segunda, o una ya puesta.
    func marcar(_ p: PeticionLienzo, en ed: EditorLienzo, hoja: Int) {
        guard case let .vinculo(x0, y0, x1, y1, elemento, puesto) = p else { return }
        if primera == nil, let puesto {
            let suyas = todas().filter { $0.par == puesto }
            elegida = suyas.first { Int($0.hoja) == hoja && $0.caja.contains(CGPoint(x: CGFloat(x0 + x1) / 2, y: CGFloat(y0 + y1) / 2)) }
                ?? suyas.first { Int($0.hoja) == hoja } ?? suyas.first
            repintar()
            return
        }
        elegida = nil
        let zona = ZonaNueva(llegada: primera != nil, x0: x0, y0: y0, x1: x1, y1: y1, elemento: elemento)
        guard let a = primera else {
            primera = Extremo(editor: ed, hoja: hoja, zona: zona)
            UISelectionFeedbackGenerator().selectionChanged()
            repintar()
            return
        }
        primera = nil
        let par = vinculoNuevo()
        var bien: Bool
        if a.hoja == hoja {
            bien = ed.ponerVinculo(par: par, vuelta: vuelta, zonas: [a.zona, zona])
        } else {
            // La primera hoja pudo soltarse de la memoria: la de ahora.
            let suya = editor(a.hoja) ?? a.editor
            bien = suya.ponerVinculo(par: par, vuelta: vuelta, zonas: [a.zona])
            if bien, !ed.ponerVinculo(par: par, vuelta: vuelta, zonas: [zona]) {
                _ = suya.quitarVinculo(par: par)
                bien = false
            }
        }
        UINotificationFeedbackGenerator().notificationOccurred(bien ? .success : .error)
        alCambiar(Array(Set([a.hoja, hoja])))
    }

    /// Se deja la herramienta o se cancela.
    func soltar() {
        guard primera != nil || elegida != nil else { return }
        primera = nil
        elegida = nil
        repintar()
    }

    func poner(vuelta v: Bool) {
        if let z = elegida {
            cambiar(z.par) { $0.vinculoDeVuelta(par: z.par, vuelta: v) }
        } else {
            vuelta = v
            UserDefaults.standard.set(v, forKey: Self.clave)
        }
    }

    func darLaVuelta() {
        guard let z = elegida else { return }
        cambiar(z.par) { $0.vinculoAlReves(par: z.par) }
    }

    func quitar() {
        guard let z = elegida else { return }
        elegida = nil
        cambiar(z.par) { $0.quitarVinculo(par: z.par) }
    }

    /// A la otra zona del vinculo elegido.
    func verLaOtra() {
        guard let z = elegida, let otra = z.pareja(en: todas()) else { return }
        elegida = otra
        seguir(hasta: otra)
    }

    /// **Un toque leyendo**: a la otra. `false` si ya no esta.
    @discardableResult
    func seguir(_ z: ZonaVinculada) -> Bool {
        guard z.sale, let otra = z.pareja(en: todas()) else { return false }
        UISelectionFeedbackGenerator().selectionChanged()
        seguir(hasta: otra)
        return true
    }

    private func seguir(hasta z: ZonaVinculada) {
        irA(z)
        destello = z
        repintar()
        Task { @MainActor [weak self] in
            try? await Task.sleep(for: .milliseconds(1100))
            guard let self, self.destello == z else { return }
            self.destello = nil
            self.repintar()
        }
    }

    private func cambiar(_ par: String, _ como: (EditorLienzo) -> Bool) {
        let hojas = Set(todas().filter { $0.par == par }.map { Int($0.hoja) })
        var tocadas: [Int] = []
        for h in hojas { if let ed = editor(h), como(ed) { tocadas.append(h) } }
        if let z = elegida {
            let quedan = todas().filter { $0.par == par }
            elegida = quedan.first { $0.hoja == z.hoja && $0.caja == z.caja } ?? quedan.first
        }
        alCambiar(tocadas)
    }

    // MARK: Pintar

    /// Con que herramientas se ven las zonas.
    static func seVen(con herramienta: String) -> Bool { herramienta == "vinculo" || herramienta == "seleccion" }

    /// **Las zonas de la hoja `hoja`**, en las unidades de la tinta. `u`: lo
    /// que mide ahi un punto de la pantalla.
    func pintar(_ zonas: [ZonaVinculada], hoja: Int, herramienta: String?, en ctx: CGContext, u: CGFloat) {
        if let herramienta, Self.seVen(con: herramienta) {
            for z in zonas {
                recuadro(z.caja, simbolo: z.vuelta ? "arrow.left.arrow.right" : z.llegada ? "smallcircle.filled.circle" : "arrow.right",
                         fuerte: z.par == elegida?.par, en: ctx, u: u)
            }
            if let a = primera, a.hoja == hoja {
                let z = a.zona
                recuadro(CGRect(x: CGFloat(z.x0), y: CGFloat(z.y0), width: CGFloat(z.x1 - z.x0), height: CGFloat(z.y1 - z.y0)),
                         simbolo: "1.circle", fuerte: true, en: ctx, u: u)
            }
        }
        if let d = destello, Int(d.hoja) == hoja {
            ctx.setFillColor(UIColor.systemYellow.withAlphaComponent(0.38).cgColor)
            ctx.addPath(CGPath(roundedRect: d.caja, cornerWidth: min(6 * u, d.caja.width / 2), cornerHeight: min(6 * u, d.caja.height / 2),
                               transform: nil))
            ctx.fillPath()
        }
    }

    private func recuadro(_ r: CGRect, simbolo: String, fuerte: Bool, en ctx: CGContext, u: CGFloat) {
        let azul = UIColor.systemBlue
        ctx.saveGState()
        ctx.setFillColor(azul.withAlphaComponent(fuerte ? 0.18 : 0.07).cgColor)
        ctx.fill(r)
        ctx.setStrokeColor(azul.cgColor)
        ctx.setLineWidth((fuerte ? 2 : 1.2) * u)
        ctx.setLineDash(phase: 0, lengths: [5 * u, 3 * u])
        ctx.stroke(r)
        ctx.restoreGState()
        let d = 18 * u
        let c = CGRect(x: r.maxX - d / 2, y: r.minY - d / 2, width: d, height: d)
        ctx.setFillColor(azul.cgColor)
        ctx.fillEllipse(in: c)
        let letra = UIImage.SymbolConfiguration(pointSize: 9, weight: .bold)
        guard let i = UIImage(systemName: simbolo, withConfiguration: letra)?.withTintColor(.white, renderingMode: .alwaysOriginal) else { return }
        let t = CGSize(width: i.size.width * u, height: i.size.height * u)
        UIGraphicsPushContext(ctx)
        i.draw(in: CGRect(x: c.midX - t.width / 2, y: c.midY - t.height / 2, width: t.width, height: t.height))
        UIGraphicsPopContext()
    }
}

/// Las cuentas de llegar a una zona de un lienzo.
enum CuentasDeVinculo {
    /// El aumento con que se ve la zona: el de ahora, si cabe y no queda
    /// como una mota (menos de un cuarto de la vista).
    static func zoom(caja: CGRect, vista: CGSize, ahora: CGFloat, entre: ClosedRange<CGFloat>) -> CGFloat {
        let cabe = min(vista.width / (caja.width * 1.15), vista.height / (caja.height * 1.15))
        let mota = min(vista.width / (caja.width * 4), vista.height / (caja.height * 4))
        return min(max(min(max(ahora, mota), cabe), entre.lowerBound), entre.upperBound)
    }
}

/// **La barrita de los vinculos**, mientras se tiene su herramienta: que toca
/// hacer y de que modalidad es; con uno elegido, lo suyo.
struct BarraDeVinculos: View {
    @ObservedObject var vinculos: ModeloVinculos

    private var que: String {
        if vinculos.elegida != nil { return "Vínculo" }
        return vinculos.primera == nil ? "Arrastra una zona o toca un elemento" : "Ahora marca adónde lleva"
    }

    var body: some View {
        VStack(spacing: 8) {
            Text(que).font(.footnote).foregroundStyle(.secondary).lineLimit(1).minimumScaleFactor(0.8)
            HStack(spacing: 4) {
                modo(false, "arrow.right", "Ida")
                modo(true, "arrow.left.arrow.right", "Ida y vuelta")
                if let z = vinculos.elegida {
                    boton("arrow.forward.to.line", "Ver la otra zona") { vinculos.verLaOtra() }
                    if !z.vuelta { boton("arrow.triangle.2.circlepath", "Cambiar el sentido") { vinculos.darLaVuelta() } }
                    boton("trash", "Quitar el vínculo", color: Paleta.v2.rojo) { vinculos.quitar() }
                } else if vinculos.primera != nil {
                    boton("xmark", "Cancelar") { vinculos.soltar() }
                }
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 9)
        .cristal(RoundedRectangle(cornerRadius: 22))
        .fixedSize()
        .animation(.easeOut(duration: 0.15), value: vinculos.primera == nil)
        .onDisappear { vinculos.soltar() }
    }

    private func modo(_ v: Bool, _ simbolo: String, _ nombre: String) -> some View {
        let puesto = (vinculos.elegida?.vuelta ?? vinculos.vuelta) == v
        return Button { vinculos.poner(vuelta: v) } label: {
            Label(nombre, systemImage: simbolo)
                .font(.system(size: 14, weight: .medium))
                .foregroundStyle(puesto ? Color.white : Color.primary)
                .padding(.horizontal, 11)
                .frame(height: 34)
                .background(puesto ? Paleta.v2.acento : Color.primary.opacity(0.07), in: Capsule())
                .contentShape(Capsule())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(puesto ? .isSelected : [])
    }

    private func boton(_ simbolo: String, _ nombre: String, color: Color = .primary, _ hacer: @escaping () -> Void) -> some View {
        Button(action: hacer) {
            Image(systemName: simbolo).font(.system(size: 15, weight: .medium)).foregroundStyle(color)
                .frame(width: 36, height: 34).contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(nombre)
    }
}

/// La barrita, solo con la herramienta puesta (en la barra de la tinta de un
/// documento o en la del lienzo).
struct BarraDeVinculosSiToca: View {
    @ObservedObject var modelo: ModeloEditorLienzo
    let vinculos: ModeloVinculos

    var body: some View {
        if modelo.herramienta == "vinculo" { BarraDeVinculos(vinculos: vinculos) }
    }
}

/// **Los vinculos de un PDF que se escribe**: cada zona, un enlace a la hoja
/// y al sitio de la otra. Un mismo vinculo puede salir en varias hojas (el
/// lienzo entero y un marco): lleva a la de su misma hoja, o a la primera.
struct EnlacesDelPdf {
    /// Por hoja: cada zona y donde cae, en puntos, con la Y hacia abajo.
    let hojas: [[(zona: ZonaVinculada, caja: CGRect)]]

    /// El nombre del destino de cada enlace de la hoja `i`.
    func destino(de z: ZonaVinculada, hoja i: Int) -> String? {
        let esta: (Int) -> Bool = { h in hojas[h].contains { $0.zona.nombre == z.nombreDeLaOtra } }
        guard z.sale, let h = esta(i) ? i : hojas.indices.first(where: esta) else { return nil }
        return "\(z.nombreDeLaOtra)-\(h)"
    }

    /// Los pone en la pagina recien empezada, de `alto` puntos, antes de
    /// tocar la matriz del contexto. `girado`: el contexto ya viene con la Y
    /// hacia abajo (el de `UIGraphicsPDFRenderer`).
    func poner(en ctx: CGContext, hoja i: Int, alto: CGFloat, girado: Bool = false) {
        guard hojas.indices.contains(i), !hojas[i].isEmpty else { return }
        // Los enlaces van en las medidas de la pagina, no en las del contexto.
        ctx.saveGState()
        defer { ctx.restoreGState() }
        if girado { ctx.concatenate(ctx.ctm.inverted()) }
        for (z, r) in hojas[i] {
            ctx.addDestination("\(z.nombre)-\(i)" as CFString, at: CGPoint(x: max(0, r.minX), y: min(alto, alto - r.minY + 24)))
            if let d = destino(de: z, hoja: i) {
                ctx.setDestination(d as CFString, for: CGRect(x: r.minX, y: alto - r.maxY, width: r.width, height: r.height))
            }
        }
    }

    /// Las zonas que caen en `caja` (en unidades del dibujo), puestas en una
    /// pagina que empieza en su esquina a `k` puntos por unidad.
    static func deLaHoja(_ zonas: [ZonaVinculada], caja: CGRect, k: CGFloat = 1) -> [(zona: ZonaVinculada, caja: CGRect)] {
        zonas.compactMap { z in
            let r = z.caja.intersection(caja)
            guard !r.isNull, r.width > 0, r.height > 0 else { return nil }
            return (z, CGRect(x: (r.minX - caja.minX) * k, y: (r.minY - caja.minY) * k, width: r.width * k, height: r.height * k))
        }
    }
}
