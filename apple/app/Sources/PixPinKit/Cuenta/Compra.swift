// **PinDesk gratis y PinDesk completa** (el usuario, 25-dic-2026: se baja
// gratis y, usada una cierta cantidad, pide un pago unico, como Goodnotes).
//
// - Gratis: `LimiteGratis`. Los textos, las tareas y los recordatorios no
//   gastan. **Lo hecho no se bloquea nunca**: se abre, se edita, se exporta
//   y se sincroniza igual; al llegar al tope solo se pide pagar para crear o
//   anadir mas. Lo que llega solo (otra app, otro aparato) entra siempre.
// - Completa: una compra dentro de la app, no consumible (App Store 3.1.1),
//   con StoreKit 2. El precio lo pone App Store Connect y sale de ahi, en la
//   moneda de cada pais. «Restaurar» la recupera en otro aparato.
// - Si algun dia hay suscripcion, su id va en `Compra.suscripciones`: quien
//   pago la completa la conserva.
//
// **Apagado mientras no este en la App Store** (`PINDESK_COBRO` de
// `project.yml`): instalada a mano no hay tienda con que pagar, y el tope
// dejaria la app cerrada. Las capturas lo encienden con `-PinDeskCobro YES`.

import Security
import StoreKit
import SwiftUI
import UIKit

/// **Lo que cambia en la version de la App Store** (docs/ramas.md), ademas
/// del cobro: lo que las condiciones de otros no dejan en una app que se
/// vende. En la general todo sigue.
enum VersionDeLaApp {
    static let tienda = (Bundle.main.object(forInfoDictionaryKey: "PinDeskCobro") as? String)?.uppercased() == "YES"

    /// Leer la pagina de resultados de DuckDuckGo desde la app no lo permiten
    /// sus condiciones (App Store 5.2.2): en la de la tienda el asistente
    /// busca con la clave de Brave de cada uno.
    static func puedeBuscar(en servidor: String?, tienda: Bool = tienda) -> Bool {
        let s = servidor?.lowercased() ?? ""
        return !(tienda && (s == "duckduckgo.com" || s.hasSuffix(".duckduckgo.com")))
    }

    /// Las voces de Edge no son un servicio abierto a otras apps.
    static func conVocesDeMicrosoft(tienda: Bool = tienda) -> Bool { !tienda }

    /// Saltar los anuncios de YouTube va contra sus condiciones; quitar los
    /// de las demas webs, no.
    static func guionesDeAnuncios(_ dominio: String, tienda: Bool = tienda) -> Bool {
        let d = dominio.lowercased()
        return !(tienda && (d == "youtube.com" || d.hasSuffix(".youtube.com")))
    }
}

/// Las cuentas del uso gratis, puras.
struct LimiteGratis: Codable, Equatable {
    static let proyectosGratis = 3
    static let cosasGratis = 20

    enum Que: Equatable {
        /// Un chat (proyecto) nuevo.
        case proyecto
        /// Un archivo, una foto, un lienzo, un cuaderno, una tabla o una
        /// grabacion larga.
        case cosa
    }

    var proyectos = 0
    var cosas = 0

    func puede(_ q: Que) -> Bool {
        switch q {
        case .proyecto: proyectos < Self.proyectosGratis
        case .cosa: cosas < Self.cosasGratis
        }
    }

    mutating func apuntar(_ q: Que, _ n: Int = 1) {
        guard n > 0 else { return }
        switch q {
        case .proyecto: proyectos += n
        case .cosa: cosas += n
        }
    }

    var quedanProyectos: Int { max(Self.proyectosGratis - proyectos, 0) }
    var quedanCosas: Int { max(Self.cosasGratis - cosas, 0) }
}

@MainActor
final class Compra: ObservableObject {
    static let compartida = Compra()

    /// Los ids de App Store Connect.
    nonisolated static let idCompleta = "pindesk.completa"
    nonisolated static let suscripciones: [String] = []

    /// Si esta compilacion cobra.
    nonisolated static let activa: Bool = {
        guard !Lengua.enPruebas else { return false }
        return VersionDeLaApp.tienda || UserDefaults.standard.bool(forKey: "PinDeskCobro")
    }()

    @Published private(set) var completa: Bool
    @Published private(set) var producto: Product?
    @Published private(set) var usado: LimiteGratis
    @Published var trabajando = false
    @Published var aviso: String?

