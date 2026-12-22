// **La barrita de marcar texto** de los lectores del iPad y el iPhone
// (Windows a5b3c24 y a4fd8c8; en el Mac, `BarritaMarcar.swift`): leyendo (no
// con el lapiz), al elegir texto sale la barra de los pines: copiar, los
// cinco colores, resaltar, ondulada, subrayar, tachar, tapar y quitar.
//
// Donde va y que botones lleva lo dice el nucleo (`disponerBarritaDeMarcar`,
// `pindesk_ui::barra_marcar`); los colores son los de `marcas_texto`
// (`coloresDeMarcar`). Cada marca es dibujo normal de la tinta de la hoja o
// del documento con el grupo `marca-texto-<ms>` (`EditorLienzo.marcarTexto`):
// el mismo formato y sitio que Windows, Android y el Mac, asi que viaja.
//
// Aqui solo se pinta, con el aspecto de los visores del iPad: una pastilla
// de cristal (`Cristal.swift`) que sigue al modo claro u oscuro. En el iPad
// flota encima de lo elegido, donde la pone el nucleo; en el iPhone (ancho
// compacto) la barrita entera no cabe (mide ~390 puntos), asi que va abajo,
// como las barras de Android, en dos filas: copiar y los colores, y las
// marcas con quitar.
//
// Lo usan el lector de PDF y Office (`LectorPDFIPad.swift`) y la lectura
// seguida de Word y libros (`VisorReflujoIPad.swift`).

import PDFKit
import PixPinCore
import SwiftUI
import UIKit

// MARK: - Lo puro (se prueba solo, `MarcarTextoTests`)

enum CuentasMarcar {
    /// Las marcas, en el orden de la barrita (`Marca::nombre`).
    static let marcas = ["resaltar", "ondulada", "subrayar", "tachar", "tapar", "rodear"]

    /// La caja del nucleo de un rectangulo (Y hacia abajo).
    static func caja(_ r: CGRect) -> CajaDeMarca {
        let s = r.standardized
        return CajaDeMarca(x0: Float(s.minX), y0: Float(s.minY), x1: Float(s.maxX), y1: Float(s.maxY))
    }

    /// El rectangulo de una caja del nucleo.
    static func rect(_ c: CajaDeMarca) -> CGRect {
        CGRect(x: CGFloat(min(c.x0, c.x1)), y: CGFloat(min(c.y0, c.y1)),
               width: CGFloat(abs(c.x1 - c.x0)), height: CGFloat(abs(c.y1 - c.y0)))
    }

    /// Lo que abarcan unas cajas, o nada.
    static func abarca(_ cajas: [CGRect]) -> CGRect? {
        let r = cajas.reduce(CGRect.null) { $0.union($1) }
        return r.isNull ? nil : r
    }

    /// Lo que se ve de `r` dentro de una vista de `tam` (desde arriba a la
    /// izquierda), o nada si cae fuera.
    static func visible(_ r: CGRect, en tam: CGSize) -> CGRect? {
        let dentro = r.intersection(CGRect(origin: .zero, size: tam))
        guard !dentro.isNull, dentro.width > 0 || dentro.height > 0 else { return nil }
        return dentro
    }

    /// **La barrita en el iPhone**: dos filas, los cinco colores y copiar
    /// arriba; las marcas y quitar abajo (el mismo orden del pin).
    static func filasCompactas(_ botones: [BotonDeMarcar]) -> [[BotonDeMarcar]] {
        let arriba = botones.filter { $0.que == "copiar" || $0.que == "color" }
        let abajo = botones.filter { $0.que != "copiar" && $0.que != "color" }
        return [arriba, abajo].filter { !$0.isEmpty }
    }

    /// Si una letra cuenta para la palabra (doble toque, tocar y mantener).
    private static func deLetra(_ t: NSString, _ i: Int) -> Bool {
        guard i >= 0, i < t.length, let u = Unicode.Scalar(t.character(at: i)) else { return false }
        return CharacterSet.alphanumerics.contains(u)
    }

