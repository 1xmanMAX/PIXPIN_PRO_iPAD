// **La cuenta de PinDesk en el iPad y el iPhone** (Windows
// `ajustes_cuenta.rs` y `hoja_pro.rs`, Mac b69f72b): entrar con el correo
// (un codigo de 6 cifras), el plan, el cupo del asistente, «Como tener Pro»
// y salir. Las reglas y el servidor son del nucleo (`cuenta.rs`, el mismo
// del Mac): lo nuevo del servidor al arrancar y cada 6 horas, y el catalogo
// y la licencia firmados mandan en la edicion restringida. Aqui, el Llavero
// que guarda la llave y la pantalla de Ajustes.
//
// «Entrar con Google» del nucleo abre el navegador con `/usr/bin/open` (el
// OAuth de escritorio del Mac y Windows), que iOS no deja: aqui se entra con
// el correo.

import CryptoKit
import PixPinCore
import Security
import SwiftUI
import UIKit

/// **La llave de la cuenta en el Llavero**: 32 bytes al azar, que no salen
/// de este aparato; lo guardado de la cuenta va cifrado con ella (AES-GCM).
final class BovedaDelLlavero: BovedaMac, @unchecked Sendable {
    private static let servicio = "PinDesk.cuenta"
    private static let cuentaLlave = "llave"
    private let cerrojo = NSLock()
    private var llave: SymmetricKey?

    private func consulta() -> [String: Any] {
        [kSecClass as String: kSecClassGenericPassword,
         kSecAttrService as String: Self.servicio,
         kSecAttrAccount as String: Self.cuentaLlave]
    }

    private func laLlave() -> SymmetricKey? {
        cerrojo.lock()
        defer { cerrojo.unlock() }
        if let llave { return llave }
        var q = consulta()
        q[kSecReturnData as String] = true
        q[kSecMatchLimit as String] = kSecMatchLimitOne
        var r: CFTypeRef?
        if SecItemCopyMatching(q as CFDictionary, &r) == errSecSuccess, let d = r as? Data, d.count == 32 {
            llave = SymmetricKey(data: d)
            return llave
        }
        let nueva = SymmetricKey(size: .bits256)
        let datos = nueva.withUnsafeBytes { Data($0) }
        var alta = consulta()
        alta[kSecValueData as String] = datos
        alta[kSecAttrLabel as String] = "PinDesk: la llave de la cuenta"
        alta[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        guard SecItemAdd(alta as CFDictionary, nil) == errSecSuccess else { return nil }
        llave = nueva
        return nueva
    }

    func cifrar(claro: Data) -> Data? {
        guard let k = laLlave() else { return nil }
        return try? AES.GCM.seal(claro, using: k).combined
    }

    func descifrar(cifrado: Data) -> Data? {
        guard let k = laLlave(), let caja = try? AES.GCM.SealedBox(combined: cifrado) else { return nil }
        return try? AES.GCM.open(caja, using: k)
    }
}

@MainActor
final class CuentaDePinDesk: ObservableObject {
    static let compartida = CuentaDePinDesk()

    @Published private(set) var ficha: FichaCuenta = cuentaFicha()
    @Published var correo = ""
    @Published var codigo = ""
    /// Lo que se dice del correo (mandado, el codigo no vale...).
    @Published private(set) var mensaje: String?
    @Published private(set) var esperandoCodigo = false
    @Published private(set) var trabajando = false
    private var reloj: Timer?
    private var vista: UInt64 = 0

    private nonisolated static let cerrojo = NSLock()
    private nonisolated(unsafe) static var arrancada = false

    /// Lee lo guardado (una vez por proceso), antes de mirar que funciones
    /// se ven.
    nonisolated static func arrancarUnaVez() {
        cerrojo.lock()
        defer { cerrojo.unlock() }
        guard !arrancada else { return }
        arrancada = true
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
            ?? URL(fileURLWithPath: NSHomeDirectory())
        let carpeta = base.appendingPathComponent("PinDesk/cuenta", isDirectory: true)
        try? FileManager.default.createDirectory(at: carpeta, withIntermediateDirectories: true)
        cuentaArrancar(carpeta: carpeta.path, boveda: BovedaDelLlavero())
    }

    /// Al arrancar y cada 6 horas: lo nuevo del servidor. Y, mientras se
    /// ve, la ficha al dia.
    func vigilar() {
        guard reloj == nil else { return }
        actualizar()
        let r = Timer(timeInterval: 6 * 3600, repeats: true) { _ in
            MainActor.assumeIsolated { CuentaDePinDesk.compartida.actualizar() }
        }
        RunLoop.main.add(r, forMode: .common)
        reloj = r
    }

