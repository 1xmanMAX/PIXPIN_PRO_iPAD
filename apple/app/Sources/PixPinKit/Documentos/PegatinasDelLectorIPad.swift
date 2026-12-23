// **El comentario avanzado en el lector de PDF** (Windows `comentarios.rs`,
// solo leyendo desde 1fc94a38; Mac c134e44): la pegatina que se pega en un
// punto de una hoja y que es un minichat. Cuatro tipos (urgente, prioridad
// alta, media y nota). Solo se ponen, abren y mueven **leyendo**: con el
// lapiz o los marcos, la tinta manda. Se guardan con el nucleo
// (`pegatinas_del_documento` y compania) en el mismo fichero que Windows,
// Android y el Mac, asi que viajan con el documento.
//
// En el iPad y el iPhone: «💬» en el riel elige el tipo y el siguiente
// toque en la hoja la pega (mantener el dedo elige texto, asi que no se usa
// para esto); tocar una pegatina abre su minichat, arrastrarla la mueve y
// mantenerla da resolver y quitar.
//
// Se pintan en una capa dentro de la vista del documento de PDFKit (no son
// anotaciones del PDF: el PDF no se toca).

import PDFKit
import PixPinCore
import SwiftUI
import UIKit

@MainActor
final class CapaPegatinasIPad: UIView, UIGestureRecognizerDelegate, UIContextMenuInteractionDelegate {
    weak var vistaPDF: PDFView?
    /// Otro visor (el lienzo, el plano; Mac 8a26e9d): de una pegatina a esta
    /// capa y de un punto de esta capa al sitio (pagina, x, y) en sus
    /// unidades. Sin ellos, las cuentas son las del PDF.
    var ubicar: ((PegatinaMac) -> CGPoint?)?
    var situar: ((CGPoint) -> (pagina: UInt32, x: Double, y: Double)?)?
    var nucleo: Nucleo?
    /// La ruta del documento ahora.
    var ruta: (() -> String)?
    /// En un PDF de noche: el filtro de las hojas las dejaria con los colores
    /// cambiados, asi que se pintan al reves.
    var alReves = false {
        didSet { if alReves != oldValue { setNeedsDisplay() } }
    }
    private var dadasLaVuelta: [String: UIImage] = [:]
    /// Si se puede tocar (leyendo).
    var leyendo: (() -> Bool)?
    /// El tipo elegido en el riel: el siguiente toque en la hoja lo pega.
    var porPoner: String?
    /// Avisa al riel de que ya se pego (se apaga «💬»).
    var alPoner: (() -> Void)?

    private(set) var pegatinas: [PegatinaMac] = []
    private var arrastrando: (id: String, movida: Bool)?
    private var ultimaLectura: CFTimeInterval = 0
    private static let radio: CGFloat = 15

    static let tipos: [(String, String, String)] = [
        ("urgente", "🔴", "comentario-tipo-urgente"),
        ("alta", "🟠", "comentario-tipo-alta"),
        ("media", "🟡", "comentario-tipo-media"),
        ("nota", "💬", "comentario-tipo-nota"),
    ]