    private static let clavePagada = "PinDeskCompleta"
    private var vigia: Task<Void, Never>?
    /// Hasta que la App Store conteste la primera vez no se corta a nadie.
    private var seSabe = false

    private init() {
        completa = UserDefaults.standard.bool(forKey: Self.clavePagada)
        usado = CuentaGratisDelLlavero.leer()
    }

    /// Al abrir la app: lo comprado y lo que llegue despues (otro aparato,
    /// una compra que tenia que aprobar la familia, una devolucion).
    func arrancar() {
        guard Self.activa, vigia == nil else { return }
        vigia = Task { [weak self] in
            await self?.mirarLoComprado()
            for await r in StoreKit.Transaction.updates {
                if case let .verified(t) = r { await t.finish() }
                await self?.mirarLoComprado()
            }
        }
        Task { await cargarProducto() }
        if UserDefaults.standard.string(forKey: "PixPinModo") == "comprar" {
            DispatchQueue.main.asyncAfter(deadline: .now() + 2) { MainActor.assumeIsolated { Compra.ofrecer() } }
        }
    }

    private func mirarLoComprado() async {
        var tiene = false
        for await r in StoreKit.Transaction.currentEntitlements {
            if case let .verified(t) = r, t.revocationDate == nil,
               t.productID == Self.idCompleta || Self.suscripciones.contains(t.productID) { tiene = true }
        }
        seSabe = true
        completa = tiene
        UserDefaults.standard.set(tiene, forKey: Self.clavePagada)
    }

    func cargarProducto() async {
        guard producto == nil else { return }
        producto = try? await Product.products(for: [Self.idCompleta]).first
    }

    // MARK: El tope

    /// **Antes de crear o anadir**: si cabe en lo gratis. Si no, ensena la
    /// pantalla de compra (salvo `callado`: Siri y Atajos).
    static func deja(_ q: LimiteGratis.Que, callado: Bool = false) -> Bool {
        let c = compartida
        guard activa, !c.completa, c.seSabe, !c.usado.puede(q) else { return true }
        if !callado { ofrecer() }
        return false
    }

    /// Lo que de verdad se creo o entro.
    static func apuntar(_ q: LimiteGratis.Que, _ n: Int = 1) {
        let c = compartida
        guard activa, !c.completa, n > 0 else { return }
        c.usado.apuntar(q, n)
        CuentaGratisDelLlavero.guardar(c.usado)
    }

    static func ofrecer() {
        guard let arriba = ArribaUIKit.controladorDeArriba(), !(arriba is UIHostingController<PantallaDeCompra>) else { return }
        let h = UIHostingController(rootView: PantallaDeCompra())
        h.modalPresentationStyle = .formSheet
        arriba.present(h, animated: true)
    }

    // MARK: Comprar

    func comprar() async {
        await cargarProducto()
        guard let producto else {
            aviso = "No se pudo hablar con la App Store. Prueba en un momento."
            return
        }
        trabajando = true
        defer { trabajando = false }
        aviso = nil
        do {
            switch try await producto.purchase() {
            case let .success(.verified(t)):
                await t.finish()
                await mirarLoComprado()
            case .success(.unverified):
                aviso = "La App Store no pudo confirmar la compra."
            case .pending:
                aviso = "La compra está pendiente de aprobación. Se activará sola."
            case .userCancelled: break
            @unknown default: break
            }
        } catch {
            aviso = error.localizedDescription
        }
    }

    func restaurar() async {
        trabajando = true
        defer { trabajando = false }
        aviso = nil
        do {
            try await AppStore.sync()
            await mirarLoComprado()
            if !completa { aviso = "No hay ninguna compra de PinDesk en esta cuenta de Apple." }
        } catch StoreKitError.userCancelled {
        } catch {
            aviso = error.localizedDescription
        }
    }
}

/// Lo gastado, en el Llavero: borrar la app y volver a bajarla no lo pone a
/// cero. No sale de este aparato.
enum CuentaGratisDelLlavero {
    private static var consulta: [String: Any] {
        [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: "PinDesk.gratis",
         kSecAttrAccount as String: "usado"]
    }

    static func leer() -> LimiteGratis {
        var q = consulta
        q[kSecReturnData as String] = true
        var r: CFTypeRef?
        guard SecItemCopyMatching(q as CFDictionary, &r) == errSecSuccess, let d = r as? Data else { return LimiteGratis() }
        return (try? JSONDecoder().decode(LimiteGratis.self, from: d)) ?? LimiteGratis()
    }

