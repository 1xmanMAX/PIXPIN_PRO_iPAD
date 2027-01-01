// **Varios documentos abiertos a la vez** (el usuario, 26-dic-2026): se abre un
// plano, se vuelve a la app dejandolo abierto, se abre otro y se pasa de uno a
// otro. Cada uno sigue vivo como estaba: su sitio, su zoom y lo que se media.
//
// Por eso los visores no son una presentacion (al irse, SwiftUI los
// desmontaria): van en una capa encima de la app, cada uno en su controlador, y
// el que no se mira solo se esconde. `Navegacion` dice cuales hay y cual se ve.

import Combine
import PixPinCore
import SwiftUI
import UIKit

extension Notification.Name {
    /// Un visor se esconde sin cerrarse (`object`, su id): que guarde lo suyo.
    static let pindeskVisorSeEsconde = Notification.Name("pindesk.visor.seEsconde")
}

/// Un documento abierto, a la vista o escondido.
public struct VisorAbierto: Identifiable {
    public let visor: Visor
    /// Se dejo abierto: abrir otra cosa encima no lo cierra.
    var queda = false
    public var id: String { visor.id }
}

extension Visor {
    /// Los que se pueden dejar abiertos. Un video o un audio seguirian sonando;
    /// una nota se puede cambiar desde el chat y se pisaria; un lienzo nuevo
    /// aun no tiene nombre con que volver a el.
    var puedeQuedar: Bool {
        switch self {
        case .documento, .plano, .modelo3d, .puntos, .hoja, .vistaRapida: true
        case let .lienzo(_, mensaje, _): mensaje != nil
        case .nota, .medio: false
        }
    }

    /// Como se llama, y el fichero para su icono.
    var nombre: String {
        switch self {
        case let .documento(_, t, _, _), let .plano(_, t), let .modelo3d(_, t), let .puntos(_, t), let .medio(_, t): t
        case let .vistaRapida(url): url.lastPathComponent
        case let .hoja(_, m), let .nota(_, m): m.nombre.isEmpty ? "Hoja" : m.nombre
        case let .lienzo(_, m, _): m.map { $0.nombre.isEmpty ? "Lienzo" : $0.nombre } ?? "Lienzo"
        }
    }

    var archivo: String? {
        switch self {
        case let .documento(url, _, _, _), let .plano(url, _), let .modelo3d(url, _), let .puntos(url, _), let .medio(url, _),
             let .vistaRapida(url):
            url.lastPathComponent
        case .hoja: "hoja.xlsx"
        case .nota: "nota.md"
        case let .lienzo(_, _, foto): foto?.lastPathComponent
        }
    }

    var simbolo: String {
        switch self {
        case .plano: "square.grid.3x3"
        case .modelo3d: "cube"
        case .puntos: "scope"
        case .hoja: "tablecells"
        case .lienzo: "scribble.variable"
        case .medio: "play.rectangle"
        case .documento, .nota, .vistaRapida: "doc.text"
        }
    }
}

// MARK: - La capa

/// La capa de los visores, encima de la app.
struct CapaDeVisores: UIViewControllerRepresentable {
    let abiertos: [VisorAbierto]
    let aLaVista: String?
    let almacen: Almacen
    let entorno: EntornoApp
    let nav: Navegacion

    func makeUIViewController(context: Context) -> ContenedorDeVisores { ContenedorDeVisores() }

    func updateUIViewController(_ c: ContenedorDeVisores, context: Context) {
        c.poner(abiertos.map(\.visor), aLaVista: aLaVista) { visor in
            AnyView(VisorVivo(visor: visor, almacen: almacen, nav: nav).environmentObject(entorno).environmentObject(nav))
        }
    }
}

/// Un visor de la capa. Escondido no atiende el teclado del iPad.
private struct VisorVivo: View {
    let visor: Visor
    let almacen: Almacen
    @ObservedObject var nav: Navegacion

    var body: some View {
        VistaDelVisor(visor: visor, almacen: almacen, conTono: false)
            .disabled(nav.visor?.id != visor.id)
    }
}

final class ContenedorDeVisores: UIViewController {
    private struct Hospedado {
        let visor: Visor
        let control: UIHostingController<AnyView>
    }

