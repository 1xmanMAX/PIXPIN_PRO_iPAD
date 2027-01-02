// **El puntero del agente** (el usuario, 2-ene-2027: «como un compañero que te
// ayuda a estudiar… con su mouse señala: esta de acá, esta»): una flecha con su
// nombre que va por la pantalla mientras habla y marca aquello de lo que habla:
// lo resalta con un rotulador, lo enmarca, lo rodea, lo subraya, le traza una
// linea o una flecha, lo numera… Es temporal: al callar se va, y no toca el
// documento (para dejarlo marcado estan `marcar_en_imagen` y
// `anotar_documento`).
//
// Lo que señala lo dice el nucleo (`SenalDelAgente`), ya centrado en lo que hay
// dibujado y girado si va en diagonal; o es un texto que se busca aqui.
//
// **Va sujeto a lo que señala**: en un PDF, a su hoja; en un plano, un lienzo o
// un modelo 3D, a ese punto del dibujo (`SujetaMarcas`); en lo demas, a lo que se
// desplaza. Se mueve y se agranda con ello. Y como se puede mover la vista entre
// que la IA mira y que habla, se clava con la vista de cuando miro.

import PDFKit
import PixPinCore
import SwiftUI
import UIKit

/// **Una vista con su camara** (un plano, un lienzo, un modelo): sabe que punto
/// de lo suyo hay bajo uno de la pantalla, y al reves.
@MainActor
protocol SujetaMarcas: UIView {
    /// Lo que pasa unos puntos de la vista a lo suyo, **con la camara de ahora**
    /// aunque se use despues.
    func clavador() -> @MainActor ([CGPoint]) -> [Punto3d]
    /// Donde cae ahora un punto suyo en la vista; `nil`, detras.
    func enVista(_ p: Punto3d) -> CGPoint?
    /// Mueve lo que se ve; `false`, no sabe.
    func correr(_ d: CGVector) -> Bool
}

extension SujetaMarcas {
    func correr(_ d: CGVector) -> Bool { false }

    /// En 3D: a la profundidad de lo que hay en el centro de lo marcado.
    static func clavar3D(_ v: [CGPoint], camara: Camara3d, ancho: UInt32, alto: UInt32, escala: Double,
                         elegir: (CGPoint) -> Punto3d?) -> [Punto3d] {
        let o = camaraOjo(camara: camara)
        func rayo(_ p: CGPoint) -> Punto3d { camaraRayo(camara: camara, x: Double(p.x) * escala, y: Double(p.y) * escala, ancho: ancho, alto: alto) }
        func por(_ a: Punto3d, _ b: Punto3d) -> Double { a.x * b.x + a.y * b.y + a.z * b.z }
        let frente = camaraRayo(camara: camara, x: Double(ancho) / 2, y: Double(alto) / 2, ancho: ancho, alto: alto)
        let n = CGFloat(max(v.count, 1))
        let medio = CGPoint(x: v.reduce(0) { $0 + $1.x } / n, y: v.reduce(0) { $0 + $1.y } / n)
        let hondo = elegir(medio).map { por(Punto3d(x: $0.x - o.x, y: $0.y - o.y, z: $0.z - o.z), frente) } ?? camara.dist
        return v.map { p in
            let r = rayo(p), k = hondo / max(por(r, frente), 1e-6)
            return Punto3d(x: o.x + r.x * k, y: o.y + r.y * k, z: o.z + r.z * k)
        }
    }
}

@MainActor
final class PunteroDelAgente: ObservableObject {
    static let compartido = PunteroDelAgente()

    /// A que esta sujeto: donde cae ahora, y como traerlo a la vista.
    struct Ancla {
        let donde: @MainActor () -> [CGPoint]?
        var correr: (@MainActor (CGVector) -> Void)?
    }

    struct Marca: Identifiable {
        let id: Int
        let gesto: GestoDelAgente
        let ancla: Ancla
        var numero = 0
        let desde = Date()

        /// Las que se quedan mientras explica: los pasos y lo que los une.
        var seQueda: Bool { [.numero, .linea, .flecha, .llave].contains(gesto) }
    }

    @Published private(set) var visible = false
    @Published private(set) var marcas: [Marca] = []
    /// Cambia cada vez que señala otra cosa: entonces va hacia alli.
    @Published private(set) var vuelta = 0
    @Published private(set) var nombre = "Pepe"
    private var espera: Task<Void, Never>?
    private var cola: [(SenalDelAgente, Double)] = []
    private var enCola: Task<Void, Never>?
    /// La vista de cuando la IA miro la pantalla.
    private var mirado: (@MainActor ([CGPoint]) -> Ancla)?

