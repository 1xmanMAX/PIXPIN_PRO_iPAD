// **El puntero del agente** (el usuario, 2-ene-2027: «como un compañero que te
// ayuda a estudiar… con su mouse señala: esta de acá, esta»): una flecha con su
// nombre que va por la pantalla mientras habla y enmarca, rodea, resalta o
// subraya aquello de lo que habla. Es temporal: al callar se va, y no toca el
// documento (para dejarlo marcado estan `marcar_en_imagen` y
// `anotar_documento`).
//
// Lo que señala lo dice el nucleo (`SenalDelAgente`): un trozo de la pantalla
// que miro, o un texto que se busca aqui. En un PDF se agarra a su hoja, asi que
// sigue en su sitio aunque se desplace; si no se ve, se va a el.

import PDFKit
import PixPinCore
import SwiftUI
import UIKit

@MainActor
final class PunteroDelAgente: ObservableObject {
    static let compartido = PunteroDelAgente()

    /// A que esta agarrado.
    private enum Ancla {
        case hoja(PDFPage, CGRect)
        case pantalla(CGRect)
    }

    @Published private(set) var visible = false
    @Published private(set) var gesto = GestoDelAgente.punto
    /// Cambia cada vez que señala otra cosa: entonces va hacia alli.
    @Published private(set) var vuelta = 0
    @Published private(set) var nombre = "Pepe"
    private var ancla: Ancla?
    private var espera: Task<Void, Never>?
    private var cola: [(SenalDelAgente, Double)] = []
    private var enCola: Task<Void, Never>?

    func ponerNombre(_ n: String) { if nombre != n { nombre = n } }

    /// Señala `s` ya.
    func mostrar(_ s: SenalDelAgente) {
        espera?.cancel()
        guard s.gesto != .nada else { visible = false; return }
        gesto = s.gesto
        if let t = s.texto {
            espera = Task { [weak self] in
                guard let a = await Self.buscar(t), let self, !Task.isCancelled else { return }
                self.poner(a)
            }
        } else {
            poner(Self.ancla(de: s))
        }
    }

    /// Sin voz: cada cosa se queda un rato, el de leer lo suyo.
    func encolar(_ s: SenalDelAgente, segundos: Double) {
        cola.append((s, segundos))
        guard enCola == nil else { return }
        enCola = Task { [weak self] in
            while let self, !self.cola.isEmpty, !Task.isCancelled {
                let (s, n) = self.cola.removeFirst()
                self.mostrar(s)
                try? await Task.sleep(for: .seconds(n))
            }
            guard !Task.isCancelled else { return }
            self?.enCola = nil
            self?.quitar(tras: 3)
        }
    }

    /// Se va, ahora o en un rato (si no señala otra cosa).
    func quitar(tras s: Double = 0) {
        espera?.cancel()
        guard s > 0 else {
            enCola?.cancel()
            (enCola, cola) = (nil, [])
            if visible { visible = false }
            return
        }
        guard enCola == nil else { return }
        espera = Task { [weak self] in
            try? await Task.sleep(for: .seconds(s))
            if !Task.isCancelled { self?.visible = false }
        }
    }

    private func poner(_ a: Ancla) {
        ancla = a
        vuelta += 1
        visible = true
        ponerALaVista()
    }

    /// Donde esta ahora lo que señala, en la pantalla.
    func sitio() -> CGRect? {
        switch ancla {
        case let .hoja(p, r):
            guard let pdf = ManejarLaApp.elPdf(), p.document === pdf.document else { return nil }
            return pdf.convert(pdf.convert(r, from: p), to: nil)
        case let .pantalla(r): return r
        case nil: return nil
        }
    }

    /// Si no se ve, o lo tapan las barras, se va a el.
    private func ponerALaVista() {
        guard case let .hoja(p, _) = ancla, let pdf = ManejarLaApp.elPdf(), let v = pdf.window else { return }
        if !pdf.visiblePages.contains(p) { pdf.go(to: p) }
        // Tras ir a otra hoja, PDFKit tarda un momento en colocarla.
        DispatchQueue.main.async {
            MainActor.assumeIsolated {
                guard let r = self.sitio(), let s = ManejarLaApp.desplazador(de: pdf) else { return }
                let libre = CGRect(x: 0, y: 90, width: v.bounds.width, height: v.bounds.height * (CharlaALaVista.compartida.si ? 0.52 : 0.7))
                var o = s.contentOffset
                if r.maxY > libre.maxY || r.minY < libre.minY { o.y += r.height > libre.height ? r.minY - libre.minY : r.midY - libre.midY }
                if r.minX < 0 || r.maxX > libre.maxX { o.x += r.width > libre.width ? r.minX - 8 : r.midX - libre.midX }
                let m = s.adjustedContentInset
                o.y = min(max(o.y, -m.top), max(-m.top, s.contentSize.height + m.bottom - s.bounds.height))
                o.x = min(max(o.x, -m.left), max(-m.left, s.contentSize.width + m.right - s.bounds.width))
                if o != s.contentOffset { s.setContentOffset(o, animated: true) }
            }
        }
    }