    /// **La palabra de una letra** (en UTF-16): de donde a donde va. Fuera
    /// de una palabra, nada (rango vacio en la letra).
    static func palabra(en texto: String, letra: Int) -> NSRange {
        let t = texto as NSString
        let l = min(max(letra, 0), t.length)
        var a = l, b = l
        while deLetra(t, a - 1) { a -= 1 }
        while deLetra(t, b) { b += 1 }
        return NSRange(location: a, length: b - a)
    }

    /// **Lo elegido entre dos sitios** de una lista de trozos de texto
    /// (`largos[k]` letras UTF-16 en el trozo `k`; `conTexto[k]` si se puede
    /// elegir): un rango por trozo, de la primera letra a la ultima. Los
    /// sitios son (trozo, letra) y pueden venir al reves.
    static func rangos(desde a: (Int, Int), hasta b: (Int, Int), largos: [Int],
                       conTexto: [Bool]) -> [(Int, NSRange)] {
        let (p, q) = (a.0, a.1) <= (b.0, b.1) ? (a, b) : (b, a)
        guard (p.0, p.1) < (q.0, q.1), p.0 >= 0, p.0 < largos.count else { return [] }
        var v: [(Int, NSRange)] = []
        for k in p.0...min(q.0, largos.count - 1) {
            guard k < conTexto.count ? conTexto[k] : true else { continue }
            let largo = largos[k]
            let i = k == p.0 ? min(p.1, largo) : 0
            let f = k == q.0 ? min(q.1, largo) : largo
            if f > i { v.append((k, NSRange(location: i, length: f - i))) }
        }
        return v
    }

    /// Arrastrando desde una palabra (tocar y mantener): si el dedo se va
    /// antes de ella, se elige hasta su final; despues, desde su principio;
    /// dentro, la palabra.
    static func estirar<T: Comparable>(palabra: (T, T), hasta l: T) -> (T, T) {
        if l < palabra.0 { return (palabra.1, l) }
        if l > palabra.1 { return (palabra.0, l) }
        return palabra
    }
}

// MARK: - El modelo

/// Lo de marcar de un lector: el color elegido y la barrita de ahora.
@MainActor
final class ModeloMarcar: ObservableObject {
    /// El color elegido (`coloresDeMarcar`), el amarillo al empezar.
    @Published var color: UInt8 = colorInicialDeMarcar()
    /// La barrita dispuesta (en puntos desde arriba a la izquierda de la
    /// vista del documento), o nada si no se ve.
    @Published private(set) var barrita: BarritaDeMarcar?
    /// La marca elegida con un toque encima (su grupo `marca-texto-<ms>`):
    /// otra marca la cambia y el circulo tachado la quita.
    var deMarca: String?
    /// Lo que hace cada boton (`que` del nucleo: `copiar`, `color`, `quitar`
    /// o el nombre de la marca).
    var pulsar: ((BotonDeMarcar) -> Void)?

    var visible: Bool { barrita != nil }

    /// **Pone la barrita** junto a `zona` (lo elegido, en puntos de la vista
    /// del documento desde arriba a la izquierda) en una vista de `tam`.
    /// `arriba`: lo que tapa la pastilla de arriba (alli no se pone). Sin
    /// zona, o si no se ve, se esconde.
    func poner(zona: CGRect?, en tam: CGSize, arriba: CGFloat = 0) {
        guard let z = zona, tam.width > 0, tam.height > arriba,
              let dentro = CuentasMarcar.visible(z, en: tam) else { return quitar() }
        var r = disponerBarritaDeMarcar(
            eleccion: CuentasMarcar.caja(dentro.offsetBy(dx: 0, dy: -arriba)),
            ancho: Float(tam.width), alto: Float(tam.height - arriba), escala: 1)
        r.y += Float(arriba)
        for i in r.botones.indices { r.botones[i].y += Float(arriba) }
        if barrita != r { barrita = r }
    }

    func quitar() {
        if barrita != nil { barrita = nil }
    }
}

/// Los cinco colores de las marcas, ya hechos (los de `marcas_texto`).
enum ColoresDeMarcar {
    static let todos: [Color] = coloresDeMarcar().map { hex in
        Color(hex: UInt32(hex.dropFirst(), radix: 16) ?? 0xF5C218)
    }

