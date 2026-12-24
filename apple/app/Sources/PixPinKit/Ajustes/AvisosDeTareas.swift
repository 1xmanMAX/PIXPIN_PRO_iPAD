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

    /// Que hace cada forma de avisar, dicho para quien no la conoce.
    private static let formas: [(UInt8, String, String)] = [
        (1, "rectangle.topthird.inset.filled", "Un aviso en la pantalla."),
        (2, "phone.fill", "Suena como si te llamaran, también con el \(esteAparato) bloqueado."),
        (3, "chart.bar.fill", "Avisos antes de la hora y, a la hora, una llamada."),
    ]

    var body: some View {
        Section {
            LlamadasConLaAppCerrada()
        } header: {
            Text("Llamadas")
        }
        SeccionDeTonos()
        if let a {
            Section {
                ForEach(Self.formas, id: \.0) { n, icono, ayuda in
                    let si = a.predeterminado == n
                    Button { cambiar { $0.predeterminado = n } } label: {
                        HStack(spacing: 14) {
                            Image(systemName: icono).foregroundStyle(Paleta.v2.acento).frame(width: 26)
                            VStack(alignment: .leading, spacing: 2) {
                                Text(Lengua.t("aviso-nivel-\(n)")).foregroundStyle(Color.primary)
                                Text(ayuda).font(.footnote).foregroundStyle(.secondary)
                                    .fixedSize(horizontal: false, vertical: true)
                            }
                            Spacer(minLength: 0)
                            if si { Image(systemName: "checkmark").fontWeight(.semibold).foregroundStyle(Paleta.v2.acento) }
                        }
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityAddTraits(si ? .isSelected : [])
                }
            } header: {
                Text("Cómo avisa una tarea con hora")
            } footer: {
                Text("Es lo que se pone de entrada. En cada tarea puedes elegir otra forma.")
            }
            if a.predeterminado == 3 { antes(a) }
            Section {
                Toggle(isOn: Binding(get: { a.sonarConNoMolestar }, set: { v in cambiar { $0.sonarConNoMolestar = v } })) {
                    TituloAjuste(Lengua.t("aviso-ajustes-no-molestar"), Lengua.t("aviso-ajustes-no-molestar-ayuda"))
                }
                Toggle(isOn: Binding(get: { a.sonido }, set: { v in cambiar { $0.sonido = v } })) {
                    TituloAjuste(Lengua.t("aviso-ajustes-sonido"), Lengua.t("aviso-ajustes-sonido-ayuda"))
                }
            } header: {
                Text("Sonido")
            }
        } else {
            Section {
                ProgressView().frame(maxWidth: .infinity)
                    .task {
                        let nucleo = self.nucleo
                        a = await Task.detached(priority: .userInitiated) { nucleo.ajustesDeAvisos() }.value
                    }
            }
        }
    }

    /// Los avisos de antes: deslizar quita uno; «+» anade el de la rueda.
    private func antes(_ a: AjustesDeAvisos) -> some View {
        Section {
            ForEach(a.antelaciones, id: \.self) { m in
                HStack {
                    Text(Lengua.t("aviso-ajustes-antes", ["cuanto": AvisosDeTareas.legible(m)]))
                    Spacer()
                    Button { cambiar { $0.antelaciones.removeAll { $0 == m } } } label: {
                        Image(systemName: "minus.circle.fill").foregroundStyle(.red)
                    }
                    .buttonStyle(.borderless)
                    .accessibilityLabel("Quitar")
                }
            }
            Stepper(value: $nuevo, in: 5 ... 10_080, step: nuevo < 60 ? 5 : 15) {
                Button {
                    let m = UInt32(nuevo)
                    cambiar { if !$0.antelaciones.contains(m) { $0.antelaciones.append(m) } }
                } label: {
                    Label("Añadir \(AvisosDeTareas.legible(UInt32(nuevo))) antes", systemImage: "plus.circle.fill")
                }
                .buttonStyle(.borderless)
            }
        } header: {
            Text("Avisos antes de la hora")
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
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 14) {
                Image(systemName: permiso == .si ? "checkmark.circle.fill" : permiso == .no ? "exclamationmark.triangle.fill" : "phone.arrow.down.left.fill")
                    .font(.title2)
                    .foregroundStyle(permiso == .si ? Color.green : permiso == .no ? Color.orange : Paleta.v2.acento)
                    .frame(width: 26)
                VStack(alignment: .leading, spacing: 2) {
                    Text(permiso == .si ? "Listas" : permiso == .no ? "Falta el permiso" : "Pruébalas")
                    Text(dicho ?? estado).font(.footnote).foregroundStyle(.secondary)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
            HStack(spacing: 10) {
                Button {
                    Task {
                        let alarma = await AlarmaDeLlamada.probar()
                        permiso = AlarmaDeLlamada.permiso
                        dicho = alarma ? "Bloquea el \(esteAparato) ahora: te llamará en unos segundos."
                            : "Bloquea el \(esteAparato) ahora: saldrá una notificación con el timbre."
                        try? await Task.sleep(for: .seconds(20))
                        dicho = nil
                    }
                } label: {
                    HStack(spacing: 8) {
                        Image(systemName: "phone.fill")
                        Text("Llámame en 10 segundos")
                    }
                    .foregroundStyle(Color.white)
                    .frame(maxWidth: .infinity)
                }
                .buttonStyle(.borderedProminent)
                .tint(.green)
                if permiso == .no, let ajustes = URL(string: UIApplication.openSettingsURLString) {
                    Button("Dar permiso") { UIApplication.shared.open(ajustes) }.buttonStyle(.bordered)
                }
            }
            .controlSize(.large)
        }
        .padding(.vertical, 4)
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