    func refrescar() {
        let n = cuentaNovedades()
        guard n != vista else { return }
        vista = n
        ficha = cuentaFicha()
        // Al salir, o si la sesion caduco: volver a pedir que entre (Mac a0e3c6a).
        if ficha.faltaEntrar { EntrarAlAbrir.siHaceFalta() }
    }

    func actualizar() {
        let textos = Lengua.catalogo
        Task.detached(priority: .utility) {
            cuentaActualizar(textos: textos)
            await MainActor.run { CuentaDePinDesk.compartida.refrescar() }
        }
        refrescar()
    }

    func pedirCodigo() {
        let c = correo.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !c.isEmpty, !trabajando else { return }
        trabajando = true
        mensaje = Lengua.t("cuenta-correo-mandando")
        let textos = Lengua.catalogo
        Task {
            let e = await Task.detached(priority: .userInitiated) { cuentaPedirCodigo(direccion: c, textos: textos) }.value
            trabajando = false
            mensaje = e.texto
            if e.mandado { esperandoCodigo = true }
        }
    }

    func entrarConCodigo() {
        guard !trabajando else { return }
        let (c, k) = (correo, codigo)
        trabajando = true
        mensaje = Lengua.t("cuenta-correo-comprobando")
        let textos = Lengua.catalogo
        Task {
            let fallo = await Task.detached(priority: .userInitiated) {
                cuentaEntrarConCodigo(direccion: c, codigo: k, textos: textos)
            }.value
            trabajando = false
            mensaje = fallo
            if fallo == nil {
                esperandoCodigo = false
                codigo = ""
            }
            refrescar()
        }
    }

    func entrarConGoogle() {
        guard !trabajando else { return }
        trabajando = true
        mensaje = Lengua.t("cuenta-entrar-esperando")
        let textos = Lengua.catalogo
        Task {
            let fallo = await Task.detached(priority: .userInitiated) { cuentaEntrarConGoogle(textos: textos) }.value
            trabajando = false
            mensaje = fallo
            refrescar()
        }
    }

    func cancelar() {
        cuentaCancelarEntrar()
        esperandoCodigo = false
        codigo = ""
        mensaje = nil
    }

    func salir() {
        cuentaSalir()
        mensaje = nil
        refrescar()
    }

    /// **«Borrar mi cuenta»** (Windows 93f5dd00, Mac bb56b03): lo que se
    /// borra en el servidor, lo que se queda en este aparato y la palabra que
    /// hay que escribir para confirmarlo.
    func borrarCuenta() {
        let palabra = Lengua.t("cuenta-borrar-palabra")
        let texto = Lengua.t("cuenta-borrar-servidor") + "\n\n"
            + Lengua.t("cuenta-borrar-equipo").replacingOccurrences(of: "PC", with: esteAparato) + "\n\n"
            + Lengua.t("cuenta-borrar-escribe", ["palabra": palabra])
        guard let arriba = ArribaUIKit.controladorDeArriba() else { return }
        let a = UIAlertController(title: Lengua.t("cuenta-borrar-titulo"), message: texto, preferredStyle: .alert)
        a.addTextField { $0.autocapitalizationType = .none }
        a.addAction(UIAlertAction(title: Lengua.t("cuenta-borrar-cancelar"), style: .cancel))
        a.addAction(UIAlertAction(title: Lengua.t("cuenta-borrar-confirmar"), style: .destructive) { [weak self, weak a] _ in
            let escrito = a?.textFields?.first?.text ?? ""
            MainActor.assumeIsolated {
                Task {
                    let dicho = await Task.detached { cuentaBorrar(escrito: escrito, textos: Lengua.catalogo) }.value
                    self?.mensaje = dicho
                    self?.refrescar()
                }
            }
        })
        arriba.present(a, animated: true)
    }

    func paginaPro() {
        let idioma = String(Lengua.locale.identifier.prefix(2))
        if let s = cuentaPaginaPro(idioma: idioma), let u = URL(string: s) { UIApplication.shared.open(u) }
    }
}

/// La pantalla de la cuenta en Ajustes › General.
struct SeccionCuenta: View {
    @ObservedObject private var c = CuentaDePinDesk.compartida
    private let reloj = Timer.publish(every: 1, on: .main, in: .common).autoconnect()

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            contenido
            if let m = c.mensaje {
                Text(m).font(.caption).foregroundStyle(.secondary)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .onReceive(reloj) { _ in c.refrescar() }
    }