    static func color(_ k: UInt8) -> Color {
        guard !todos.isEmpty else { return .yellow }
        return todos[min(Int(k), todos.count - 1)]
    }
}

// MARK: - La vista

/// **La barrita**, encima de la vista del documento (un `overlay` de su
/// mismo tamano). En el iPad flota donde la pone el nucleo; en el iPhone va
/// abajo (`BarritaMarcarAbajo`), y aqui no se pinta nada.
struct BarritaMarcarIPad: View {
    @ObservedObject var modelo: ModeloMarcar
    @Environment(\.horizontalSizeClass) private var clase

    var body: some View {
        if clase != .compact, let b = modelo.barrita {
            ZStack(alignment: .topLeading) {
                Color.clear
                    .frame(width: CGFloat(b.ancho), height: CGFloat(b.alto))
                    .cristal(RoundedRectangle(cornerRadius: 14, style: .continuous))
                // La raya entre copiar y los colores y la que separa las dos
                // filas (Windows 2e59ed5c, Mac ceabe1d), donde las pone el nucleo.
                ForEach([b.raya, b.division], id: \.x0) { r in
                    Rectangle()
                        .fill(Color.primary.opacity(0.2))
                        .frame(width: CGFloat(max(r.x1 - r.x0, 1)), height: CGFloat(max(r.y1 - r.y0, 1)))
                        .offset(x: CGFloat(r.x0 - b.x), y: CGFloat(r.y0 - b.y))
                }
                ForEach(Array(b.botones.enumerated()), id: \.offset) { _, boton in
                    BotonDeMarcarIPad(boton: boton, modelo: modelo)
                        .frame(width: CGFloat(boton.ancho), height: CGFloat(boton.alto))
                        .offset(x: CGFloat(boton.x - b.x), y: CGFloat(boton.y - b.y))
                }
            }
            .frame(width: CGFloat(b.ancho), height: CGFloat(b.alto), alignment: .topLeading)
            .offset(x: CGFloat(b.x), y: CGFloat(b.y))
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            .transition(.opacity)
        }
    }
}

/// **La barrita en el iPhone**: abajo, en dos filas de cristal (va en la
/// columna de abajo del lector, encima de los mandos).
struct BarritaMarcarAbajo: View {
    @ObservedObject var modelo: ModeloMarcar

    var body: some View {
        if let b = modelo.barrita {
            VStack(spacing: 2) {
                ForEach(Array(CuentasMarcar.filasCompactas(b.botones).enumerated()), id: \.offset) { _, fila in
                    HStack(spacing: 2) {
                        ForEach(Array(fila.enumerated()), id: \.offset) { _, boton in
                            BotonDeMarcarIPad(boton: boton, modelo: modelo)
                                .frame(width: boton.que == "color" ? 34 : 42, height: 40)
                        }
                    }
                }
            }
            .padding(.horizontal, 8)
            .padding(.vertical, 4)
            .cristal(RoundedRectangle(cornerRadius: 22, style: .continuous))
            .frame(maxWidth: 340)
            .transition(.move(edge: .bottom).combined(with: .opacity))
        }
    }
}

/// Un boton de la barrita, con su nombre de `main.ftl` para VoiceOver y el
/// globo del puntero.
private struct BotonDeMarcarIPad: View {
    let boton: BotonDeMarcar
    @ObservedObject var modelo: ModeloMarcar

    private var nombre: String {
        boton.clave.isEmpty ? "Color \(Int(boton.color) + 1)" : Lengua.t(boton.clave)
    }

    var body: some View {
        Button {
            modelo.pulsar?(boton)
        } label: {
            IconoDeMarcar(que: boton.que, color: boton.color, elegido: modelo.color)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .hoverEffect(.highlight)
        .help(nombre)
        .accessibilityLabel(nombre)
        .accessibilityAddTraits(boton.que == "color" && boton.color == modelo.color ? .isSelected : [])
    }
}

/// **El dibujito de un boton** (`pindesk_pin::barra_marcas::pintar_icono`):
/// una «A» con la marca puesta, del color elegido. La tinta es la del modo
/// (`.primary`), sobre el cristal.
struct IconoDeMarcar: View {
    let que: String
    let color: UInt8
    let elegido: UInt8

