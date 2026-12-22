// **Los widgets del móvil en el iPad** (Windows c2e6f5b3, Android 0.242,
// Mac a7c7e79): «Hoy» y «Próxima clase», como tarjetas de solo mirar
// encima de todo (arriba a la derecha, en una ventana que deja pasar los
// toques). Se leen al nacer y cada minuto; un toque abre Tareas o el
// Horario y ✕ los quita. En el iPad vuelven al abrir PinDesk; en el iPhone
// no, que taparían el chat. Lo que enseñan lo
// decide el núcleo (`pindesk_ui::widgets`, `Nucleo.widgetHoy`,
// `widgetClase`). «Lista de un grupo» es el pin de la lista de siempre.
// Se ponen desde el menú de los widgets de la cabecera de Proyectos.

import PixPinCore
import SwiftUI
import UIKit

@MainActor
final class PinesDeWidget: ObservableObject {
    enum Cual: String, CaseIterable, Identifiable {
        case hoy, clase
        var id: String { rawValue }
    }

    static let compartido = PinesDeWidget()
    @Published private(set) var abiertos: [Cual] = []
    private var ventana: UIWindow?
    private(set) var nucleo: Nucleo?
    private static let clave = "widgetsAbiertos"

    static func desfase() -> Int64 { Int64(TimeZone.current.secondsFromGMT()) * 1000 }

    /// **Pone el widget** (o lo deja si ya está).
    static func abrir(_ cual: Cual, nucleo: Nucleo) {
        let p = compartido
        p.nucleo = nucleo
        if !p.abiertos.contains(cual) { p.abiertos.append(cual) }
        p.mostrar()
        p.apuntar()
    }

    func quitar(_ cual: Cual) {
        abiertos.removeAll { $0 == cual }
        apuntar()
        if abiertos.isEmpty {
            ventana?.isHidden = true
            ventana = nil
        }
    }

    private func mostrar() {
        guard ventana == nil else { return }
        guard let escena = ArribaUIKit.escena() else {
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) {
                MainActor.assumeIsolated { self.mostrar() }
            }
            return
        }
        let v = VentanaQueDejaPasar(windowScene: escena)
        v.windowLevel = UIWindow.Level(rawValue: UIWindow.Level.normal.rawValue + 5)
        v.poner(VistaDeLosWidgets(p: self))
        v.isHidden = false
        ventana = v
    }

    private func apuntar() {
        UserDefaults.standard.set(abiertos.map(\.rawValue), forKey: Self.clave)
    }

    /// Los que estaban puestos al cerrar PinDesk, otra vez.
    static func restaurar(nucleo: Nucleo) {
        guard !DedoSinLapiz.esTelefono else { return }
        let antes = UserDefaults.standard.stringArray(forKey: clave) ?? []
        for c in antes.compactMap(Cual.init(rawValue:)) { abrir(c, nucleo: nucleo) }
    }
}

/// Las tarjetas, arriba a la derecha.
private struct VistaDeLosWidgets: View {
    @ObservedObject var p: PinesDeWidget

    var body: some View {
        VStack(alignment: .trailing, spacing: 10) {
            if let n = p.nucleo {
                ForEach(p.abiertos) { c in
                    VistaPinDeWidget(cual: c, nucleo: n) { p.quitar(c) }
                        .frame(width: 280)
                        .frame(maxHeight: 240)
                        // Sin lista que mover, solo lo que ocupa.
                        .fixedSize(horizontal: false, vertical: true)
                        .cristal(RoundedRectangle(cornerRadius: 18))
                        .seQuedaLosToques()
                }
            }
            Spacer(minLength: 0)
        }
        .padding(.top, 70)
        .padding(.trailing, 16)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topTrailing)
    }
}

struct VistaPinDeWidget: View {
    let cual: PinesDeWidget.Cual
    let nucleo: Nucleo
    let alCerrar: () -> Void
    @State private var c: ContenidoDeWidget?
    private let reloj = Timer.publish(every: 60, on: .main, in: .common).autoconnect()

    private func leer() {
        let d = PinesDeWidget.desfase()
        c = cual == .hoy ? nucleo.widgetHoy(desfaseMs: d, textos: Lengua.catalogo)
            : nucleo.widgetClase(desfaseMs: d, textos: Lengua.catalogo)
    }