    func ponerNombre(_ n: String) { if nombre != n { nombre = n } }

    /// La IA mira la pantalla ahora: lo que señale luego es de esta vista.
    func alMirar() { mirado = Self.clavadorDeAhora() }

    /// Señala `s` ya.
    func mostrar(_ s: SenalDelAgente) {
        espera?.cancel()
        guard s.gesto != .nada else { return vaciar() }
        if let t = s.texto {
            espera = Task { [weak self] in
                guard let a = await Self.buscar(t), let self, !Task.isCancelled else { return }
                self.poner(a, s.gesto)
            }
        } else {
            poner(ancla(de: s), s.gesto)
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
            return vaciar()
        }
        guard enCola == nil else { return }
        espera = Task { [weak self] in
            try? await Task.sleep(for: .seconds(s))
            if !Task.isCancelled { self?.vaciar() }
        }
    }

    private func vaciar() {
        if visible { visible = false }
        if !marcas.isEmpty { marcas = [] }
    }

    private func poner(_ a: Ancla, _ g: GestoDelAgente) {
        vuelta += 1
        marcas = Self.con(Marca(id: vuelta, gesto: g, ancla: a), en: marcas)
        visible = true
        ponerALaVista(a)
    }

    /// Las marcas con una mas: los numeros y las lineas se acumulan (los ultimos
    /// seis); lo demas deja el sitio a lo nuevo.
    static func con(_ m: Marca, en antes: [Marca]) -> [Marca] {
        var v = Array(antes.filter(\.seQueda).suffix(5)), m = m
        if m.gesto == .numero { m.numero = (antes.map(\.numero).max() ?? 0) + 1 }
        v.append(m)
        return v
    }

    /// Si no se ve, o lo tapan las barras, se va a ello.
    private func ponerALaVista(_ a: Ancla) {
        guard let correr = a.correr else { return }
        // Tras ir a otra hoja, PDFKit tarda un momento en colocarla.
        DispatchQueue.main.async {
            MainActor.assumeIsolated {
                guard let p = a.donde(), let m = ArribaUIKit.ventana()?.bounds.size else { return }
                let libre = CGRect(x: 8, y: 90, width: m.width - 16, height: m.height * (CharlaALaVista.compartida.si ? 0.52 : 0.7))
                let d = Self.loQueFalta(GeometriaDeMarca.caja(p), libre)
                if d != .zero { correr(d) }
            }
        }
    }

    /// Cuanto hay que mover el contenido para que `r` se vea en `libre`.
    static func loQueFalta(_ r: CGRect, _ libre: CGRect) -> CGVector {
        var d = CGVector.zero
        if r.maxY > libre.maxY || r.minY < libre.minY { d.dy = r.height > libre.height ? libre.minY - r.minY : libre.midY - r.midY }
        if r.maxX > libre.maxX || r.minX < libre.minX { d.dx = r.width > libre.width ? libre.minX - r.minX : libre.midX - r.midX }
        return d
    }

    // MARK: Sujetarlo

    private func ancla(de s: SenalDelAgente) -> Ancla {
        if let h = s.hoja, let pdf = ManejarLaApp.elPdf(), ManejarLaApp.documento() == h.documento, let p = pdf.document?.page(at: Int(h.pagina)) {
            let hoja = pdf.convert(p.bounds(for: pdf.displayBox), from: p)
            return Self.enHoja(p, pdf, s.enHoja.map { pdf.convert(CGPoint(x: hoja.minX + hoja.width * $0.x, y: hoja.minY + hoja.height * $0.y), to: p) })
        }
        let m = ArribaUIKit.ventana()?.bounds.size ?? .zero
        return (mirado ?? Self.clavadorDeAhora())(s.enPantalla.map { CGPoint(x: m.width * $0.x, y: m.height * $0.y) })
    }

    private static func enHoja(_ p: PDFPage, _ pdf: PDFView, _ puntos: [CGPoint]) -> Ancla {
        if !pdf.visiblePages.contains(p) { pdf.go(to: p) }
        return Ancla(donde: { [weak pdf, weak p] in
            guard let pdf, let p, pdf.window != nil, p.document === pdf.document else { return nil }
            return puntos.map { pdf.convert(pdf.convert($0, from: p), to: nil) }
        }, correr: { [weak pdf] d in
            if let s = pdf.flatMap({ ManejarLaApp.desplazador(de: $0) }) { desplazar(s, d) }
        })
    }

