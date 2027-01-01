// **Ajustes › Privacidad**: lo que sale del aparato, a quien y cuando (con su
// permiso, que se quita aqui), donde vive lo tuyo y los avisos de las
// librerias de otros.

import SwiftUI
import UIKit

/// Lo publicado por quien hace la app (repositorio `1xmanMAX.github.io`). Si
/// la app manda algo nuevo fuera, hay que decirlo tambien alli.
enum PaginasLegales {
    static let privacidad = URL(string: "https://mairumax.me/pindesk-ios-privacidad.html")
    static let condiciones = URL(string: "https://mairumax.me/pindesk-ios-condiciones.html")
}

struct SeccionPrivacidad: View {
    @State private var permisos: [PermisoDeTerceros: Bool] = [:]
    @State private var licencias = false

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            parrafo("Lo tuyo se queda aquí",
                    "Chats, archivos, dibujos, grabaciones y tareas se guardan en este \(esteAparato). PinDesk no lleva anuncios ni rastreadores, y pasar la voz a texto se hace en el aparato.")
            parrafo("Con tus otros aparatos", "Al sincronizar van directos por tu red, cifrados, sin pasar por un servidor."
                + (ICloudDePinDesk.disponible ? " Si enciendes iCloud, van también a tu iCloud privado, cifrados: solo tú los ves. Un chat que compartes por iCloud lo ven también las personas que invites." : "")
                + (DibujarJuntos.disponible ? " Al dibujar juntos en una llamada, el documento y lo que dibujas les llega a los que participan." : ""))
            Divider()
            Text("Con tu permiso, a otros servicios").font(.subheadline.weight(.semibold))
            ForEach(PermisoDeTerceros.deEstaVersion) { p in
                Toggle(isOn: Binding(get: { permisos[p] ?? false }, set: { v in
                    p.respuesta = v
                    permisos[p] = v
                })) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(p.nombre)
                        Text(p.que).font(.caption).foregroundStyle(.secondary)
                    }
                }
            }
            if AppleQueContesta.servidor.disponible {
                parrafo("Conversar con la IA",
                        "Tu voz se pasa a texto en el \(esteAparato). A Claude o DeepSeek, con tu clave, va lo que dices y, si preguntas por lo que ves, una foto de la pantalla de PinDesk. No se guarda ni se manda a nadie más.")
                parrafo("La IA de Apple",
                        "El asistente, la llamada con la IA y la charla con un documento pueden contestar con el modelo de Apple en su nube privada: recibe lo que preguntas para contestar y no lo guarda.")
            }
            parrafo("Solo cuando los usas",
                    "Google Drive y Calendar, si conectas tu cuenta. El mapa de satélite pide a Esri los trozos de la zona que miras. El asistente busca en \(VersionDeLaApp.tienda ? "Brave, con tu clave," : "DuckDuckGo o Brave") y abre las páginas que le pidas. Los conectores van a la dirección que tú pongas.")
            Divider()
            if let u = PaginasLegales.privacidad { Link("Política de privacidad", destination: u) }
            if let u = PaginasLegales.condiciones { Link("Condiciones de uso", destination: u) }
            Button("Software de otros y sus licencias") { licencias = true }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .onAppear { for p in PermisoDeTerceros.deEstaVersion { permisos[p] = p.respuesta ?? false } }
        .sheet(isPresented: $licencias) { HojaDeLicencias() }
    }

    private func parrafo(_ titulo: String, _ texto: String) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(titulo).font(.subheadline.weight(.semibold))
            Text(texto).font(.caption).foregroundStyle(.secondary)
        }
    }
}

/// `Licencias.txt` (lo hace `herramientas/licencias.py`).
struct HojaDeLicencias: View {
    @Environment(\.dismiss) private var cerrar

    var body: some View {
        NavigationStack {
            TextoLargo(texto: Self.texto)
                .ignoresSafeArea(edges: .bottom)
                .navigationTitle("Software de otros")
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .confirmationAction) { Button(Lengua.t("bandeja2-hecho")) { cerrar() } }
                }
        }
    }

    static var texto: String {
        Bundle.main.url(forResource: "Licencias", withExtension: "txt")
            .flatMap { try? String(contentsOf: $0, encoding: .utf8) } ?? ""
    }
}

/// Medio mega de texto: un `Text` se atragantaria.
private struct TextoLargo: UIViewRepresentable {
    let texto: String

    func makeUIView(context: Context) -> UITextView {
        let v = UITextView()
        v.isEditable = false
        v.font = .preferredFont(forTextStyle: .footnote)
        v.textContainerInset = UIEdgeInsets(top: 12, left: 12, bottom: 24, right: 12)
        v.text = texto
        return v
    }

    func updateUIView(_ v: UITextView, context: Context) {}
}
