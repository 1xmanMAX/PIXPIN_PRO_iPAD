// **Las funciones que uso** en Ajustes (Windows 0.25.9, `[funciones_que_uso]`
// de `pixpinmax.toml`): que funciones se ven en el menu de la barra y en
// Funciones, y por que pantalla se entra. Ocultar no borra nada; lo de
// fondo (recordatorios, horario, sincronizacion, atajos) sigue igual.
// Lo decide el nucleo (`pindesk_store::funciones_que_uso`).

import PixPinCore
import SwiftUI

extension Notification.Name {
    /// Lo elegido en «Funciones que uso» ha cambiado (el menu se rehace).
    static let pixpinFuncionesQueUso = Notification.Name("pixpin.funciones-que-uso")
}

/// Lo elegido, a mano de quien pinta menus: se lee una vez y se rehace al
/// cambiar.
public enum FuncionesQueUso {
    public private(set) nonisolated(unsafe) static var eleccion = EleccionFunciones(apagadas: [], inicio: "chats")

    public static func cargar(_ nucleo: Nucleo?) {
        guard let nucleo else { return }
        eleccion = nucleo.funcionesQueUso()
    }

    static func poner(_ e: EleccionFunciones) {
        eleccion = e
        NotificationCenter.default.post(name: .pixpinFuncionesQueUso, object: nil)
    }

    /// Si la funcion `id` se ve.
    public static func usa(_ id: String) -> Bool { funcionUsada(eleccion: eleccion, id: id) }

    /// **La pantalla de inicio** del iPad y el iPhone para «Al abrir»
    /// (`chats`, `funciones`, `tareas`, `horario`, `timeline`, `lecciones`,
    /// `archivos`), como nombre de `Seccion.deArranque`: el Horario va en
    /// Tareas y los archivos, en Funciones.
    public static var pantallaDeInicio: String {
        switch funcionesInicioEfectivo(eleccion: eleccion) {
        case "horario": "tareas"
        case "archivos": "funciones"
        case let otro: otro
        }
    }

    /// Si el mosaico `nombre` de Funciones se ve.
    public static func mosaico(_ nombre: String) -> Bool {
        funcionMosaicoVisible(eleccion: eleccion, nombre: nombre)
    }
}

struct SeccionFuncionesQueUso: View {
    let nucleo: Nucleo
    @State private var e: EleccionFunciones?

    var body: some View {
        if let e {
            Section {
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 130), spacing: 8)], spacing: 8) { presets(e) }
                    .padding(.vertical, 4)
            } header: {
                Text("Empieza por aquí")
            } footer: {
                Text("Elige uno y luego quita o pon lo que quieras. \(Lengua.t("fqu-nada-se-borra"))")
            }
            Section {
                Picker(Lengua.t("fqu-al-abrir"),
                       selection: Binding(get: { funcionesInicioEfectivo(eleccion: e) },
                                          set: { cambiar(funcionesConInicio(eleccion: e, inicio: $0)) })) {
                    ForEach(funcionesIniciosPosibles(eleccion: e), id: \.self) { i in
                        Text(Lengua.t("fqu-inicio-\(i)")).tag(i)
                    }
                }
            }
            Section(Lengua.t("fqu-funciones")) {
                ForEach(funcionesTodas(), id: \.self) { id in
                    let usada = funcionUsada(eleccion: e, id: id)
                    Toggle(isOn: Binding(get: { usada },
                                         set: { cambiar(funcionesCon(eleccion: e, id: id, encendida: $0)) })) {
                        TituloAjuste(Lengua.t("fqu-f-\(id)"), Lengua.t("fqu-f-\(id)-desc"))
                    }
                    .disabled(usada && !funcionSePuedeApagar(eleccion: e, id: id))
                }
            }
        } else {
            Section {
                ProgressView().frame(maxWidth: .infinity)
                    .task {
                        let nucleo = self.nucleo
                        e = await Task.detached(priority: .userInitiated) { nucleo.funcionesQueUso() }.value
                    }
            }
        }
    }

    @ViewBuilder private func presets(_ e: EleccionFunciones) -> some View {
        ForEach(funcionesPresets(), id: \.self) { p in
            let si = funcionesPresetActual(eleccion: e) == p
            Button { cambiar(funcionesDePreset(preset: p)) } label: {
                HStack(spacing: 6) {
                    Image(systemName: si ? "checkmark.circle.fill" : "circle")
                    Text(Lengua.t("fqu-preset-\(p)")).lineLimit(2).multilineTextAlignment(.leading)
                    Spacer(minLength: 0)
                }
                .font(.subheadline)
                .padding(.horizontal, 10)
                .frame(maxWidth: .infinity, minHeight: 44)
                .foregroundStyle(si ? Paleta.v2.acento : Color.primary)
                .background(si ? Paleta.v2.acento.opacity(0.14) : Color.secondary.opacity(0.1),
                            in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                .contentShape(RoundedRectangle(cornerRadius: 12))
            }
            .buttonStyle(.plain)
            .accessibilityAddTraits(si ? .isSelected : [])
        }
    }

    private func cambiar(_ nueva: EleccionFunciones) {
        e = nueva
        FuncionesQueUso.poner(nueva)
        let nucleo = self.nucleo
        Task.detached(priority: .utility) { try? nucleo.guardarFuncionesQueUso(eleccion: nueva) }
    }
}