    private static func ancla(de s: SenalDelAgente) -> Ancla {
        if let h = s.hoja, let pdf = ManejarLaApp.elPdf(), ManejarLaApp.documento() == h.documento,
           let p = pdf.document?.page(at: Int(h.pagina)) {
            let hoja = pdf.convert(p.bounds(for: pdf.displayBox), from: p)
            let r = CGRect(x: hoja.minX + hoja.width * s.enHoja.x, y: hoja.minY + hoja.height * s.enHoja.y,
                           width: hoja.width * s.enHoja.ancho, height: hoja.height * s.enHoja.alto)
            return .hoja(p, pdf.convert(r, to: p))
        }
        let m = ArribaUIKit.ventana()?.bounds.size ?? .zero
        return .pantalla(CGRect(x: m.width * s.enPantalla.x, y: m.height * s.enPantalla.y,
                                width: m.width * s.enPantalla.ancho, height: m.height * s.enPantalla.alto))
    }

    /// **Donde pone `t`**: en la hoja que se ve, en otra del documento o, si no
    /// hay letras que buscar (un escaneado, una foto), leyendo la pantalla.
    private static func buscar(_ t: String) async -> Ancla? {
        let pdf = ManejarLaApp.elPdf()
        if let pdf, let doc = pdf.document {
            let como: NSString.CompareOptions = [.caseInsensitive, .diacriticInsensitive]
            for p in [pdf.currentPage].compactMap({ $0 }) + pdf.visiblePages {
                guard let todo = p.string as NSString? else { continue }
                let r = todo.range(of: t, options: como)
                if r.location != NSNotFound, let s = p.selection(for: r) { return .hoja(p, s.bounds(for: p)) }
            }
            if doc.pageCount <= 400, let s = doc.findString(t, withOptions: como).first, let p = s.pages.first { return .hoja(p, s.bounds(for: p)) }
        }
        guard let foto = CapturadorIPad.compartido.fotoDeLaApp(), let img = foto.cgImage else { return nil }
        let escala = foto.scale
        let palabras = await Task.detached(priority: .userInitiated) { ManosDelAsistente.palabras(img) }.value
        guard let r = BuscarEnLoLeido.sitio(de: t, en: palabras) else { return nil }
        let en = CGRect(x: r.minX / escala, y: r.minY / escala, width: r.width / escala, height: r.height / escala)
        // En una hoja escaneada, agarrado a ella.
        if let pdf, let p = pdf.page(for: pdf.convert(CGPoint(x: en.midX, y: en.midY), from: nil), nearest: false) {
            return .hoja(p, pdf.convert(pdf.convert(en, from: nil), to: p))
        }
        return .pantalla(en)
    }
}

/// Encuentra unas palabras seguidas entre las que se leen en una imagen.
enum BuscarEnLoLeido {
    private static func llano(_ t: String) -> String {
        t.folding(options: [.diacriticInsensitive, .caseInsensitive], locale: nil).filter { $0.isLetter || $0.isNumber }
    }

    static func sitio(de t: String, en palabras: [PalabraLeida]) -> CGRect? {
        let busca = t.split(whereSeparator: \.isWhitespace).map { llano(String($0)) }.filter { !$0.isEmpty }
        let leidas = palabras.map { ($0, llano($0.texto)) }.filter { !$0.1.isEmpty }
        guard !busca.isEmpty, leidas.count >= busca.count else { return nil }
        func caja(_ v: ArraySlice<(PalabraLeida, String)>) -> CGRect {
            v.map { CGRect(x: CGFloat($0.0.x), y: CGFloat($0.0.y), width: CGFloat($0.0.ancho), height: CGFloat($0.0.alto)) }.reduce(.null) { $0.union($1) }
        }
        // El sitio donde mas coinciden: el OCR se come alguna letra.
        var mejor: (n: Int, i: Int)?
        for i in 0 ... leidas.count - busca.count {
            let n = zip(busca, leidas[i...]).filter { a, b in a == b.1 || (a.count > 3 && b.1.contains(a)) }.count
            if n > (mejor?.n ?? 0) { mejor = (n, i) }
        }
        guard let m = mejor, Double(m.n) >= Double(busca.count) * 0.6 else { return nil }
        return caja(leidas[m.i ..< m.i + busca.count])
    }
}