    @ViewBuilder private var contenido: some View {
        let f = c.ficha
        if !f.configurada {
            Text(f.completa ? Lengua.t("ajustes2-cuenta-completa") : Lengua.t("ajustes2-cuenta-sin-configurar"))
                .font(.callout).foregroundStyle(.secondary)
        } else if let correo = f.correo {
            VStack(alignment: .leading, spacing: 4) {
                Text(f.nombre.map { "\($0) · \(correo)" } ?? correo).font(.callout.bold())
                HStack(spacing: 6) {
                    Text(Lengua.t("ajustes2-cuenta-plan") + ":").foregroundStyle(.secondary)
                    Text(plan(f)).bold()
                    if let h = f.hasta {
                        Text(Date(timeIntervalSince1970: TimeInterval(h) / 1000), style: .date).foregroundStyle(.secondary)
                    }
                }
                .font(.caption)
                if let q = f.cupoQuedan, let t = f.cupoTotal {
                    Text("\(Lengua.t("ajustes2-cuenta-cupo")): \(q) / \(t)").font(.caption).foregroundStyle(.secondary)
                }
                if f.nueva { Text(Lengua.t("cuenta-bienvenido-nuevo")).font(.caption).foregroundStyle(.green) }
                if let a = f.aviso { Text(a).font(.caption).foregroundStyle(.orange) }
                HStack {
                    if f.conPaginaPro, f.plan != "pro", !f.completa {
                        Button(Lengua.t("pro-como-tener")) { c.paginaPro() }
                    }
                    Button(Lengua.t("ajustes2-cuenta-actualizar")) { c.actualizar() }.disabled(f.actualizando)
                    Button(Lengua.t("ajustes2-cuenta-salir"), role: .destructive) { c.salir() }
                }
                .buttonStyle(.bordered)
                // «Borrar mi cuenta» (Windows 93f5dd00): lo que se borra en el
                // servidor, lo que se queda aqui y la palabra que escribir.
                Button(Lengua.t("cuenta-borrar-boton"), role: .destructive) { c.borrarCuenta() }
                    .font(.caption)
            }
        } else {
            VStack(alignment: .leading, spacing: 6) {
                Text(Lengua.t("ajustes2-cuenta-sin-entrar")).font(.caption).foregroundStyle(.secondary)
                if c.esperandoCodigo {
                    TextField(Lengua.t("cuenta-correo-codigo-titulo"), text: $c.codigo)
                        .textFieldStyle(.roundedBorder).frame(maxWidth: 260)
                        .keyboardType(.numberPad)
                        .textContentType(.oneTimeCode)
                        .onSubmit { c.entrarConCodigo() }
                    HStack {
                        Button(Lengua.t("cuenta-correo-cancelar")) { c.cancelar() }
                        Button(Lengua.t("cuenta-correo-reenviar")) { c.pedirCodigo() }.disabled(c.trabajando)
                        Button(Lengua.t("cuenta-correo-entrar-boton")) { c.entrarConCodigo() }
                            .keyboardShortcut(.defaultAction).disabled(c.trabajando)
                    }
                    .buttonStyle(.bordered)
                } else {
                    HStack {
                        TextField(Lengua.t("cuenta-correo-titulo"), text: $c.correo)
                            .textFieldStyle(.roundedBorder).frame(maxWidth: 260)
                            .keyboardType(.emailAddress)
                            .textContentType(.emailAddress)
                            .textInputAutocapitalization(.never)
                            .autocorrectionDisabled()
                            .onSubmit { c.pedirCodigo() }
                        Button(Lengua.t("cuenta-correo-pedir")) { c.pedirCodigo() }.disabled(c.trabajando)
                    }
                    Text(Lengua.t("cuenta-correo-ayuda")).font(.caption2).foregroundStyle(.secondary)
                        
                }
            }
        }
    }

    private func plan(_ f: FichaCuenta) -> String {
        switch f.plan {
        case "pro": Lengua.t("pro-plan-pro")
        case "prueba": Lengua.t("pro-plan-prueba")
        default: Lengua.t("pro-plan-gratis")
        }
    }
}

// MARK: - Entrar al abrir

/// **Entrar es obligatorio** (Windows `cuenta_obligatoria`, Android
/// `Cuenta.obligatoria`, Mac a0e3c6a): si esta compilacion trae el servidor
/// y en este aparato no se ha entrado, al abrir sale esta pantalla encima de
/// todo y no se quita sin entrar. Se pide una vez: despues vale tambien sin
/// red. En iOS no hay «Salir de PinDesk» (la app no se cierra sola) y se
/// entra con el correo (Google abre el navegador del Mac).
@MainActor
enum EntrarAlAbrir {
    private static var ventana: UIWindow?
    private static var vigia: Timer?

    static func siHaceFalta() {
        guard !Disponible.abiertoEnPruebas, cuentaFicha().faltaEntrar else { return }
        abrir(obligatoria: true)
    }