    var body: some View {
        switch que {
        case "copiar":
            Image(systemName: "doc.on.doc")
                .font(.system(size: 16))
                .foregroundStyle(Color.primary)
        case "color":
            ZStack {
                if color == elegido {
                    Circle().stroke(Color.primary, lineWidth: 1.6).frame(width: 18, height: 18)
                }
                Circle().fill(ColoresDeMarcar.color(color)).frame(width: 12, height: 12)
            }
        default:
            Canvas { ctx, tam in
                IconoDeMarcar.pintar(&ctx, tam, que: que, color: ColoresDeMarcar.color(elegido))
            }
        }
    }

    private static func pintar(_ ctx: inout GraphicsContext, _ tam: CGSize, que: String, color c: Color) {
        let tinta = Color.primary
        let cx = tam.width / 2, cy = tam.height / 2
        let (x0, x1) = (cx - 9, cx + 9)
        let abajo = cy + 10
        func letra(_ ctx: inout GraphicsContext) {
            ctx.draw(Text("A").font(.system(size: 16)).foregroundStyle(tinta), at: CGPoint(x: cx, y: cy - 1))
        }
        func raya(_ ctx: inout GraphicsContext, _ a: CGPoint, _ b: CGPoint, _ grosor: CGFloat) {
            var p = Path()
            p.move(to: a)
            p.addLine(to: b)
            ctx.stroke(p, with: .color(c), style: StrokeStyle(lineWidth: grosor, lineCap: .round))
        }
        switch que {
        case "resaltar":
            ctx.fill(Path(roundedRect: CGRect(x: x0 - 1, y: cy - 10, width: x1 - x0 + 2, height: 20), cornerRadius: 3),
                     with: .color(c.opacity(0.55)))
            letra(&ctx)
        case "ondulada":
            letra(&ctx)
            // Una ola cada cuatro pasos, como `marcas_texto::onda`.
            var p = Path()
            let paso: CGFloat = 1.2, amplitud: CGFloat = 1.6
            var x = x0
            var k = 0
            p.move(to: CGPoint(x: x0, y: abajo))
            while x < x1 {
                k += 1
                x = min(x0 + CGFloat(k) * paso, x1)
                p.addLine(to: CGPoint(x: x, y: abajo + amplitud * sin(CGFloat(k) / 4 * 2 * .pi)))
            }
            ctx.stroke(p, with: .color(c), lineWidth: 1.6)
        case "subrayar":
            letra(&ctx)
            raya(&ctx, CGPoint(x: x0, y: abajo), CGPoint(x: x1, y: abajo), 1.8)
        case "tachar":
            letra(&ctx)
            raya(&ctx, CGPoint(x: x0, y: cy + 1), CGPoint(x: x1, y: cy + 1), 2)
        case "rodear":
            // Un ovalo a mano alrededor (Windows 0.25.21, como Android y el Mac).
            letra(&ctx)
            ctx.stroke(Path(ellipseIn: CGRect(x: x0 - 2, y: cy - 10, width: x1 - x0 + 4, height: 20)),
                       with: .color(c), lineWidth: 1.6)
        case "tapar":
            letra(&ctx)
            ctx.fill(Path(roundedRect: CGRect(x: x0, y: cy, width: x1 - x0, height: 9), cornerRadius: 2), with: .color(c))
        default:
            // Quitar la marca: un circulo tachado.
            let radio: CGFloat = 8
            ctx.fill(Path(ellipseIn: CGRect(x: cx - radio, y: cy - radio, width: 2 * radio, height: 2 * radio)),
                     with: .color(tinta.opacity(0.25)))
            let k = radio * 0.55
            var p = Path()
            p.move(to: CGPoint(x: cx - k, y: cy + k))
            p.addLine(to: CGPoint(x: cx + k, y: cy - k))
            ctx.stroke(p, with: .color(tinta), lineWidth: 1.8)
        }
    }
}

// MARK: - Los toques

/// **Un toque leyendo sobre una marca** (la elige entera) o, con algo
/// elegido, fuera (lo suelta). Solo empieza si `debeEmpezar` lo dice, asi
/// que los demas toques siguen siendo del documento.
final class ToqueEnMarca: NSObject, UIGestureRecognizerDelegate {
    private let toque = UITapGestureRecognizer()
    var debeEmpezar: ((CGPoint) -> Bool)?
    var alTocar: ((CGPoint) -> Void)?

