// La barra de arriba del chat «Asistente» (Windows, 17-oct): la pastilla
// del modelo (Claude Haiku / DeepSeek: sin modelo local desde el 27-oct-2026,
// como Windows), que cambia el MISMO ajuste
// que Ajustes → Asistente → Motor, al instante; y «+ Nuevo chat» (la
// «Conversación nueva» de Windows, 22 y 23-oct, siempre a la vista), una
// nota del asistente que corta el contexto que se le manda (lo de antes
// sigue a la vista y viaja como siempre); y «Borrar chat», que vacia el
// chat «Asistente» (sus mensajes y sus adjuntos) tras preguntar.

import PixPinCore
import SwiftUI
import UIKit

struct CabeceraDelAsistente: View {
    let almacen: Almacen
    let chat: String
    /// Una sola pastilla con quien contesta y, dentro, el resto (las
    /// apariencias nuevas; hablar va en la caja).
    var compacta = false
    @State private var motor = ""
    @State private var preguntarBorrar = false
    /// Lo que eligio Jev para el ultimo pedido («Claude Sonnet · Jev»,
    /// Windows e51da39), mientras dure.
    @State private var rotuloJev: String?

    static let motores: [(id: String, nombre: String)] = [("claude", "Claude Haiku"), ("deepseek", "DeepSeek")]
    /// La de Apple, delante, si este aparato la tiene.
    static var ofrecidos: [(id: String, nombre: String)] {
        (EstadoDeLaIaDeApple.hay ? [(QuienContesta.apple, "Apple")] : []) + motores
    }

    static func nombre(de motor: String) -> String {
        motor == QuienContesta.apple ? "Apple" : motores.first { $0.id == motor }?.nombre ?? "Claude Haiku"
    }