    private func abrirLoSuyo() {
        if cual == .hoy {
            Navegacion.compartida.abrirFuncion(.tareas)
        } else {
            VistaTareas.abrir(vista: .horario)
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack {
                Text(Lengua.t(cual == .hoy ? "widget-hoy-nombre" : "widget-clase-nombre"))
                    .font(.caption.bold()).foregroundStyle(.secondary)
                Spacer()
                Button(action: alCerrar) {
                    Image(systemName: "xmark").font(.caption.bold())
                        .frame(width: 44, height: 44)
                        .contentShape(Rectangle())
                }
                    .buttonStyle(.plain)
                    .accessibilityLabel(Lengua.t("pin-cerrar"))
                    // El dedo pide 44; el sitio sigue siendo el del aspa.
                    .padding(-14)
            }
            if let c {
                // El de «Hoy» es el mismo nombre de arriba.
                if cual != .hoy { Text(c.titulo).font(.headline) }
                if !c.sub.isEmpty { Text(c.sub).font(.caption).foregroundStyle(.secondary) }
                if let nombre = c.clase {
                    HStack(spacing: 8) {
                        RoundedRectangle(cornerRadius: 2).fill(Color(hex: c.claseColor)).frame(width: 4)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(nombre).font(.title3.bold())
                            Text(c.claseDetalle).font(.caption).foregroundStyle(.secondary)
                        }
                    }
                    .fixedSize(horizontal: false, vertical: true)
                } else if c.filas.isEmpty {
                    Text(c.vacio).font(.callout).foregroundStyle(.secondary)
                } else {
                    ScrollView {
                        VStack(alignment: .leading, spacing: 6) {
                            ForEach(Array(c.filas.enumerated()), id: \.offset) { _, f in
                                VStack(alignment: .leading, spacing: 1) {
                                    Text(f.texto).font(.callout).lineLimit(2)
                                    if !f.detalle.isEmpty {
                                        Text(f.detalle).font(.caption2).foregroundStyle(.secondary).lineLimit(1)
                                    }
                                }
                            }
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
            }
            Spacer(minLength: 0)
        }
        .padding(12)
        .frame(minWidth: 220, minHeight: 120, alignment: .topLeading)
        .contentShape(Rectangle())
        .onTapGesture { abrirLoSuyo() }
        .onAppear { leer() }
        .onReceive(reloj) { _ in leer() }
    }
}

/// **El menú de los widgets** de la cabecera: «Hoy», «Próxima clase» y
/// «Lista de un grupo» (las listas con algo pendiente).
struct MenuDeWidgets: View {
    let nucleo: Nucleo
    @State private var listas: [ListaParaWidget] = []

    var body: some View {
        Menu {
            EntradasDeWidgets(nucleo: nucleo, listas: listas)
        } label: {
            Image(systemName: "rectangle.stack")
                .font(.system(size: 40 * 0.42, weight: .semibold))
                .foregroundStyle(Color.primary)
                .frame(width: 40, height: 40)
                .contentShape(Circle())
        }
        .cristal(Circle(), interactivo: true)
        .accessibilityLabel(Lengua.t("widget-hoy-nombre"))
        .onAppear {
            listas = nucleo.listasParaWidget(desfaseMs: PinesDeWidget.desfase(), textos: Lengua.catalogo)
        }
    }
}

/// Lo de dentro del menu de los widgets (Hoy, la clase y una lista): en su
/// boton o, en el movil estrecho, dentro del «⋯» de la cabecera. Sin
/// `listas`, se leen al pintar el menu.
struct EntradasDeWidgets: View {
    let nucleo: Nucleo
    var listas: [ListaParaWidget]?

    var body: some View {
        let listas = self.listas
            ?? nucleo.listasParaWidget(desfaseMs: PinesDeWidget.desfase(), textos: Lengua.catalogo)
        Button { PinesDeWidget.abrir(.hoy, nucleo: nucleo) } label: {
            Label(Lengua.t("widget-hoy-nombre"), systemImage: "sun.max")
        }
        Button { PinesDeWidget.abrir(.clase, nucleo: nucleo) } label: {
            Label(Lengua.t("widget-clase-nombre"), systemImage: "graduationcap")
        }
        Menu {
            if listas.isEmpty { Text(Lengua.t("widget-lista-sin-listas")) }
            ForEach(Array(listas.enumerated()), id: \.offset) { _, l in
                Button("\(l.titulo) · \(l.donde) (\(l.pendientes))") {
                    GestorPinesIPad.compartido.pinearMiniapp(chat: l.chat, mensaje: l.mensaje, miniapp: "tareas",
                                                             documento: l.documento)
                }
            }
        } label: { Label(Lengua.t("widget-lista-nombre"), systemImage: "checklist") }
    }
}