    private static func esquinas(_ r: CGRect) -> [CGPoint] {
        [CGPoint(x: r.minX, y: r.minY), CGPoint(x: r.maxX, y: r.minY), CGPoint(x: r.maxX, y: r.maxY), CGPoint(x: r.minX, y: r.maxY)]
    }

    private static func desplazar(_ s: UIScrollView, _ d: CGVector) {
        let m = s.adjustedContentInset
        var o = CGPoint(x: s.contentOffset.x - d.dx, y: s.contentOffset.y - d.dy)
        o.y = min(max(o.y, -m.top), max(-m.top, s.contentSize.height + m.bottom - s.bounds.height))
        o.x = min(max(o.x, -m.left), max(-m.left, s.contentSize.width + m.right - s.bounds.width))
        if o != s.contentOffset { s.setContentOffset(o, animated: true) }
    }

    /// **Como se clava un punto de la pantalla**, con la vista de ahora: en la
    /// camara de delante, en lo que se desplaza o, sin nada que se mueva, quieto.
    private static func clavadorDeAhora() -> @MainActor ([CGPoint]) -> Ancla {
        if let v = ManejarLaApp.sujeto() {
            let clavar = v.clavador()
            return { [weak v] puntos in
                let suyos = v.map { v in clavar(puntos.map { v.convert($0, from: nil) }) } ?? []
                return Ancla(donde: { [weak v] in
                    guard let v, v.window != nil else { return nil }
                    let p = suyos.compactMap { v.enVista($0) }
                    return p.count == suyos.count && !p.isEmpty ? p.map { v.convert($0, to: nil) } : nil
                }, correr: { [weak v] d in _ = v?.correr(d) })
            }
        }
        // Cada lista con lo que llevaba corrido y su aumento.
        let listas = ManejarLaApp.listas().map { s in (s: Debil(s), o: s.contentOffset, z: max(s.zoomScale, 1e-4)) }
        return { puntos in
            let c = GeometriaDeMarca.caja(puntos)
            guard let l = listas.first(where: { l in
                l.s.v.map { s in s.window != nil && s.convert(s.bounds, to: nil).contains(CGPoint(x: c.midX, y: c.midY)) } ?? false
            }), let s = l.s.v else { return Ancla(donde: { puntos }) }
            // Del contenido, al aumento 1.
            let suyos = puntos.map { q -> CGPoint in
                let p = s.convert(q, from: nil)
                return CGPoint(x: (p.x - s.contentOffset.x + l.o.x) / l.z, y: (p.y - s.contentOffset.y + l.o.y) / l.z)
            }
            return Ancla(donde: { [weak s] in
                guard let s, s.window != nil else { return nil }
                return suyos.map { s.convert(CGPoint(x: $0.x * s.zoomScale, y: $0.y * s.zoomScale), to: nil) }
            }, correr: { [weak s] d in if let s { desplazar(s, d) } })
        }
    }

    /// **Donde pone `t`**: en la hoja que se ve, en otra del documento o, si no
    /// hay letras que buscar (un escaneado, una foto, un plano), leyendo la
    /// pantalla.
    private static func buscar(_ t: String) async -> Ancla? {
        let pdf = ManejarLaApp.elPdf()
        if let pdf, let doc = pdf.document {
            let como: NSString.CompareOptions = [.caseInsensitive, .diacriticInsensitive]
            for p in [pdf.currentPage].compactMap({ $0 }) + pdf.visiblePages {
                guard let todo = p.string as NSString? else { continue }
                let r = todo.range(of: t, options: como)
                if r.location != NSNotFound, let s = p.selection(for: r) { return enHoja(p, pdf, deLaHoja(s.bounds(for: p))) }
            }
            if doc.pageCount <= 400, let s = doc.findString(t, withOptions: como).first, let p = s.pages.first {
                return enHoja(p, pdf, deLaHoja(s.bounds(for: p)))
            }
        }
        guard let foto = CapturadorIPad.compartido.fotoDeLaApp(), let img = foto.cgImage else { return nil }
        let escala = foto.scale, clavar = clavadorDeAhora()
        let palabras = await Task.detached(priority: .userInitiated) { ManosDelAsistente.palabras(img) }.value
        guard let r = BuscarEnLoLeido.sitio(de: t, en: palabras) else { return nil }
        let en = CGRect(x: r.minX / escala, y: r.minY / escala, width: r.width / escala, height: r.height / escala)
        if let pdf, let p = pdf.page(for: pdf.convert(CGPoint(x: en.midX, y: en.midY), from: nil), nearest: false) {
            return enHoja(p, pdf, esquinas(en).map { pdf.convert(pdf.convert($0, from: nil), to: p) })
        }
        return clavar(esquinas(en))
    }