    var body: some View {
        // «+ Nuevo chat» siempre a la vista y pegado a la derecha (Windows,
        // 23-oct: «el asistente no tiene un boton de nuevo chat»), y a su
        // izquierda la pastilla del modelo. Sin sitio, solo el «+».
        HStack(spacing: 8) {
            Menu {
                if compacta { Section("Quién contesta") { listaDeMotores } } else { listaDeMotores }
                if compacta {
                    Button(action: nueva) { Label("Nuevo chat", systemImage: "plus") }
                    Button(role: .destructive) { preguntarBorrar = true } label: { Label("Borrar chat", systemImage: "trash") }
                }
            } label: {
                Label(rotuloJev ?? Self.nombre(de: motor), systemImage: "sparkles")
                    .font(.caption)
                    .padding(.horizontal, 8).padding(.vertical, 3)
                    .background(Color.accentColor.opacity(0.15), in: Capsule())
            }
            .menuStyle(.button)
            .buttonStyle(.borderless)
            .fixedSize()
            .help("Quién contesta (el mismo ajuste que Ajustes → Asistente)")
            if !compacta {
            // Hablar de viva voz: contesta hablando.
            Button { AgenteGlobal.compartido.conversar() } label: {
                Image(systemName: "waveform").font(.caption).padding(.horizontal, 8).padding(.vertical, 3)
                    .background(Color.accentColor.opacity(0.15), in: Capsule())
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Hablar con el asistente")
            ViewThatFits(in: .horizontal) {
                botonNuevo(conRotulo: true)
                botonNuevo(conRotulo: false)
            }
            Button(role: .destructive) {
                preguntarBorrar = true
            } label: {
                Label("Borrar chat", systemImage: "trash")
                    .font(.caption)
            }
            .buttonStyle(.borderless)
            .help("Borra todos los mensajes del chat «Asistente»")
            }
        }
        .confirmationDialog("Borrar chat", isPresented: $preguntarBorrar, titleVisibility: .visible) {
            Button("Borrar chat", role: .destructive) { borrarChat() }
        } message: {
            Text("Se borran todos los mensajes del chat «Asistente» (los adjuntos con ellos). ¿Seguir?")
        }
        // Una isla a la derecha, como los botones de arriba: una franja entera
        // cruzaba la pantalla y en el iPad asomaba por detras de la lista.
        .padding(.horizontal, 10).padding(.vertical, 5)
        .background(compacta ? .clear : Paleta.chat.cabecera, in: Capsule())
        .frame(maxWidth: .infinity, alignment: compacta ? .center : .trailing)
        .padding(.horizontal, 12).padding(.vertical, 4)
        .task {
            // Vacio (o el `local` de antes): la nube que tenga clave, como al
            // contestar (`iaQueMotor`).
            let id = (try? almacen.nucleo.ajustes().asistenteMotor) ?? ""
            motor = await Task.detached(priority: .utility) { QuienContesta.elegido(id) }.value
            // El modelo que eligio Jev se mira cada poco (es leer memoria).
            while !Task.isCancelled {
                rotuloJev = jevRotuloDelModelo(chat: chat) ?? jevRotuloDelModelo(chat: "")
                try? await Task.sleep(nanoseconds: 4_000_000_000)
            }
        }
    }

    /// «+ Nuevo chat» (`asistente-nuevo-chat`): una «Conversación nueva»,
    /// lo mismo que la entrada del menu.
    private func botonNuevo(conRotulo: Bool) -> some View {
        Button {
            nueva()
        } label: {
            Group {
                if conRotulo {
                    Label("Nuevo chat", systemImage: "plus")
                } else {
                    Image(systemName: "plus")
                }
            }
            .font(.caption)
            .padding(.horizontal, 8).padding(.vertical, 3)
            .background(Color.accentColor.opacity(0.15), in: Capsule())
        }
        .buttonStyle(.plain)
        .fixedSize()
        .help("Conversación nueva: lo de arriba ya no se le manda al asistente")
    }

    private var listaDeMotores: some View {
        ForEach(Self.ofrecidos, id: \.id) { m in
            Button {
                elegir(m.id)
            } label: {
                if m.id == motor { Label(m.nombre, systemImage: "checkmark") } else { Text(m.nombre) }
            }
        }
    }

    private func elegir(_ nuevo: String) {
        guard var a = try? almacen.nucleo.ajustes() else { return }
        a.asistenteMotor = nuevo
        do {
            try almacen.nucleo.guardarAjustes(nuevos: a)
            motor = nuevo
        } catch {
            CabeceraDelAsistente.pitar()
        }
    }

    private func nueva() {
        let (nucleo, chat) = (almacen.nucleo, chat)
        Task {
            guard let m = try? await Task.detached(operation: { try nucleo.iaConversacionNueva(chat: chat) }).value
            else { return CabeceraDelAsistente.pitar() }
            almacen.anadir([m], en: chat)
            NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
        }
    }

    /// **Vacia el chat** (`Accion::BorrarChat` de Windows): para lo que este
    /// contestando y borra todos sus mensajes salvo los del sistema
    /// (`auto-…`), con su marca para que no vuelvan al sincronizar.
    private func borrarChat() {
        let (nucleo, chat) = (almacen.nucleo, chat)
        AsistenteEnElChat.compartido.parar(chat)
        Task {
            let ids = await Task.detached(priority: .userInitiated) { CabeceraDelAsistente.idsParaBorrar(nucleo, chat) }.value
            guard !ids.isEmpty else { return }
            await almacen.borrar(mensajes: ids, en: chat)
            await almacen.abrir(chat: chat)
        }
    }

    /// Todos los mensajes del chat menos los del sistema.
    nonisolated static func idsParaBorrar(_ nucleo: Nucleo, _ chat: String) -> [String] {
        var ids: [String] = []
        var desde: UInt64 = 0
        while let p = try? nucleo.mensajes(chat: chat, desde: desde, cuantos: 500), !p.mensajes.isEmpty {
            ids += sinLosDelSistema(p.mensajes.map(\.id))
            desde += UInt64(p.mensajes.count)
            if desde >= p.total { break }
        }
        return ids
    }

    /// Los de sistema (`cuaderno::es_de_sistema`) no se borran.
    nonisolated static func sinLosDelSistema(_ ids: [String]) -> [String] {
        ids.filter { !$0.hasPrefix("auto-") }
    }

    /// El «beep» del Mac: en el iPad, la vibracion de error.
    static func pitar() {
        UINotificationFeedbackGenerator().notificationOccurred(.error)
    }
}
