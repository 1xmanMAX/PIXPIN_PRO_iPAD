// **Las voces de Apple, a la vista** (la version de la App Store, en el sitio
// de las de Microsoft): cual lee ahora, como oirla mejor si no es de las
// premium y usar la **Voz personal**, la que cada uno graba en su aparato.
//
// iOS no deja a una app bajar voces ni abrir esa pantalla de Ajustes: se dice
// el camino.

import AVFoundation
import SwiftUI

struct SeccionVocesDeApple: View {
    @ObservedObject var modelo: ModeloAjustes
    @State private var personal = AVSpeechSynthesizer.personalVoiceAuthorizationStatus

    private var lengua: String { VozAlta.partes(Lengua.locale.identifier).lengua }

    private var voz: AVSpeechSynthesisVoice? {
        VozAlta.voz(para: lengua, preferida: VozAlta.preferida(lengua: lengua), voces: AVSpeechSynthesisVoice.speechVoices())
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack {
                VStack(alignment: .leading, spacing: 2) {
                    Text(voz.map(VozAlta.nombre(de:)) ?? "Sin voz para este idioma")
                    Text(estado).font(.caption).foregroundStyle(.secondary)
                }
                Spacer(minLength: 8)
                if let voz, voz.quality == .premium {
                    Image(systemName: "checkmark.seal.fill").foregroundStyle(.green).accessibilityHidden(true)
                }
            }
            if voz?.quality != .premium {
                Text("Para oírla mucho más natural, baja gratis una voz «premium»: Ajustes del \(esteAparato) › Accesibilidad › Leer y hablar › Voces. PinDesk la usa sola en cuanto esté.")
                    .font(.caption).foregroundStyle(.secondary)
            }
            switch personal {
            case .notDetermined:
                Button("Usar mi Voz personal") {
                    AVSpeechSynthesizer.requestPersonalVoiceAuthorization { s in
                        DispatchQueue.main.async {
                            personal = s
                            modelo.objectWillChange.send()
                        }
                    }
                }
                .buttonStyle(.borderless)
            case .authorized:
                Text("Tu Voz personal sale en «Voz de cada idioma», si la tienes grabada.").font(.caption).foregroundStyle(.secondary)
            default:
                EmptyView()
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private var estado: String {
        switch voz?.quality {
        case .premium: "Voz premium de Apple, sin internet"
        case .enhanced: "Voz mejorada de Apple, sin internet"
        default: "Voz básica de Apple, sin internet"
        }
    }
}