    private var dentro: [String: Hospedado] = [:]
    private var delante: String?
    private var vigias: [AnyCancellable] = []

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .clear
        vigias = [
            ModoNoche.compartido.$activo.dropFirst().receive(on: DispatchQueue.main).sink { [weak self] _ in self?.ponerTonos() },
            // Sin memoria, los que no se ven.
            NotificationCenter.default.publisher(for: UIApplication.didReceiveMemoryWarningNotification)
                .receive(on: DispatchQueue.main)
                .sink { _ in MainActor.assumeIsolated { Navegacion.compartida.cerrarEscondidos() } },
        ]
    }

    /// Fuera de un visor, los toques son de la app.
    override func loadView() { view = Pasante() }

    private final class Pasante: UIView {
        override func hitTest(_ p: CGPoint, with e: UIEvent?) -> UIView? {
            let v = super.hitTest(p, with: e)
            return v === self ? nil : v
        }
    }

    func poner(_ visores: [Visor], aLaVista: String?, vista: (Visor) -> AnyView) {
        let quedan = Set(visores.map(\.id))
        for v in visores where dentro[v.id] == nil {
            let c = UIHostingController(rootView: vista(v))
            c.view.backgroundColor = .systemBackground
            c.view.frame = view.bounds
            c.view.autoresizingMask = [.flexibleWidth, .flexibleHeight]
            c.view.isHidden = true
            addChild(c)
            view.addSubview(c.view)
            c.didMove(toParent: self)
            dentro[v.id] = Hospedado(visor: v, control: c)
        }
        ponerTonos()
        cambiar(a: aLaVista)
        for (id, h) in dentro where !quedan.contains(id) {
            dentro[id] = nil
            irse(h.control.view) {
                h.control.willMove(toParent: nil)
                h.control.view.removeFromSuperview()
                h.control.removeFromParent()
            }
        }
    }

    private func cambiar(a id: String?) {
        guard id != delante else { return }
        let antes = delante.flatMap { dentro[$0]?.control.view }
        delante = id
        guard let id, let v = dentro[id]?.control.view else {
            antes?.endEditing(true)
            if let antes { irse(antes) {} }
            return
        }
        v.layer.removeAllAnimations()
        view.bringSubviewToFront(v)
        v.isHidden = false
        v.alpha = 0
        v.transform = antes == nil ? CGAffineTransform(translationX: 0, y: 60) : .identity
        UIView.animate(withDuration: 0.26, delay: 0, options: [.curveEaseOut, .allowUserInteraction]) {
            v.alpha = 1
            v.transform = .identity
        } completion: { [weak self] _ in
            guard let self, self.delante == id else { return }
            antes?.endEditing(true)
            antes?.isHidden = true
        }
        // Los atajos del teclado del iPad van por quien responde primero.
        if !DedoSinLapiz.esTelefono { v.becomeFirstResponder() }
    }

    private func irse(_ v: UIView, _ luego: @escaping () -> Void) {
        guard !v.isHidden else { return luego() }
        UIView.animate(withDuration: 0.2, delay: 0, options: [.curveEaseIn]) {
            v.alpha = 0
            v.transform = CGAffineTransform(translationX: 0, y: 60)
        } completion: { [weak self] _ in
            // Si entretanto volvio, se queda.
            if let self, let id = self.delante, self.dentro[id]?.control.view === v { return }
            v.isHidden = true
            luego()
        }
    }

    private func ponerTonos() {
        for h in dentro.values {
            let tono = VistaDelVisor.tono(h.visor, noche: ModoNoche.compartido.activo)
            h.control.overrideUserInterfaceStyle = tono == .dark ? .dark : .unspecified
        }
    }
}

// MARK: - Los botones

/// Los otros abiertos, por su nombre: tocar uno pasa a el.
struct ListaDeAbiertos: View {
    @ObservedObject var nav: Navegacion

    var body: some View {
        ForEach(nav.abiertos.filter { $0.id != nav.visor?.id }) { a in
            Button { nav.cambiar(a: a.id) } label: { Label(a.visor.nombre, systemImage: a.visor.simbolo) }
        }
    }
}

/// **Dejarlo abierto**: junto a la ✕ de los visores. Con otros abiertos, la
/// lista para pasar a ellos.
struct BotonDejarAbierto<Etiqueta: View>: View {
    @ObservedObject var nav: Navegacion
    @ViewBuilder let etiqueta: (Int) -> Etiqueta