    static func guardar(_ l: LimiteGratis) {
        guard let d = try? JSONEncoder().encode(l) else { return }
        let cambio = [kSecValueData as String: d]
        if SecItemUpdate(consulta as CFDictionary, cambio as CFDictionary) == errSecItemNotFound {
            var q = consulta
            q[kSecValueData as String] = d
            q[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
            SecItemAdd(q as CFDictionary, nil)
        }
    }
}

/// **La pantalla de compra**: que se lleva, cuanto cuesta de verdad, que es
/// un solo pago, restaurar y seguir gratis.
struct PantallaDeCompra: View {
    @ObservedObject private var c = Compra.compartida
    @Environment(\.dismiss) private var cerrar

    var body: some View {
        ScrollView {
            VStack(spacing: 20) {
                Image(systemName: c.completa ? "checkmark.seal.fill" : "infinity")
                    .font(.system(size: 52, weight: .semibold))
                    .foregroundStyle(Color.accentColor)
                    .padding(.top, 36)
                Text(c.completa ? "Ya tienes PinDesk completa" : "PinDesk completa")
                    .font(.title.bold()).multilineTextAlignment(.center)
                if c.completa {
                    Text("Gracias. Todo está abierto, sin límites.").foregroundStyle(.secondary)
                    Button("Seguir") { cerrar() }.buttonStyle(.borderedProminent).controlSize(.large)
                } else {
                    oferta
                }
            }
            .padding(.horizontal, 24)
            .padding(.bottom, 24)
            .frame(maxWidth: 460)
            .frame(maxWidth: .infinity)
        }
        .task { await c.cargarProducto() }
    }

    @ViewBuilder private var oferta: some View {
        Text("Gratis incluye \(LimiteGratis.proyectosGratis) proyectos y \(LimiteGratis.cosasGratis) archivos, lienzos o grabaciones. Te quedan \(c.usado.quedanProyectos) y \(c.usado.quedanCosas).")
            .font(.callout).foregroundStyle(.secondary).multilineTextAlignment(.center)
        VStack(alignment: .leading, spacing: 14) {
            punto("folder.badge.plus", "Proyectos, archivos y lienzos sin límite")
            punto("creditcard", "Un solo pago, sin suscripción")
            punto("ipad.and.iphone", "En todos los iPhone y iPad de tu cuenta de Apple")
            punto("lock.open", "Lo que ya hiciste sigue siendo tuyo: se abre, se edita y se exporta siempre")
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        Button { Task { await c.comprar() } } label: {
            Group {
                if c.trabajando {
                    ProgressView()
                } else if let p = c.producto {
                    Text("Desbloquear por \(p.displayPrice)")
                } else {
                    Text("Desbloquear")
                }
            }
            .font(.headline).frame(maxWidth: .infinity, minHeight: 30)
        }
        .buttonStyle(.borderedProminent).controlSize(.large).disabled(c.trabajando)
        if let a = c.aviso { Text(a).font(.footnote).foregroundStyle(.orange).multilineTextAlignment(.center) }
        Button("Seguir con la versión gratis") { cerrar() }.controlSize(.large)
        HStack(spacing: 18) {
            Button("Restaurar compra") { Task { await c.restaurar() } }.disabled(c.trabajando)
            if let u = PaginasLegales.condiciones { Link("Condiciones", destination: u) }
            if let u = PaginasLegales.privacidad { Link("Privacidad", destination: u) }
        }
        .font(.footnote)
    }

    private func punto(_ icono: String, _ texto: String) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 12) {
            Image(systemName: icono).foregroundStyle(Color.accentColor).frame(width: 26)
            Text(texto).fixedSize(horizontal: false, vertical: true)
        }
    }
}

/// En Ajustes › Este iPhone: lo gastado y comprar, o que ya es completa.
struct SeccionCompra: View {
    @ObservedObject private var c = Compra.compartida

    var body: some View {
        HStack {
            VStack(alignment: .leading, spacing: 2) {
                Text(c.completa ? "PinDesk completa" : "PinDesk gratis")
                Text(c.completa ? "Sin límites" : "Quedan \(c.usado.quedanProyectos) proyectos y \(c.usado.quedanCosas) archivos o lienzos")
                    .font(.caption).foregroundStyle(.secondary)
            }
            Spacer(minLength: 8)
            if !c.completa { Button("Ver la completa") { Compra.ofrecer() }.buttonStyle(.bordered) }
        }
    }
}
