// **Enviar a un aparato cercano, con un QR** (el usuario, 23-dic: compartir
// «de forma rapida y sencilla entre Android, iOS y todo eso»; con un Apple ID
// gratis el NFC no se puede usar). Es el envio por Wi-Fi de siempre
// (`ModeloEnvio`), a un toque desde donde se comparte:
//
// - **quien envia**: «Compartir» › «Enviar a un aparato cercano» abre la
//   puerta y ensena el QR (y sus seis cifras); cuando alguien lo lee, un toque
//   lo deja pasar;
// - **quien recibe**: en el iPhone y el iPad basta la **Camara**, que ofrece
//   abrir PinDesk (`pixpin-envio:` es suyo en `App-Info.plist`). En Android y
//   en el PC, Sincronizar › Recibir.

import PixPinCore
import SwiftUI
import UIKit

@MainActor
enum EnviarConQR {
    private static var nucleo: Nucleo? { CapturadorIPad.compartido.almacen?.nucleo }

    /// Ensena el QR de `urls`, encima de lo que se este viendo.
    static func enviar(_ urls: [URL]) {
        guard let nucleo, !urls.isEmpty else { return }
        ArribaUIKit.presentar(estilo: .formSheet, tamano: CGSize(width: 440, height: 600)) { cerrar in
            VistaEnviarConQR(nucleo: nucleo, urls: urls, cerrar: cerrar)
        }
    }

    /// Recibe lo del QR que leyo la Camara.
    static func recibir(_ texto: String) {
        guard let nucleo else { return }
        ArribaUIKit.presentar(estilo: .formSheet, tamano: CGSize(width: 440, height: 420)) { cerrar in
            VistaRecibirConQR(nucleo: nucleo, texto: texto, cerrar: cerrar)
        }
    }

    /// El texto del QR de quien **envia**, si el enlace lo es.
    nonisolated static func textoDelEnlace(_ url: URL) -> String? {
        guard let esquema = url.scheme?.lowercased(), esquema == "pixpin-envio" || esquema == "pindesk-envio",
              let c = leerCodigoDeEnvio(texto: url.absoluteString), !c.esperaRecibir else { return nil }
        return url.absoluteString
    }
}

/// «Enviar a un aparato cercano» dentro de la hoja del sistema, para lo que
/// se comparte directamente desde ella (los visores).
final class ActividadEnviarQR: UIActivity {
    private var urls: [URL] = []

    override class var activityCategory: UIActivity.Category { .action }
    override var activityType: UIActivity.ActivityType? { .init("pindesk.enviar-con-qr") }
    override var activityTitle: String? { "Enviar a un aparato cercano" }
    override var activityImage: UIImage? { UIImage(systemName: "qrcode") }

    override func canPerform(withActivityItems cosas: [Any]) -> Bool {
        !cosas.isEmpty && cosas.allSatisfy { ($0 as? URL)?.isFileURL == true }
    }

    override func prepare(withActivityItems cosas: [Any]) { urls = cosas.compactMap { $0 as? URL } }

    override func perform() {
        activityDidFinish(true)
        // Cuando la hoja del sistema ya se ha ido: si no, no hay donde ponerlo.
        let urls = self.urls
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) {
            MainActor.assumeIsolated { EnviarConQR.enviar(urls) }
        }
    }
}

/// El boton de compartir de la barra de un visor: la hoja del sistema, con
/// «Enviar a un aparato cercano».
struct BotonCompartirArchivo: View {
    let url: URL
    @State private var anclaje: UIView?

    var body: some View {
        Button {
            SalidasDeLaHoja.compartir([url], desde: anclaje, conQR: true) { _ in }
        } label: {
            IconoDeBarra("square.and.arrow.up")
        }
        .background(AnclajeHoja { anclaje = $0 })
        .help("Compartir")
        .accessibilityLabel("Compartir")
    }
}

// MARK: - Quien envia

struct VistaEnviarConQR: View {
    let urls: [URL]
    let cerrar: () -> Void
    @StateObject private var modelo: ModeloEnvio