    init() {
        super.init(frame: .zero)
        isOpaque = false
        backgroundColor = .clear
        contentMode = .redraw
        let toque = UITapGestureRecognizer(target: self, action: #selector(alTocar(_:)))
        toque.delegate = self
        addGestureRecognizer(toque)
        let arrastre = UIPanGestureRecognizer(target: self, action: #selector(alArrastrar(_:)))
        arrastre.delegate = self
        addGestureRecognizer(arrastre)
        addInteraction(UIContextMenuInteraction(delegate: self))
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    /// Se pone dentro de la vista del documento (cambia con cada documento).
    func montar(en v: PDFView) {
        vistaPDF = v
        guard let doc = v.documentView else { return }
        if superview !== doc {
            removeFromSuperview()
            frame = doc.bounds
            autoresizingMask = [.flexibleWidth, .flexibleHeight]
            doc.addSubview(self)
        }
        recargar()
    }

    /// Relee las pegatinas del disco (al abrir y tras cada cambio).
    /// `sinPrisa`: la vuelta del reloj (como mucho cada 3 s).
    func recargar(sinPrisa: Bool = false) {
        if sinPrisa {
            let ahora = CACurrentMediaTime()
            guard ahora - ultimaLectura >= 3 else { return }
        }
        ultimaLectura = CACurrentMediaTime()
        guard let nucleo, let ruta = ruta?() else { return }
        Task { [weak self] in
            let p = await Task.detached(priority: .userInitiated) { nucleo.pegatinasDelDocumento(ruta: ruta) }.value
            guard let self, self.arrastrando == nil, p != self.pegatinas else { return }
            self.pegatinas = p
            self.setNeedsDisplay()
            MinichatPegatinaIPad.refrescar(p)
        }
    }

    // MARK: Donde esta cada una

    /// El centro de la pegatina en esta capa.
    private func centro(_ p: PegatinaMac) -> CGPoint? {
        if let ubicar { return ubicar(p) }
        guard let v = vistaPDF, let doc = v.document, Int(p.pagina) < doc.pageCount,
              let hoja = doc.page(at: Int(p.pagina)), let docView = v.documentView else { return nil }
        let caja = hoja.bounds(for: v.displayBox)
        let enHoja = CGPoint(x: caja.minX + CGFloat(p.x), y: caja.maxY - CGFloat(p.y))
        let enVista = v.convert(enHoja, from: hoja)
        let enDoc = v.convert(enVista, to: docView)
        return convert(enDoc, from: docView)
    }

    /// La hoja y el punto (puntos, y hacia abajo) bajo `punto` de esta capa.
    private func sitio(_ punto: CGPoint) -> (pagina: UInt32, x: Double, y: Double)? {
        if let situar { return situar(punto) }
        guard let v = vistaPDF, let doc = v.document, let docView = v.documentView else { return nil }
        let enVista = v.convert(convert(punto, to: docView), from: docView)
        guard let hoja = v.page(for: enVista, nearest: true) else { return nil }
        let enHoja = v.convert(enVista, to: hoja)
        let caja = hoja.bounds(for: v.displayBox)
        let n = doc.index(for: hoja)
        guard n >= 0 else { return nil }
        let x = min(max(enHoja.x - caja.minX, 0), caja.width)
        let y = min(max(caja.maxY - enHoja.y, 0), caja.height)
        return (UInt32(n), Double(x), Double(y))
    }

    private func pegatina(en punto: CGPoint) -> PegatinaMac? {
        pegatinas.last { p in
            guard let c = centro(p) else { return false }
            return hypot(c.x - punto.x, c.y - punto.y) <= Self.radio + 6
        }
    }

    // MARK: Pintar

    override func draw(_ rect: CGRect) {
        for p in pegatinas {
            guard let c = centro(p) else { continue }
            let marco = CGRect(x: c.x - Self.radio, y: c.y - Self.radio, width: 2 * Self.radio, height: 2 * Self.radio)
            guard marco.intersects(rect) else { continue }
            if alReves {
                let caja = Self.caja(p)
                dadaLaVuelta(p).draw(at: CGPoint(x: c.x + caja.minX, y: c.y + caja.minY))
            } else {
                Self.pintar(p, en: c)
            }
        }
    }

    /// Lo que ocupa con su sombra y su globo, alrededor de su centro.
    private static func caja(_ p: PegatinaMac) -> CGRect {
        CGRect(x: -radio - 6, y: -radio - 8, width: 2 * radio + 40, height: 2 * radio + 16)
    }

    private func dadaLaVuelta(_ p: PegatinaMac) -> UIImage {
        let clave = "\(NegroPuro.activo)#\(p.color)#\(p.resuelta)#\(p.emoji)#\(p.entradas.count)"
        if let i = dadasLaVuelta[clave] { return i }
        let caja = Self.caja(p)
        let f = UIGraphicsImageRendererFormat.preferred()
        f.preferredRange = .standard
        let i = UIGraphicsImageRenderer(size: caja.size, format: f).image { _ in
            Self.pintar(p, en: CGPoint(x: -caja.minX, y: -caja.minY))
        }
        let vuelta = NocheDeLasHojas.alReves(i)
        dadasLaVuelta[clave] = vuelta
        return vuelta
    }

    private static func pintar(_ p: PegatinaMac, en c: CGPoint) {
        guard let ctx = UIGraphicsGetCurrentContext() else { return }
        let r = radio
        let marco = CGRect(x: c.x - r, y: c.y - r, width: 2 * r, height: 2 * r)
        let color = UIColor(rgb: p.color).withAlphaComponent(p.resuelta ? 0.35 : 1)
        ctx.saveGState()
        ctx.setShadow(offset: CGSize(width: 0, height: 1), blur: 3, color: UIColor.black.withAlphaComponent(0.35).cgColor)
        color.setFill()
        UIBezierPath(ovalIn: marco).fill()
        ctx.restoreGState()
        UIColor.white.setStroke()
        let borde = UIBezierPath(ovalIn: marco.insetBy(dx: 1, dy: 1))
        borde.lineWidth = 1.5
        borde.stroke()
        let texto = p.resuelta ? "✓" : p.emoji
        let t = NSAttributedString(string: texto, attributes: [.font: UIFont.systemFont(ofSize: 15)])
        let s = t.size()
        t.draw(at: CGPoint(x: c.x - s.width / 2, y: c.y - s.height / 2))
        guard p.entradas.count > 1 else { return }
        let n = NSAttributedString(string: "\(p.entradas.count)", attributes: [
            .font: UIFont.boldSystemFont(ofSize: 10), .foregroundColor: UIColor.white,
        ])
        let ns = n.size()
        let globo = CGRect(x: c.x + r - 6, y: c.y - r - 4, width: max(ns.width + 6, 15), height: 15)
        UIColor.systemRed.setFill()
        UIBezierPath(roundedRect: globo, cornerRadius: 7.5).fill()
        n.draw(at: CGPoint(x: globo.midX - ns.width / 2, y: globo.midY - ns.height / 2))
    }

    // MARK: Toques (solo leyendo)

    /// La capa solo se queda los toques de sus pegatinas (o el de pegar una).
    override func point(inside punto: CGPoint, with evento: UIEvent?) -> Bool {
        guard leyendo?() ?? false else { return false }
        if porPoner != nil { return true }
        return pegatina(en: punto) != nil
    }

    @objc private func alTocar(_ g: UITapGestureRecognizer) {
        let p = g.location(in: self)
        if let tipo = porPoner {
            porPoner = nil
            alPoner?()
            if let s = sitio(p) { poner(tipo, en: s) }
            return
        }
        if let peg = pegatina(en: p) { abrir(peg.id) }
    }

    @objc private func alArrastrar(_ g: UIPanGestureRecognizer) {
        let p = g.location(in: self)
        switch g.state {
        case .began:
            guard let peg = pegatina(en: p) else { return }
            arrastrando = (peg.id, false)
        case .changed:
            guard var a = arrastrando else { return }
            a.movida = true
            arrastrando = a
            // Se ve moverse; se guarda al soltar.
            if let i = pegatinas.firstIndex(where: { $0.id == a.id }), let s = sitio(p) {
                pegatinas[i].pagina = s.pagina
                pegatinas[i].x = s.x
                pegatinas[i].y = s.y
                setNeedsDisplay()
            }
        default:
            guard let a = arrastrando else { return }
            arrastrando = nil
            guard a.movida, let peg = pegatinas.first(where: { $0.id == a.id }) else { return }
            hacer { n, r in _ = try n.moverPegatina(ruta: r, id: peg.id, pagina: peg.pagina, x: peg.x, y: peg.y) }
        }
    }

    override func gestureRecognizerShouldBegin(_ g: UIGestureRecognizer) -> Bool {
        guard leyendo?() ?? false else { return false }
        let p = g.location(in: self)
        if g is UITapGestureRecognizer { return porPoner != nil || pegatina(en: p) != nil }
        return pegatina(en: p) != nil
    }

    // MARK: Mantener una pegatina: resolver y quitar

    func contextMenuInteraction(_ i: UIContextMenuInteraction,
                                configurationForMenuAtLocation p: CGPoint) -> UIContextMenuConfiguration? {
        guard leyendo?() ?? false, let peg = pegatina(en: p) else { return nil }
        return UIContextMenuConfiguration(identifier: nil, previewProvider: nil) { [weak self] _ in
            let abrir = UIAction(title: Lengua.t("comentario-abrir"), image: UIImage(systemName: "bubble.left")) { _ in
                MainActor.assumeIsolated { self?.abrir(peg.id) }
            }
            let resolver = UIAction(title: Lengua.t(peg.resuelta ? "comentario-reabrir" : "comentario-resolver"),
                                    image: UIImage(systemName: "checkmark.circle")) { _ in
                MainActor.assumeIsolated {
                    self?.hacer { n, r in _ = try n.resolverPegatina(ruta: r, id: peg.id, si: !peg.resuelta) }
                }
            }
            let quitar = UIAction(title: Lengua.t("comentario-quitar"), image: UIImage(systemName: "trash"),
                                  attributes: .destructive) { _ in
                MainActor.assumeIsolated { self?.quitar(peg.id) }
            }
            return UIMenu(children: [abrir, resolver, quitar])
        }
    }

    // MARK: Cambios

    private func poner(_ tipo: String, en s: (pagina: UInt32, x: Double, y: Double)) {
        guard let nucleo, let ruta = ruta?() else { return }
        Task { [weak self] in
            let id = try? await Task.detached(priority: .userInitiated) {
                try nucleo.ponerPegatina(ruta: ruta, tipo: tipo, pagina: s.pagina, x: s.x, y: s.y)
            }.value
            guard let self else { return }
            let p = await Task.detached(priority: .userInitiated) { nucleo.pegatinasDelDocumento(ruta: ruta) }.value
            self.pegatinas = p
            self.setNeedsDisplay()
            if let id { self.abrir(id) }
        }
    }

    private func quitar(_ id: String) {
        MinichatPegatinaIPad.cerrar(si: id)
        hacer { n, r in _ = try n.quitarPegatina(ruta: r, id: id) }
    }

    /// Un cambio con el nucleo fuera del hilo principal, y releer.
    func hacer(_ f: @escaping @Sendable (Nucleo, String) throws -> Void) {
        guard let nucleo, let ruta = ruta?() else { return }
        Task { [weak self] in
            if let e = await Task.detached(priority: .userInitiated, operation: { () -> Error? in
                do { try f(nucleo, ruta); return nil } catch { return error }
            }).value {
                NSLog("PinDesk: pegatina: \(e)")
            }
            self?.recargar()
        }
    }

    // MARK: El minichat

    private func abrir(_ id: String) {
        guard let peg = pegatinas.first(where: { $0.id == id }) else { return }
        MinichatPegatinaIPad.abrir(peg, capa: self)
    }
}

/// El estado del minichat abierto.
@MainActor
final class EstadoMinichat: ObservableObject {
    @Published var pegatina: PegatinaMac?
    @Published var texto = ""
}

/// **El minichat de una pegatina**, en una hoja (en el iPad, mediana).
@MainActor
enum MinichatPegatinaIPad {
    private static weak var capa: CapaPegatinasIPad?
    private static var estado: EstadoMinichat?
    private static var cerrarHoja: (() -> Void)?

    static func abrir(_ p: PegatinaMac, capa c: CapaPegatinasIPad) {
        cerrarHoja?()
        let e = EstadoMinichat()
        e.pegatina = p
        estado = e
        capa = c
        let host = ArribaUIKit.presentar(estilo: .formSheet, tamano: CGSize(width: 380, height: 420)) { cerrar in
            NavigationStack {
                VistaMinichat(estado: e, enviar: { enviar() }, resolver: { resolver() })
                    .toolbar {
                        ToolbarItem(placement: .confirmationAction) { Button(Lengua.t("pin-cerrar"), action: cerrar) }
                    }
            }
        }
        if let host {
            host.sheetPresentationController?.detents = [.medium(), .large()]
            cerrarHoja = { [weak host] in host?.dismiss(animated: true) }
        }
    }

    /// Lo que llega de otro aparato, si esta abierta.
    static func refrescar(_ lista: [PegatinaMac]) {
        guard let e = estado, let id = e.pegatina?.id else { return }
        e.pegatina = lista.first { $0.id == id }
    }

    static func cerrar(si id: String) {
        guard estado?.pegatina?.id == id else { return }
        cerrarHoja?()
        cerrarHoja = nil
    }

    private static func enviar() {
        guard let e = estado, let id = e.pegatina?.id else { return }
        let t = e.texto.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !t.isEmpty else { return }
        e.texto = ""
        capa?.hacer { n, r in _ = try n.escribirEnPegatina(ruta: r, id: id, texto: t) }
    }

    private static func resolver() {
        guard let p = estado?.pegatina else { return }
        let (id, si) = (p.id, !p.resuelta)
        capa?.hacer { n, r in _ = try n.resolverPegatina(ruta: r, id: id, si: si) }
    }
}

struct VistaMinichat: View {
    @ObservedObject var estado: EstadoMinichat
    let enviar: () -> Void
    let resolver: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            if let p = estado.pegatina {
                HStack {
                    Text(p.emoji)
                    Text(Lengua.t(clave(p.tipo))).font(.headline)
                    Spacer()
                    if p.resuelta {
                        Text(Lengua.t("comentario-resuelto")).font(.caption).foregroundStyle(.green)
                    }
                    Button(Lengua.t(p.resuelta ? "comentario-reabrir" : "comentario-resolver"), action: resolver)
                        .buttonStyle(.bordered)
                        .controlSize(.small)
                }
                Divider()
                ScrollView {
                    VStack(alignment: .leading, spacing: 8) {
                        if p.entradas.isEmpty {
                            Text(Lengua.t("comentario-sin-entradas")).font(.callout).foregroundStyle(.secondary)
                        }
                        ForEach(Array(p.entradas.enumerated()), id: \.offset) { _, e in
                            VStack(alignment: .leading, spacing: 2) {
                                HStack {
                                    Text(e.autor).font(.caption.bold())
                                    Text(Date(timeIntervalSince1970: TimeInterval(e.cuando) / 1000), style: .relative)
                                        .font(.caption2).foregroundStyle(.secondary)
                                }
                                Text(e.texto).font(.callout).textSelection(.enabled)
                            }
                            .padding(8)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .background(Color(uiColor: UIColor(rgb: p.color)).opacity(0.12),
                                        in: RoundedRectangle(cornerRadius: 8))
                        }
                    }
                }
                TextField(Lengua.t("comentario-escribir"), text: $estado.texto)
                    .textFieldStyle(.roundedBorder)
                    .submitLabel(.send)
                    .onSubmit(enviar)
            }
        }
        .padding(14)
    }

    private func clave(_ tipo: String) -> String {
        switch tipo {
        case "urgente": return "comentario-tipo-urgente"
        case "alta": return "comentario-tipo-alta"
        case "media": return "comentario-tipo-media"
        default: return "comentario-tipo-nota"
        }
    }
}

extension UIColor {
    /// Un color `0xRRGGBB`.
    convenience init(rgb: UInt32) {
        self.init(red: CGFloat((rgb >> 16) & 0xFF) / 255, green: CGFloat((rgb >> 8) & 0xFF) / 255,
                  blue: CGFloat(rgb & 0xFF) / 255, alpha: 1)
    }
}

/// **💬 en la barra de un visor** (el lienzo y el plano; Mac 8a26e9d, alli
/// con el clic derecho): el tipo y el siguiente toque la pega.
struct BotonPegatinas: View {
    let capa: CapaPegatinasIPad
    /// Dentro de «⋯»: con su nombre.
    var enMenu = false
    @State private var porPoner: String?

    var body: some View {
        Menu {
            ForEach(CapaPegatinasIPad.tipos, id: \.0) { t in
                Button("\(t.1) \(Lengua.t(t.2))") {
                    Disponible.siSePuede(Disponible.comentarios) { elegir(t.0) }
                }
            }
            if porPoner != nil {
                Button(Lengua.t("clave-cancelar"), role: .cancel) { elegir(nil) }
            }
        } label: {
            RotuloDeMenu(texto: Lengua.t("comentario-tipo-nota"),
                         simbolo: porPoner == nil ? "text.bubble" : "text.bubble.fill", entero: enMenu)
        }
        .help(Lengua.t("comentario-tipo-nota"))
        .opacity(Disponible.ve(Disponible.comentarios) ? 1 : 0)
        .disabled(!Disponible.ve(Disponible.comentarios))
    }

    private func elegir(_ t: String?) {
        porPoner = t
        capa.porPoner = t
        capa.alPoner = { porPoner = nil }
    }
}
