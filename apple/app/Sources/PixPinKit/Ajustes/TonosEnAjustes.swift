// Elegir el tono de los avisos, el timbre de las llamadas y la vibracion
// (Ajustes › Recordatorios): tocar uno lo elige y suena.

import SwiftUI

struct SeccionDeTonos: View {
    @AppStorage(TonoDeAviso.clave) private var tono = TonoDeAviso.pindesk.rawValue
    @AppStorage(TonoDeAviso.claveVibrar) private var vibrar = true
    @AppStorage(TimbreDeLlamada.clave) private var timbre = TimbreDeLlamada.pindesk.rawValue
    @State private var prueba: ReproductorDePrueba?

    var body: some View {
        Section {
            ForEach(TonoDeAviso.allCases) { t in
                fila(t.nombre, t.explica, elegido: tono == t.rawValue) {
                    prueba = nil
                    tono = t.rawValue
                    t.sonar(vibrando: vibrar)
                    Recordatorios.compartido.volverAPonerlos()
                }
            }
            Toggle(isOn: $vibrar) {
                TituloAjuste("Vibrar con el ritmo del tono", "Con PinDesk abierto. Cerrado, la vibración la pone el \(esteAparato).")
            }
        } header: {
            Text("Tono de los avisos")
        }
        Section {
            ForEach(TimbreDeLlamada.allCases) { t in
                fila(t.nombre, nil, elegido: timbre == t.rawValue) {
                    timbre = t.rawValue
                    prueba = ReproductorDePrueba(t)
                }
            }
        } header: {
            Text("Timbre de las llamadas")
        }
        .onDisappear { prueba = nil }
    }

    private func fila(_ nombre: String, _ explica: String?, elegido: Bool, _ accion: @escaping () -> Void) -> some View {
        Button(action: accion) {
            HStack(spacing: 14) {
                Image(systemName: "speaker.wave.2.fill").foregroundStyle(elegido ? Paleta.v2.acento : Color.secondary).frame(width: 26)
                VStack(alignment: .leading, spacing: 2) {
                    Text(nombre).foregroundStyle(Color.primary)
                    if let explica { Text(explica).font(.footnote).foregroundStyle(.secondary) }
                }
                Spacer(minLength: 0)
                if elegido { Image(systemName: "checkmark").fontWeight(.semibold).foregroundStyle(Paleta.v2.acento) }
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(elegido ? .isSelected : [])
    }
}