    override init() {
        super.init()
        toque.addTarget(self, action: #selector(tocado(_:)))
        toque.cancelsTouchesInView = false
        toque.delaysTouchesEnded = false
        toque.delegate = self
    }

    func poner(en vista: UIView) {
        vista.addGestureRecognizer(toque)
    }

    @objc private func tocado(_ g: UITapGestureRecognizer) {
        guard g.state == .ended, let v = g.view else { return }
        alTocar?(g.location(in: v))
    }

    func gestureRecognizerShouldBegin(_ g: UIGestureRecognizer) -> Bool {
        guard let v = g.view else { return false }
        return debeEmpezar?(g.location(in: v)) ?? false
    }

    func gestureRecognizer(_ g: UIGestureRecognizer,
                           shouldRecognizeSimultaneouslyWith otro: UIGestureRecognizer) -> Bool {
        true
    }
}

/// **Elegir texto con el dedo** donde no hay un texto del sistema (la
/// lectura seguida): tocar y mantener elige la palabra y, sin levantar,
/// arrastrar alarga lo elegido; el doble toque elige la palabra. Con el
/// raton, igual (pulsar y mantener, doble clic). El lapiz no: anota.
final class ElegirTextoConToques: NSObject, UIGestureRecognizerDelegate {
    private let mantener = UILongPressGestureRecognizer()
    private let doble = UITapGestureRecognizer()
    /// Si el toque cae en algo que se puede elegir.
    var debeEmpezar: ((UIGestureRecognizer) -> Bool)?
    /// Tocar y mantener: empieza (`.began`), se mueve (`.changed`) y acaba.
    var alMantener: ((UIGestureRecognizer) -> Void)?
    var alDobleToque: ((UIGestureRecognizer) -> Void)?