/// **Lo que se ve**: la marca, la flecha y el nombre.
struct PunteroEnPantalla: View {
    @ObservedObject private var p = PunteroDelAgente.compartido
    @Environment(\.accessibilityReduceMotion) private var quieto
    static let color = Color(red: 0.90, green: 0.28, blue: 0.12)

    var body: some View {
        GeometryReader { g in
            // Cada fotograma: lo de debajo se puede estar moviendo.
            TimelineView(.animation(minimumInterval: 1.0 / 30, paused: !p.visible)) { _ in
                if p.visible, let r = p.sitio() {
                    dibujo(r, en: g.size).transition(.opacity)
                }
            }
        }
        .ignoresSafeArea()
        .animation(quieto ? nil : .spring(duration: 0.55, bounce: 0.12), value: p.vuelta)
        .animation(.easeOut(duration: 0.25), value: p.visible)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }

    /// Lo marcado, con aire; lo pequeño no se queda en un punto.
    static func marco(_ r: CGRect, _ g: GestoDelAgente) -> CGRect {
        let aire: CGFloat = g == .circulo ? 12 : g == .resalta || g == .subraya ? 3 : 7
        let m = r.insetBy(dx: -aire, dy: -aire)
        return m.insetBy(dx: min(0, (m.width - 26) / 2), dy: min(0, (m.height - 20) / 2))
    }

    /// La punta: abajo a la derecha de lo marcado, sin taparlo ni salirse.
    static func punta(_ r: CGRect, _ g: GestoDelAgente, en t: CGSize) -> CGPoint {
        let m = g == .punto ? r : marco(r, g)
        let q = g == .punto ? CGPoint(x: m.midX, y: m.midY) : CGPoint(x: m.maxX - 4, y: m.maxY - 2)
        return CGPoint(x: min(max(q.x, 8), t.width - 26), y: min(max(q.y, 50), t.height - 60))
    }

    private func dibujo(_ r: CGRect, en t: CGSize) -> some View {
        let m = Self.marco(r, p.gesto), q = Self.punta(r, p.gesto, en: t)
        return ZStack(alignment: .topLeading) {
            marca.frame(width: m.width, height: m.height).offset(x: m.minX, y: m.minY)
            // Cerca del borde derecho, el nombre va a la izquierda.
            let aLaIzquierda = q.x > t.width - 120
            Text(p.nombre)
                .font(.system(size: 13, weight: .semibold)).foregroundStyle(.white).lineLimit(1)
                .padding(.horizontal, 9).padding(.vertical, 4)
                .background(Self.color, in: Capsule())
                .fixedSize()
                .frame(width: 180, alignment: aLaIzquierda ? .trailing : .leading)
                .offset(x: aLaIzquierda ? q.x - 180 : q.x + 15, y: q.y + 19)
            FlechaDelPuntero()
                .fill(Self.color)
                .overlay { FlechaDelPuntero().stroke(.white, style: StrokeStyle(lineWidth: 2, lineJoin: .round)) }
                .frame(width: 19, height: 24)
                .offset(x: q.x, y: q.y)
        }
        .shadow(color: .black.opacity(0.22), radius: 5, y: 2)
    }

    @ViewBuilder private var marca: some View {
        switch p.gesto {
        case .caja:
            RoundedRectangle(cornerRadius: 9, style: .continuous).fill(Self.color.opacity(0.07))
                .overlay { RoundedRectangle(cornerRadius: 9, style: .continuous).strokeBorder(Self.color, lineWidth: 2.5) }
        case .circulo: Ellipse().strokeBorder(Self.color, lineWidth: 2.5)
        case .resalta: RoundedRectangle(cornerRadius: 4).fill(Color.yellow.opacity(0.38))
        case .subraya: VStack { Spacer(minLength: 0); Capsule().fill(Self.color).frame(height: 3) }
        case .punto, .nada: Color.clear
        }
    }
}

/// La flecha de un raton.
private struct FlechaDelPuntero: Shape {
    func path(in r: CGRect) -> Path {
        func q(_ x: CGFloat, _ y: CGFloat) -> CGPoint { CGPoint(x: r.minX + r.width * x, y: r.minY + r.height * y) }
        var p = Path()
        p.addLines([q(0, 0), q(0, 0.82), q(0.27, 0.62), q(0.46, 1), q(0.66, 0.92), q(0.48, 0.55), q(0.86, 0.55)])
        p.closeSubpath()
        return p
    }
}
