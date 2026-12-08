// **El chat «Ejemplos»** (Windows 2b6d7949 y e0dbf346, Android 39b7c616,
// Mac 130eea2): recien instalado, un chat con un ejemplo de cada cosa que
// PinDesk abre (PDF, Word, Excel, PowerPoint, Markdown, DXF, IFC, XER, audio,
// video y un lienzo), el saludo, las tareas y una nota. Lo crea el nucleo
// (`Nucleo.crearEjemplos`, una vez por aparato y solo sin mas chats); aqui
// se abre delante.

import Foundation
import PixPinCore

@MainActor
public enum ChatDeEjemplos {
    /// Al arrancar: si toca, lo crea fuera del hilo principal y lo abre.
    public static func crearSiToca(almacen: Almacen) {
        let (nucleo, locale) = (almacen.nucleo, Lengua.locale.identifier)
        Task {
            let chat = await Task.detached(priority: .utility) { nucleo.crearEjemplos(locale: locale) }.value
            guard let chat else { return }
            await almacen.cargarChats()
            Navegacion.compartida.irAlChat(chat)
        }
    }
}