    static func hace(falta nav: Navegacion) -> Bool { nav === Navegacion.compartida && nav.visor?.puedeQuedar == true }

    var body: some View {
        let otros = nav.abiertos.count - 1
        if otros > 0 {
            Menu {
                Section("Abiertos") { ListaDeAbiertos(nav: nav) }
                Section {
                    Button { nav.esconderVisor() } label: { Label("Dejar abierto y volver", systemImage: "rectangle.portrait.and.arrow.right") }
                    Button(role: .destructive) { nav.cerrarEscondidos() } label: { Label("Cerrar los demás", systemImage: "xmark") }
                }
            } label: { etiqueta(otros + 1) }
                .accessibilityLabel("Documentos abiertos: \(otros + 1)")
        } else {
            Button { nav.esconderVisor() } label: { etiqueta(1) }
                .buttonStyle(.plain)
                .accessibilityLabel("Dejar abierto y volver")
        }
    }
}

/// **De vuelta a lo abierto**, desde la app: un redondel al canto con el icono
/// del ultimo y cuantos hay. Se sube y se baja arrastrandolo.
struct BotonDeAbiertos: View {
    @ObservedObject private var nav = Navegacion.compartida
    @AppStorage("pindesk.abiertos.altura") private var altura = 0.42
    @State private var subido: CGFloat = 0

    var body: some View {
        GeometryReader { g in
            if nav.visor == nil, let ultimo = nav.abiertos.last {
                boton(ultimo)
                    .padding(.trailing, 6)
                    .frame(maxWidth: .infinity, alignment: .trailing)
                    .offset(y: min(max(g.size.height * altura + subido, 70), max(g.size.height - 150, 70)))
                    .simultaneousGesture(DragGesture(minimumDistance: 10)
                        .onChanged { subido = $0.translation.height }
                        .onEnded { _ in
                            altura = Double(min(max(g.size.height * altura + subido, 70), max(g.size.height - 150, 70)) / max(g.size.height, 1))
                            subido = 0
                        })
                    .transition(.scale(scale: 0.6, anchor: .trailing).combined(with: .opacity))
            }
        }
        .animation(.easeOut(duration: 0.2), value: nav.abiertos.map(\.id))
        .animation(.easeOut(duration: 0.2), value: nav.visor == nil)
    }

    @ViewBuilder private func boton(_ ultimo: VisorAbierto) -> some View {
        if nav.abiertos.count == 1 {
            Menu {
                Button { nav.cambiar(a: ultimo.id) } label: { Label(ultimo.visor.nombre, systemImage: ultimo.visor.simbolo) }
                Button(role: .destructive) { nav.cerrarEscondidos() } label: { Label("Cerrar", systemImage: "xmark") }
            } label: { redondel(ultimo) } primaryAction: { nav.cambiar(a: ultimo.id) }
                .accessibilityLabel("Volver a \(ultimo.visor.nombre)")
        } else {
            Menu {
                Section("Abiertos") { ListaDeAbiertos(nav: nav) }
                Button(role: .destructive) { nav.cerrarEscondidos() } label: { Label("Cerrar todos", systemImage: "xmark") }
            } label: { redondel(ultimo) }
                .accessibilityLabel("Documentos abiertos: \(nav.abiertos.count)")
        }
    }

    private func redondel(_ a: VisorAbierto) -> some View {
        Group {
            if let f = a.visor.archivo {
                IconoDeFormato(archivo: f, lado: 26)
            } else {
                Image(systemName: a.visor.simbolo).font(.system(size: 18, weight: .medium)).foregroundStyle(Paleta.v2.acento)
            }
        }
        .frame(width: 46, height: 46)
        .contentShape(Circle())
        .cristal(Circle(), interactivo: true)
        .overlay(alignment: .topLeading) {
            if nav.abiertos.count > 1 {
                Text("\(nav.abiertos.count)")
                    .font(.system(size: 12, weight: .bold).monospacedDigit())
                    .foregroundStyle(.white)
                    .frame(minWidth: 19, minHeight: 19)
                    .background(Paleta.v2.acento, in: Circle())
                    .offset(x: -3, y: -3)
            }
        }
    }
}