    init(nucleo: Nucleo, urls: [URL], cerrar: @escaping () -> Void) {
        self.urls = urls
        self.cerrar = cerrar
        _modelo = StateObject(wrappedValue: ModeloEnvio(nucleo: nucleo, nombre: nombreDeEsteAparato()))
    }

    private var que: String { urls.count == 1 ? urls[0].lastPathComponent : "\(urls.count) archivos" }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 18) {
                    Text(que).font(.subheadline).foregroundStyle(.secondary).lineLimit(2).multilineTextAlignment(.center)
                    if case let .enviando(codigo, _) = modelo.abierta {
                        if let qr = modelo.qr {
                            // Blanco tambien de noche: en negativo hay camaras que no lo leen.
                            Image(uiImage: qr).interpolation(.none).resizable().scaledToFit()
                                .frame(maxWidth: 240)
                                .padding(14)
                                .background(.white, in: RoundedRectangle(cornerRadius: 18))
                                .accessibilityLabel("Código QR para recibir")
                        }
                        Text(codigoDeEnvioLegible(codigo: codigo))
                            .font(.system(size: 30, weight: .semibold, design: .monospaced))
                            .lineLimit(1).minimumScaleFactor(0.6)
                        quienLlega
                        Text("iPhone o iPad: apunta con la Cámara. Android o PC: Sincronizar › Recibir. Los dos en la misma Wi‑Fi.")
                            .font(.footnote).foregroundStyle(.secondary).multilineTextAlignment(.center)
                    } else if let error = modelo.error {
                        Label(error, systemImage: "exclamationmark.triangle").foregroundStyle(.red)
                    } else if let aviso = modelo.aviso {
                        Text(aviso)
                        Button("Otro código") { Task { await modelo.enviar(urls) } }
                    } else {
                        ProgressView("Preparando…")
                    }
                }
                .frame(maxWidth: .infinity)
                .padding(20)
            }
            .navigationTitle("Enviar")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) { Button(Lengua.t("pin-cerrar"), action: cerrar) }
            }
        }
        .task { await modelo.enviar(urls) }
        // Con la pantalla apagada se cortaria a medias.
        .onAppear { UIApplication.shared.isIdleTimerDisabled = true }
        .onDisappear {
            UIApplication.shared.isIdleTimerDisabled = false
            modelo.cerrar()
        }
    }

    @ViewBuilder private var quienLlega: some View {
        if !modelo.llamadas.isEmpty {
            VStack(spacing: 10) {
                ForEach(modelo.llamadas) { l in
                    FilaLlamada(llamada: l, aprobar: { modelo.aprobar(l.id, $0) })
                }
            }
            .padding(14)
            .background(Color(uiColor: .secondarySystemBackground), in: RoundedRectangle(cornerRadius: 14))
        }
    }
}

// MARK: - Quien recibe

struct VistaRecibirConQR: View {
    let texto: String
    let cerrar: () -> Void
    @StateObject private var modelo: ModeloEnvio

    init(nucleo: Nucleo, texto: String, cerrar: @escaping () -> Void) {
        self.texto = texto
        self.cerrar = cerrar
        _modelo = StateObject(wrappedValue: ModeloEnvio(nucleo: nucleo, nombre: nombreDeEsteAparato()))
    }

    var body: some View {
        NavigationStack {
            VStack(spacing: 16) {
                if let error = modelo.error {
                    Label(error, systemImage: "exclamationmark.triangle").foregroundStyle(.red)
                    Button("Volver a intentar") { Task { await modelo.usarCodigo(texto) } }
                } else if let fase = modelo.fase {
                    ProgressView()
                    Text(fase)
                } else if let aviso = modelo.aviso {
                    Text(aviso)
                }
            }
            .multilineTextAlignment(.center)
            .padding(24)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .navigationTitle("Recibir")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) { Button(Lengua.t("pin-cerrar"), action: cerrar) }
            }
        }
        .task { await modelo.usarCodigo(texto) }
        .sheet(item: $modelo.oferta) { o in VistaOferta(o) }
        .onAppear { UIApplication.shared.isIdleTimerDisabled = true }
        .onDisappear {
            UIApplication.shared.isIdleTimerDisabled = false
            modelo.cerrar()
        }
    }
}
