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
        VStack(alignment: .leading, spacing: 12) {
            if let e {
                Text(Lengua.t("fqu-desc")).font(.caption).foregroundStyle(.secondary)
                // En una fila si cabe; si no (el movil), en dos columnas.
                ViewThatFits(in: .horizontal) {
                    HStack { presets(e) }
                    LazyVGrid(columns: [GridItem(.flexible(), alignment: .leading),
                                        GridItem(.flexible(), alignment: .leading)], alignment: .leading) {
                        presets(e)
                    }
                }
                Picker(Lengua.t("fqu-al-abrir"),
                       selection: Binding(get: { funcionesInicioEfectivo(eleccion: e) },
                                          set: { cambiar(funcionesConInicio(eleccion: e, inicio: $0)) })) {
                    ForEach(funcionesIniciosPosibles(eleccion: e), id: \.self) { i in
                        Text(Lengua.t("fqu-inicio-\(i)")).tag(i)
                    }
                }
                Text(Lengua.t("fqu-funciones")).font(.headline)
                ForEach(funcionesTodas(), id: \.self) { id in
                    let usada = funcionUsada(eleccion: e, id: id)
                    Toggle(isOn: Binding(get: { usada },
                                         set: { cambiar(funcionesCon(eleccion: e, id: id, encendida: $0)) })) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(Lengua.t("fqu-f-\(id)"))
                            Text(Lengua.t("fqu-f-\(id)-desc")).font(.caption).foregroundStyle(.secondary)
                        }
                    }
                    .disabled(usada && !funcionSePuedeApagar(eleccion: e, id: id))
                }
                Text(Lengua.t("fqu-nada-se-borra")).font(.caption).foregroundStyle(.secondary)
            } else {
                ProgressView().controlSize(.small)
            }
        }
        .task {
            let nucleo = self.nucleo
            e = await Task.detached(priority: .userInitiated) { nucleo.funcionesQueUso() }.value
        }
    }

    @ViewBuilder private func presets(_ e: EleccionFunciones) -> some View {
        ForEach(funcionesPresets(), id: \.self) { p in
            Button(Lengua.t("fqu-preset-\(p)")) { cambiar(funcionesDePreset(preset: p)) }
                .buttonStyle(.bordered)
                .lineLimit(2)
                .tint(funcionesPresetActual(eleccion: e) == p ? Color.accentColor : nil)
        }
    }

    private func cambiar(_ nueva: EleccionFunciones) {
        e = nueva
        FuncionesQueUso.poner(nueva)
        let nucleo = self.nucleo
        Task.detached(priority: .utility) { try? nucleo.guardarFuncionesQueUso(eleccion: nueva) }
    }
}
