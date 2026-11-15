// **Archivos con contrasena** (Windows a852a63d y 8970fcfb, Android 0.210,
// Mac 7123cfb y ffae35e): un PDF, Word, PowerPoint o Excel cifrado pide la
// contrasena (con una mala deja probar otra) y se abre su copia en claro de
// `<datos>/con-clave`; lo anotado va al original, que sigue cifrado y es el
// que viaja. Lo que abre solo, sin preguntar; lo que no se puede, lo dice.
// La contrasena se puede recordar en el Llavero del aparato, por la huella
// del archivo; nunca va a un registro. Las cuentas son del nucleo
// (`pindesk-conclave`: `examinar_clave`, `abrir_con_clave`,
// `limpiar_con_clave`, `huella_de_archivo`).
//
// En el iPad y el iPhone no hay alertas que esperen: el visor ensena aqui
// mismo la caja de la contrasena y, cuando vale, el visor de la copia.

import PixPinCore
import SwiftUI

@MainActor
enum ConClave {
    /// Recordar una contrasena (Windows: DPAPI; aqui, el Llavero).
    private static let llavero = LlaveroDelSistema()
    private static let servicio = "PinDesk.claves-de-archivos"
    private static var limpiado = false

    static func puedeTenerla(_ url: URL) -> Bool {
        ["pdf", "docx", "docm", "xlsx", "xlsm", "pptx", "pptm", "doc", "xls", "ppt"]
            .contains(url.pathExtension.lowercased())
    }

    /// Si `url` es la copia en claro de un archivo con contrasena: no se
    /// imprime, ni se exporta, ni se comparte.
    static func esCopiaEnClaro(_ url: URL) -> Bool {
        url.standardizedFileURL.path.hasPrefix(
            carpetaDeDatos().appendingPathComponent("con-clave").standardizedFileURL.path + "/")
    }

    /// Lo que pasa al abrir `url`.
    enum Paso: Equatable {
        /// Sin contrasena: se abre como siempre.
        case plano
        /// La copia en claro, para el visor.
        case copia(URL)
        /// Hay que pedirla (`mala`: la ultima no valio).
        case pide(mala: Bool)
        /// No se puede abrir (el texto ya traducido).
        case noSePuede(String)
    }

    /// Mira el archivo: si no tiene contrasena, si abre solo, si la
    /// recordada vale o si hay que pedirla. Fuera del hilo principal.
    static func mirar(_ url: URL, nucleo: Nucleo) async -> Paso {
        let primeraVez = !limpiado
        limpiado = true
        let ruta = url.path
        let estado = await Task.detached(priority: .userInitiated) { () -> ExamenDeClave in
            // Lo que quedo de la vez anterior (un cierre a la fuerza), una vez.
            if primeraVez { nucleo.limpiarConClave() }
            return examinarClave(ruta: ruta)
        }.value
        switch estado {
        case .plano:
            return .plano
        case let .noSePuede(texto):
            return .noSePuede(Lengua.t(texto))
        case .abreSolo:
            return await probar(url, "", nucleo: nucleo) ?? .noSePuede(Lengua.t("clave-mala"))
        case .pideClave:
            // La recordada en este aparato (por la huella del archivo), si vale.
            let huella = huellaDeArchivo(ruta: ruta)
            if let h = huella, let guardada = llavero.leer(servicio: servicio, cuenta: h) {
                if let p = await probar(url, guardada, nucleo: nucleo) { return p }
                try? llavero.borrar(servicio: servicio, cuenta: h)
            }
            return .pide(mala: false)
        }
    }

    /// Prueba `clave`; `nil` si no vale. Si vale y `recordar`, al Llavero.
    static func probar(_ url: URL, _ clave: String, nucleo: Nucleo, recordar: Bool = false) async -> Paso? {
        let ruta = url.path
        let r = await Task.detached(priority: .userInitiated) {
            nucleo.abrirConClave(ruta: ruta, clave: clave)
        }.value
        switch r {
        case let .abierto(copia):
            if recordar, let h = huellaDeArchivo(ruta: ruta) {
                try? llavero.guardar(servicio: servicio, cuenta: h, clave: clave)
            }
            return .copia(URL(fileURLWithPath: copia))
        case .claveMala:
            return nil
        case let .noSePuede(texto):
            return .noSePuede(Lengua.t(texto))
        }
    }

    /// **Con contrasena** (Windows 8970fcfb): lo descifrado no se imprime,
    /// ni se exporta, ni se comparte; se dice por que. `true` si no deja.
    static func noDeja(_ url: URL) -> Bool {
        guard esCopiaEnClaro(url) else { return false }
        CuadrosIPad.avisar(Lengua.t("clave-no-disponible"))
        return true
    }
}

/// **El visor de un archivo que puede tener contrasena**: lo mira y, segun
/// lo que tenga, ensena el visor del archivo, la caja de la contrasena o
/// por que no se puede abrir.
struct ConClaveIPad<Visor: View>: View {
    let url: URL
    let nucleo: Nucleo
    /// El visor del archivo que toca (el original o su copia en claro).
    @ViewBuilder let visor: (URL) -> Visor

    @State private var paso: ConClave.Paso?
    @State private var clave = ""
    @State private var recordar = false
    @State private var probando = false
    @FocusState private var enLaCaja: Bool

    var body: some View {
        switch paso {
        case nil:
            ProgressView().task { paso = await ConClave.mirar(url, nucleo: nucleo) }
        case .plano:
            visor(url)
        case let .copia(copia):
            visor(copia)
        case let .noSePuede(texto):
            ContentUnavailableView(url.lastPathComponent, systemImage: "lock.slash",
                                   description: Text(texto))
        case let .pide(mala):
            pedir(mala: mala)
        }
    }

    private func pedir(mala: Bool) -> some View {
        VStack(spacing: 16) {
            Image(systemName: "lock.doc")
                .font(.system(size: 44))
                .foregroundStyle(.secondary)
            Text(Lengua.t("clave-titulo")).font(.title3.weight(.semibold))
            Text(url.lastPathComponent).font(.callout).foregroundStyle(.secondary)
                .multilineTextAlignment(.center)
            SecureField(Lengua.t("clave-contrasena"), text: $clave)
                .textContentType(.password)
                .textFieldStyle(.roundedBorder)
                .frame(maxWidth: 320)
                .focused($enLaCaja)
                .submitLabel(.go)
                .onSubmit(abrir)
            if mala {
                Text(Lengua.t("clave-mala")).font(.callout).foregroundStyle(.orange)
            }
            Toggle(Lengua.t("clave-recordar"), isOn: $recordar)
                .frame(maxWidth: 320)
            HStack(spacing: 12) {
                Button(Lengua.t("clave-cancelar")) { Navegacion.compartida.cerrarVisor() }
                    .buttonStyle(.bordered)
                Button(Lengua.t("clave-abrir"), action: abrir)
                    .buttonStyle(.borderedProminent)
                    .disabled(probando)
            }
        }
        .padding(24)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .onAppear { enLaCaja = true }
    }

    private func abrir() {
        guard !probando else { return }
        probando = true
        let (clave, recordar) = (self.clave, self.recordar)
        Task {
            let p = await ConClave.probar(url, clave, nucleo: nucleo, recordar: recordar)
            probando = false
            self.clave = ""
            paso = p ?? .pide(mala: true)
        }
    }
}