    /// Las esquinas de un trozo de una hoja de PDF (su y sube).
    private static func deLaHoja(_ r: CGRect) -> [CGPoint] {
        [CGPoint(x: r.minX, y: r.maxY), CGPoint(x: r.maxX, y: r.maxY), CGPoint(x: r.maxX, y: r.minY), CGPoint(x: r.minX, y: r.minY)]
    }
}

/// Una vista sin retenerla.
private struct Debil<V: UIView> {
    weak var v: V?
    init(_ v: V) { self.v = v }
}

/// **La forma de cada marca** sobre lo señalado: sus cuatro esquinas (girado o
/// no), dos puntas de una linea, o un punto.
struct GeometriaDeMarca {
    let centro: CGPoint
    let largo: CGFloat
    let ancho: CGFloat
    let giro: CGFloat
    let puntos: [CGPoint]

    static func caja(_ p: [CGPoint]) -> CGRect {
        guard let a = p.first else { return .null }
        return p.reduce(CGRect(origin: a, size: .zero)) { $0.union(CGRect(origin: $1, size: .zero)) }
    }

    init(_ p: [CGPoint]) {
        puntos = p
        let n = CGFloat(max(p.count, 1))
        centro = CGPoint(x: p.reduce(0) { $0 + $1.x } / n, y: p.reduce(0) { $0 + $1.y } / n)
        guard p.count >= 2 else {
            largo = 0
            ancho = 0
            giro = 0
            return
        }
        func entre(_ a: CGPoint, _ b: CGPoint) -> CGFloat { hypot(b.x - a.x, b.y - a.y) }
        giro = atan2(p[1].y - p[0].y, p[1].x - p[0].x)
        largo = entre(p[0], p[1])
        ancho = p.count >= 4 ? entre(p[1], p[2]) : 0
    }

    /// De lo suyo (el centro en el cero, a lo largo de x) a la pantalla.
    private var aPantalla: CGAffineTransform { CGAffineTransform(translationX: centro.x, y: centro.y).rotated(by: giro) }

    /// Con aire igual por todos los lados; lo pequeño no se queda en un punto.
    private func rect(_ x: CGFloat, _ y: CGFloat) -> CGRect {
        let w = max(largo + 2 * x, 24), h = max(ancho + 2 * y, 16)
        return CGRect(x: -w / 2, y: -h / 2, width: w, height: h)
    }

    /// Lo que se traza; `t`, cuanto va dibujado (0 a 1).
    func trazo(_ g: GestoDelAgente, _ t: CGFloat) -> Path {
        var p = Path()
        switch g {
        case .caja, .foco:
            let r = rect(8, 7)
            p.addRoundedRect(in: r, cornerSize: CGSize(width: min(9, r.height / 2), height: min(9, r.height / 2)), style: .continuous)
        case .circulo:
            // Que lo de dentro no toque el borde en las esquinas.
            let r = rect(largo * 0.16 + 10, ancho * 0.16 + 9)
            p.addEllipse(in: r)
        case .resalta:
            let r = rect(5, 3)
            p.addRoundedRect(in: CGRect(x: r.minX, y: r.minY, width: r.width * t, height: r.height), cornerSize: CGSize(width: 4, height: 4))
            return p.applying(aPantalla)
        case .subraya:
            let r = rect(2, 4)
            p.move(to: CGPoint(x: r.minX, y: r.maxY))
            p.addLine(to: CGPoint(x: r.maxX, y: r.maxY))
        case .llave:
            let r = rect(8, 4), x = r.maxX, m = min(10, r.height / 4)
            p.move(to: CGPoint(x: x, y: r.minY))
            p.addQuadCurve(to: CGPoint(x: x + m, y: r.minY + m), control: CGPoint(x: x + m, y: r.minY))
            p.addLine(to: CGPoint(x: x + m, y: -m))
            p.addQuadCurve(to: CGPoint(x: x + 2 * m, y: 0), control: CGPoint(x: x + m, y: 0))
            p.addQuadCurve(to: CGPoint(x: x + m, y: m), control: CGPoint(x: x + m, y: 0))
            p.addLine(to: CGPoint(x: x + m, y: r.maxY - m))
            p.addQuadCurve(to: CGPoint(x: x, y: r.maxY), control: CGPoint(x: x + m, y: r.maxY))
        case .linea, .flecha:
            guard let a = puntos.first, let b = puntos.last, puntos.count >= 2 else { return p }
            p.move(to: a)
            p.addLine(to: CGPoint(x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t))
            if g == .flecha, t >= 1 {
                for s in [2.6, -2.6] as [CGFloat] {
                    p.move(to: b)
                    p.addLine(to: CGPoint(x: b.x + cos(giro + s) * 15, y: b.y + sin(giro + s) * 15))
                }
            }
            return p
        case .punto, .numero, .nada: return p
        }
        return (t < 1 && g != .foco ? p.trimmedPath(from: 0, to: t) : p).applying(aPantalla)
    }

