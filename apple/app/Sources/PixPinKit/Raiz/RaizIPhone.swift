// La raiz en ancho compacto (el iPhone; tambien el iPad en Slide Over o con
// Split View estrecha), **como Android**: sin barra de pestanas. La
// pantalla principal (`VistaProyectos`: el interruptor Chat · Funciones,
// la lupa, Ajustes y Sincronizar arriba, la lista o Funciones, el «+»
// abajo) y, empujado encima con su «‹» para volver, el chat abierto o la
// funcion elegida (Tareas, Galeria, Timeline, Lecciones). Ajustes y
// Aparatos traen su propia pila: salen en una hoja.
//
// La pila sale de `Navegacion` (`PasoPrincipal.camino`): Buscar, Tareas, un
// enlace o el arranque cambian el chat o la seccion y aqui se empuja; al
// volver atras se pone otra vez (`PasoPrincipal.estado`).

import PixPinCore
import SwiftUI

struct RaizIPhone: View {
    let almacen: Almacen
    let sincro: Sincronizador?
    @ObservedObject private var nav = Navegacion.compartida
    @ObservedObject private var apariencia = AparienciaDeLaApp.compartida

    /// La pila, sacada del estado de la navegacion (y al reves al volver).
    private var camino: Binding<[PasoPrincipal]> {
        Binding(get: { PasoPrincipal.camino(seccion: nav.seccion, chat: nav.chatAbierto) }, set: { nuevo in
            let e = PasoPrincipal.estado(de: nuevo)
            if nav.chatAbierto != e.chat { nav.chatAbierto = e.chat }
            // Ajustes o Aparatos en su hoja no son de la pila: se quedan.
            if nav.seccion?.tienePilaPropia != true, (nav.seccion ?? .proyectos) != e.seccion {
                nav.seccion = e.seccion
            }
        })
    }

    /// Ajustes o Aparatos, en su hoja.
    private var hoja: Binding<Seccion?> {
        Binding(get: { nav.seccion?.tienePilaPropia == true ? nav.seccion : nil }, set: { s in
            if s == nil, nav.seccion?.tienePilaPropia == true { nav.seccion = .proyectos }
        })
    }

    var body: some View {
        NavigationStack(path: camino) {
            VistaProyectos(almacen: almacen, sincro: sincro)
                .toolbar(.hidden, for: .navigationBar)
                // Sin barra, el gesto del borde para volver lo enciende esto.
                .gestoDeVolverConBarraEscondida()
                .navigationDestination(for: PasoPrincipal.self) { paso in
                    destino(paso)
                }
        }
        .sheet(item: hoja) { s in
            ContenidoSeccion(seccion: s, almacen: almacen, sincro: sincro)
                .presentationDragIndicator(.visible)
                .presentationDetents([.large])
        }
    }

    @ViewBuilder private func destino(_ paso: PasoPrincipal) -> some View {
        switch paso {
        case let .chat(id):
            ChatEmpujado(almacen: almacen, chat: id) { nav.chatAbierto = nil }
        case let .seccion(s):
            if s.traeCabeceraPropia {
                // El «‹» dentro de su cabecera, en la fila del titulo; sin la
                // barra del sistema ni el titulo repetido.
                ContenidoSeccion(seccion: s, almacen: almacen, sincro: sincro)
                    .conCabeceraEnLaPila(volver: volverUno)
                    .cuando(s == .tareas && apariencia.sencilla) {
                        $0.modifier(ConIconosAbajo(iconos: IconosDeLaApp.todos(.tareas, almacen: almacen)))
                    }
            } else {
                ContenidoSeccion(seccion: s, almacen: almacen, sincro: sincro)
                    .navigationTitle(s.titulo)
                    .navigationBarTitleDisplayMode(.inline)
            }
        }
    }

    /// Quita la pantalla de arriba de la pila (el «‹» de su cabecera).
    private func volverUno() {
        camino.wrappedValue = Array(camino.wrappedValue.dropLast())
    }
}

/// **El chat a pantalla entera** (iPhone): sobre su papel, con su propia
/// cabecera (la flecha de volver en cristal), sin la barra de navegacion.
struct ChatEmpujado: View {
    @ObservedObject var almacen: Almacen
    let chat: String
    let volver: () -> Void

    var body: some View {
        ZStack {
            PapelChat().ignoresSafeArea()
            if almacen.chats.isEmpty || almacen.chats.contains(where: { $0.id == chat }) {
                EntornoDelChat(almacen: almacen, chat: chat, alVolver: volver)
                    .id(chat)
            } else {
                PildoraDelPapel(texto: "Este chat ya no está")
            }
        }
        .toolbar(.hidden, for: .navigationBar)
        // Deslizar desde el borde izquierdo vuelve a la lista: el gesto del
        // sistema, encendido aunque la barra este escondida.
        .gestoDeVolverConBarraEscondida()
    }
}

extension Seccion {
    /// Las secciones que pintan su propia cabecera (`Cabecera`): empujadas,
    /// sin la barra de navegacion del sistema; el «‹» va en su cabecera
    /// (`conCabeceraEnLaPila`). Son todas las de Funciones (Tareas, con el
    /// Horario dentro; Galeria; Timeline; Lecciones) y Buscar.
    var traeCabeceraPropia: Bool { seEmpuja || self == .buscar }
}