    override init() {
        super.init()
        let tipos = [UITouch.TouchType.direct, .indirectPointer].map { NSNumber(value: $0.rawValue) }
        mantener.addTarget(self, action: #selector(mantenido(_:)))
        mantener.minimumPressDuration = 0.3
        mantener.allowedTouchTypes = tipos
        mantener.delegate = self
        doble.addTarget(self, action: #selector(dobleTocado(_:)))
        doble.numberOfTapsRequired = 2
        doble.allowedTouchTypes = tipos
        doble.delegate = self
    }

    func poner(en vista: UIView) {
        vista.addGestureRecognizer(mantener)
        vista.addGestureRecognizer(doble)
    }

    @objc private func mantenido(_ g: UILongPressGestureRecognizer) {
        alMantener?(g)
    }

    @objc private func dobleTocado(_ g: UITapGestureRecognizer) {
        guard g.state == .ended else { return }
        alDobleToque?(g)
    }

    func gestureRecognizerShouldBegin(_ g: UIGestureRecognizer) -> Bool {
        debeEmpezar?(g) ?? false
    }

    func gestureRecognizer(_ g: UIGestureRecognizer,
                           shouldRecognizeSimultaneouslyWith otro: UIGestureRecognizer) -> Bool {
        // Mientras se elige, la vista no se desplaza; el toque que ensena la
        // pastilla, si.
        otro is UITapGestureRecognizer
    }
}

/// **El `PDFView` del lector**: leyendo con la barrita a la vista, el menu
/// de edicion del sistema (Copiar, Buscar, Compartir...) no sale encima de
/// ella: la barrita ya copia. Con `sinMenu` a `false`, como siempre.
final class PDFViewLectorIPad: PDFView {
    var sinMenu: (() -> Bool)?

    /// **A pantalla completa** (el iPhone): la vista llega hasta arriba del
    /// todo, por detras de la pastilla y del reloj, y las hojas empiezan
    /// `pastilla` puntos por debajo de el. Al leer pasan por ahi y no queda
    /// una banda vacia. `nil`: la vista ya esta colocada donde toca (iPad).
    var pastilla: CGFloat? {
        didSet { if pastilla != oldValue { setNeedsLayout() } }
    }

    /// Lo que tapan arriba el reloj y la pastilla.
    var tapado: CGFloat {
        guard let pastilla else { return 0 }
        return pastilla + MargenDelReloj.arriba(de: self)
    }

    /// Volver a un sitio tal cual, sin bajarlo de la pastilla.
    func volver(a destino: PDFDestination) { super.go(to: destino) }

    var hojas: UIScrollView? { Self.desplazador(en: self) }

    private static func desplazador(en v: UIView) -> UIScrollView? {
        for s in v.subviews {
            if let d = s as? UIScrollView ?? desplazador(en: s) { return d }
        }
        return nil
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        ponerElHueco()
    }

    /// **La primera hoja empieza debajo de la pastilla**: al colocarse (o al
    /// cambiar de ancho), PDFKit la deja a veces arriba del todo, detras de
    /// ella. Se mira unas cuantas veces, si nadie la ha movido.
    func empezarArriba(_ veces: Int = 4) {
        ponerElHueco()
        guard let d = hojas, !d.isTracking, !d.isDragging, !d.isDecelerating, !d.isZooming else { return }
        let arriba = tapado
        // Mas abajo del principio, es que se esta leyendo por otro sitio.
        guard d.contentOffset.y <= 1 else { return }
        if d.contentOffset.y > 0.5 - arriba { d.contentOffset.y = -arriba }
        guard veces > 1 else { return }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.35) { [weak self] in
            MainActor.assumeIsolated { self?.empezarArriba(veces - 1) }
        }
    }

    private func ponerElHueco() {
        guard pastilla != nil, let d = hojas else { return }
        d.contentInsetAdjustmentBehavior = .never
        let arriba = tapado, abajo = window?.safeAreaInsets.bottom ?? 0
        guard d.contentInset.top != arriba || d.contentInset.bottom != abajo else { return }
        let alPrincipio = d.contentOffset.y <= 1 - d.contentInset.top
        d.contentInset.top = arriba
        d.contentInset.bottom = abajo
        d.verticalScrollIndicatorInsets.top = arriba
        if alPrincipio { d.contentOffset.y = -arriba }
    }

    override func go(to rect: CGRect, on page: PDFPage) {
        super.go(to: rect, on: page)
        destapar(CGPoint(x: rect.minX, y: rect.maxY), en: page)
    }

    override func go(to page: PDFPage) {
        super.go(to: page)
        let b = page.bounds(for: displayBox)
        destapar(CGPoint(x: b.minX, y: b.maxY), en: page)
    }

    override func go(to destination: PDFDestination) {
        super.go(to: destination)
        guard let p = destination.page else { return }
        let b = p.bounds(for: displayBox)
        let y = destination.point.y
        // Sin alto escrito (`kPDFDestinationUnspecifiedValue`), la hoja.
        destapar(CGPoint(x: b.minX, y: y >= b.minY && y <= b.maxY ? y : b.maxY), en: p)
    }

    /// Lo que quedo arriba del todo, detras de la pastilla, baja a la vista.
    private func destapar(_ punto: CGPoint, en hoja: PDFPage) {
        let arriba = tapado
        guard arriba > 0, let d = hojas else { return }
        let y = convert(punto, from: hoja).y
        guard y > -4, y < arriba else { return }
        d.contentOffset.y = max(d.contentOffset.y - (arriba - y), -d.contentInset.top)
    }

    override func canPerformAction(_ action: Selector, withSender sender: Any?) -> Bool {
        if sinMenu?() == true { return false }
        return super.canPerformAction(action, withSender: sender)
    }

    override func buildMenu(with builder: UIMenuBuilder) {
        super.buildMenu(with: builder)
        guard sinMenu?() == true else { return }
        for m: UIMenu.Identifier in [.standardEdit, .lookup, .share, .learn, .replace] {
            builder.remove(menu: m)
        }
    }
}
