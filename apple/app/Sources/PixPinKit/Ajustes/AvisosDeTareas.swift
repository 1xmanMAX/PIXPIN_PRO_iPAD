// **Avisos de las tareas** en Ajustes (Windows ad70080e, `[avisos]` de
// `pindesk.toml`): el nivel de serie de una tarea con hora (1 tarjeta,
// 2 llamada, 3 escalonado), los minutos de los avisos previos del nivel 3,
// si la llamada final suena con «No molestar» y si la tarjeta suena bajito.
// Lo guarda el nucleo sin tocar lo demas del TOML; el vigia relee al momento.

import PixPinCore
import SwiftUI

struct SeccionAvisosDeTareas: View {
    let nucleo: Nucleo
    @State private var a: AjustesDeAvisos?
    @State private var nuevo = 10

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            LlamadasConLaAppCerrada()
            if let a {
                VStack(alignment: .leading, spacing: 4) {
                    Text(Lengua.t("aviso-ajustes-nivel")).font(.headline)
                    Picker("", selection: Binding(get: { a.predeterminado }, set: { v in cambiar { $0.predeterminado = v } })) {
                        ForEach([UInt8(1), 2, 3], id: \.self) { n in
                            Text(Lengua.t("aviso-nivel-\(n)")).tag(n)
                        }
                    }
                    .pickerStyle(.segmented).labelsHidden()
                    Text(Lengua.t("aviso-ajustes-nivel-ayuda")).font(.caption).foregroundStyle(.secondary)
                }
                VStack(alignment: .leading, spacing: 4) {
                    ForEach(a.antelaciones, id: \.self) { m in
                        HStack {
                            Text(Lengua.t("aviso-ajustes-antes", ["cuanto": AvisosDeTareas.legible(m)]))
                            Spacer()
                            Button {
                                cambiar { $0.antelaciones.removeAll { $0 == m } }
                            } label: { Image(systemName: "minus.circle") }
                                .buttonStyle(.borderless)
                        }
                    }
                    HStack {
                        Stepper(value: $nuevo, in: 1...10_080, step: nuevo < 60 ? 5 : 15) {
                            Text(AvisosDeTareas.legible(UInt32(nuevo)))
                        }
                        Button {
                            let m = UInt32(nuevo)
                            cambiar { if !$0.antelaciones.contains(m) { $0.antelaciones.append(m) } }
                        } label: { Image(systemName: "plus.circle") }
                            .buttonStyle(.borderless)
                    }
                    Text(Lengua.t("aviso-ajustes-antes-ayuda")).font(.caption).foregroundStyle(.secondary)
                }
                Toggle(isOn: Binding(get: { a.sonarConNoMolestar }, set: { v in cambiar { $0.sonarConNoMolestar = v } })) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(Lengua.t("aviso-ajustes-no-molestar"))
                        Text(Lengua.t("aviso-ajustes-no-molestar-ayuda")).font(.caption).foregroundStyle(.secondary)
                    }
                }
                Toggle(isOn: Binding(get: { a.sonido }, set: { v in cambiar { $0.sonido = v } })) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(Lengua.t("aviso-ajustes-sonido"))
                        Text(Lengua.t("aviso-ajustes-sonido-ayuda")).font(.caption).foregroundStyle(.secondary)
                    }
                }
            } else {
                ProgressView().controlSize(.small)
            }
        }
        .task {
            let nucleo = self.nucleo
            a = await Task.detached(priority: .userInitiated) { nucleo.ajustesDeAvisos() }.value
        }
    }

    /// Cambia, guarda y lo dice al vigia (lo previo se vuelve a poner).
    private func cambiar(_ f: (inout AjustesDeAvisos) -> Void) {
        guard var b = a else { return }
        f(&b)
        a = b
        let (nucleo, guardar) = (self.nucleo, b)
        Task.detached(priority: .utility) {
            try? nucleo.guardarAjustesDeAvisos(nuevos: guardar)
            // El vigia relee al oirlo (los previos con las nuevas antelaciones).
            await MainActor.run {
                NotificationCenter.default.post(name: .pixpinTareasCambiadas, object: nil)
            }
        }
    }
}

/// **Si las llamadas suenan con el iPhone bloqueado** y una de prueba: es lo
/// unico que lo dice de verdad.
private struct LlamadasConLaAppCerrada: View {
    @State private var permiso = AlarmaDeLlamada.permiso
    @State private var dicho: String?

    private var estado: String {
        switch permiso {
        case .si: "Suenan como una alarma, también en silencio y con el \(esteAparato) bloqueado."
        case .no: "No tienen permiso: con la app cerrada solo sale una notificación. Dáselo en los ajustes de PinDesk."
        case .sinPreguntar: "Al probarla te pedirá permiso para usar alarmas."
        case .noHay: "Con la app cerrada sale una notificación con el timbre. Como alarma, desde iOS 26."
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("Llamadas con la app cerrada").font(.headline)
            Text(dicho ?? estado).font(.caption).foregroundStyle(.secondary)
            HStack(spacing: 12) {
                Button("Probar en 10 segundos") {
                    Task {
                        let alarma = await AlarmaDeLlamada.probar()
                        permiso = AlarmaDeLlamada.permiso
                        dicho = alarma ? "Bloquea el \(esteAparato) ahora: te llamará en unos segundos."
                            : "Bloquea el \(esteAparato) ahora: saldrá una notificación con el timbre."
                        try? await Task.sleep(for: .seconds(20))
                        dicho = nil
                    }
                }
                if permiso == .no, let ajustes = URL(string: UIApplication.openSettingsURLString) {
                    Button("Abrir Ajustes") { UIApplication.shared.open(ajustes) }
                }
            }
            .buttonStyle(.borderless)
        }
        .onReceive(NotificationCenter.default.publisher(for: UIApplication.willEnterForegroundNotification)) { _ in
            permiso = AlarmaDeLlamada.permiso
        }
    }
}

enum AvisosDeTareas {
    /// «15 min», «4 h», «1 d».
    static func legible(_ m: UInt32) -> String {
        if m >= 1440, m % 1440 == 0 { return "\(m / 1440) \(Lengua.t("aviso-unidad-d"))" }
        if m >= 60, m % 60 == 0 { return "\(m / 60) \(Lengua.t("aviso-unidad-h"))" }
        return "\(m) \(Lengua.t("aviso-unidad-min"))"
    }
}