    /// Donde se para la punta del puntero: al borde, sin tapar lo señalado, y sin
    /// salirse de la pantalla.
    func punta(_ g: GestoDelAgente, en t: CGSize) -> CGPoint {
        var q = centro
        switch g {
        case .linea, .flecha: q = puntos.last ?? centro
        case .punto, .numero, .nada: break
        default: q = CGPoint(x: rect(8, 7).maxX - 3, y: rect(8, 7).maxY - 1).applying(aPantalla)
        }
        return CGPoint(x: min(max(q.x, 8), t.width - 26), y: min(max(q.y, 50), t.height - 60))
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

/// **Lo que se ve**: las marcas, la flecha y el nombre.
struct PunteroEnPantalla: View {
    @ObservedObject private var p = PunteroDelAgente.compartido
    @Environment(\.accessibilityReduceMotion) private var quieto
    static let color = Color(red: 0.90, green: 0.28, blue: 0.12)

    var body: some View {
        GeometryReader { g in
            // Cada fotograma: lo de debajo se puede estar moviendo.
            TimelineView(.animation(minimumInterval: 1.0 / 60, paused: !p.visible)) { tl in
                ZStack(alignment: .topLeading) {
                    ForEach(p.marcas) { m in
                        if let v = m.ancla.donde() {
                            MarcaDelPuntero(m: m, g: GeometriaDeMarca(v), pantalla: g.size,
                                            t: quieto ? 1 : min(1, max(0, CGFloat(tl.date.timeIntervalSince(m.desde) / 0.45))))
                        }
                    }
                    if let m = p.marcas.last, let v = m.ancla.donde() {
                        puntero(GeometriaDeMarca(v).punta(m.gesto, en: g.size), en: g.size)
                    }
                }
                .frame(width: g.size.width, height: g.size.height, alignment: .topLeading)
            }
        }
        .ignoresSafeArea()
        .animation(.easeOut(duration: 0.25), value: p.visible)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }

    private func puntero(_ q: CGPoint, en t: CGSize) -> some View {
        // Cerca del borde derecho, el nombre va a la izquierda.
        let aLaIzquierda = q.x > t.width - 120
        return ZStack(alignment: .topLeading) {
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
        .animation(quieto ? nil : .spring(duration: 0.5, bounce: 0.1), value: p.vuelta)
    }
}

/// Una marca, dibujandose.
private struct MarcaDelPuntero: View {
    let m: PunteroDelAgente.Marca
    let g: GeometriaDeMarca
    let pantalla: CGSize
    let t: CGFloat

    private var color: Color { PunteroEnPantalla.color }

    var body: some View {
        let forma = g.trazo(m.gesto, t)
        switch m.gesto {
        case .resalta:
            // Un rotulador: semitransparente, para leer lo de debajo.
            forma.fill(Color(red: 1, green: 0.83, blue: 0.1).opacity(0.42))
        case .caja:
            forma.fill(color.opacity(0.07 * t))
            forma.stroke(color, style: StrokeStyle(lineWidth: 2.5, lineCap: .round, lineJoin: .round))
        case .foco:
            Path { p in
                p.addRect(CGRect(origin: .zero, size: pantalla))
                p.addPath(forma)
            }
            .fill(Color.black.opacity(0.5 * t), style: FillStyle(eoFill: true))
        case .linea:
            forma.stroke(color.opacity(0.75), style: StrokeStyle(lineWidth: 5, lineCap: .round))
        case .circulo, .subraya, .flecha, .llave:
            forma.stroke(color, style: StrokeStyle(lineWidth: 3, lineCap: .round, lineJoin: .round))
        case .numero:
            Text("\(m.numero)")
                .font(.system(size: 15, weight: .bold)).foregroundStyle(.white)
                .frame(width: 27, height: 27)
                .background(color, in: Circle())
                .overlay { Circle().strokeBorder(.white, lineWidth: 2) }
                .scaleEffect(0.4 + 0.6 * t)
                .position(g.centro)
        case .punto:
            Circle().strokeBorder(color, lineWidth: 2.5).frame(width: 26 * t, height: 26 * t).opacity(Double(1 - t)).position(g.centro)
        case .nada: EmptyView()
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