    /// La pantalla de entrar (el correo). Sin `obligatoria`, con «Ahora no»:
    /// la abre la pastilla «Iniciar sesión» de la lista de chats (Windows
    /// 882481cc, Mac cd70d92); entrar ya es opcional.
    static func abrir(obligatoria: Bool = false) {
        guard ventana == nil else { return }
        guard let escena = ArribaUIKit.escena() else {
            // Aun sin escena (al arrancar): otra vez en un momento.
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) {
                MainActor.assumeIsolated { abrir(obligatoria: obligatoria) }
            }
            return
        }
        let v = UIWindow(windowScene: escena)
        v.windowLevel = UIWindow.Level(rawValue: UIWindow.Level.alert.rawValue + 2)
        let raiz = UIHostingController(rootView: VistaEntrarAlAbrir(obligatoria: obligatoria))
        v.rootViewController = raiz
        ventana = v
        v.makeKeyAndVisible()
        // Se quita sola al entrar.
        let t = Timer(timeInterval: 1, repeats: true) { _ in
            MainActor.assumeIsolated {
                CuentaDePinDesk.compartida.refrescar()
                let f = CuentaDePinDesk.compartida.ficha
                if obligatoria ? !f.faltaEntrar : f.correo != nil { cerrar() }
            }
        }
        RunLoop.main.add(t, forMode: .common)
        vigia = t
    }

    static func cerrar() {
        vigia?.invalidate()
        vigia = nil
        ventana?.isHidden = true
        ventana = nil
    }
}

struct VistaEntrarAlAbrir: View {
    var obligatoria = true

    var body: some View {
        ScrollView {
            VStack(spacing: 14) {
                Image(systemName: "person.crop.circle.badge.checkmark").font(.system(size: 44)).foregroundStyle(.tint)
                Text(Lengua.t("cuenta-correo-entrar")).font(.title2.bold())
                Text(Lengua.t("cuenta-bienvenida-texto")).multilineTextAlignment(.center).foregroundStyle(.secondary)
                SeccionCuenta()
                if !obligatoria {
                    Text(Lengua.t("cta-opcional-texto")).font(.caption).foregroundStyle(.secondary)
                        .multilineTextAlignment(.center)
                    Button(Lengua.t("ent-ahora-no")) { EntrarAlAbrir.cerrar() }
                        .buttonStyle(.bordered)
                }
            }
            .padding(24)
            .frame(maxWidth: 480)
            .frame(maxWidth: .infinity)
        }
        .background(Color(uiColor: .systemBackground).ignoresSafeArea())
    }
}

// MARK: - La pastilla de la lista de chats

/// **«Iniciar sesión» a la vista** (Windows 882481cc, Android 0.278, Mac
/// cd70d92): en la cabecera de la lista de chats. Sin sesion, la pastilla
/// azul «Iniciar sesión» abre la pantalla de entrar (con «Ahora no»); con
/// sesion, el circulo con la inicial lleva a Ajustes. Sin servidor en la
/// compilacion no se ve nada.
struct PastillaCuenta: View {
    @ObservedObject private var c = CuentaDePinDesk.compartida
    /// Estrecha (el iPhone): sin el texto de «Iniciar sesión».
    var compacta = false
    let abrirAjustes: () -> Void

    var body: some View {
        let f = c.ficha
        if let que = cuentaEnLaBarra(configurada: f.configurada, conCuenta: f.correo != nil, entrando: f.entrando) {
            Button { que == "cuenta" ? abrirAjustes() : EntrarAlAbrir.abrir() } label: { etiqueta(que, f) }
                .buttonStyle(.plain)
                .accessibilityLabel(que == "cuenta" ? (f.correo ?? Lengua.t("ajustes2-sec-cuenta")) : Lengua.t("cta-iniciar-sesion"))
                .onAppear { c.refrescar() }
        }
    }

    @ViewBuilder private func etiqueta(_ que: String, _ f: FichaCuenta) -> some View {
        let nombre = f.nombre ?? f.correo ?? ""
        if que == "cuenta" {
            // El circulo con la inicial, del tamano de los botones de cristal.
            Text(cuentaInicial(nombre: nombre) ?? "·")
                .font(.system(size: 16, weight: .bold))
                .foregroundStyle(.white)
                .frame(width: 40, height: 40)
                .background(Color.accentColor, in: Circle())
                .contentShape(Circle())
        } else {
            HStack(spacing: 6) {
                Image(systemName: "person.crop.circle").font(.system(size: 15, weight: .semibold))
                if !compacta || que == "entrando" {
                    Text(Lengua.t(que == "entrando" ? "entrar-esperando" : "cta-iniciar-sesion"))
                        .font(.system(size: 13, weight: .semibold)).lineLimit(1)
                }
            }
            .foregroundStyle(.white)
            .padding(.horizontal, compacta ? 11 : 12)
            .frame(minWidth: 40, minHeight: 40)
            .background(Color.accentColor, in: Capsule())
            .contentShape(Capsule())
        }
    }
}
