// La raiz en ancho compacto (el iPhone; tambien el iPad en Slide Over o con
// Split View estrecha): en vez de la barra lateral, una barra de pestanas
// abajo como un movil, con las secciones de cada dia (Proyectos, Galeria,
// Tareas, Buscar) y «Más» con las demas (Timeline, Lecciones, Asistente,
// Aparatos y Ajustes), el boton de capturar y los pines abiertos.
//
// Como en Android, Proyectos es la pantalla de entrada (la lista de chats
// con el interruptor Chat · Funciones; el chat se abre encima a pantalla
// entera). La seccion elegida sigue siendo `Navegacion.seccion`: Funciones,
// Buscar, el boton de sincronizar o un enlace la cambian y aqui cambia la
// pestana (y dentro de «Más», la seccion que se ve).

import PixPinCore
import SwiftUI

struct RaizIPhone: View {
    let almacen: Almacen
    let sincro: Sincronizador?
    @ObservedObject private var nav = Navegacion.compartida
    @ObservedObject private var gestor = GestorPinesIPad.compartido
    /// Lo abierto dentro de «Más» (una seccion sin pila propia).
    @State private var caminoMas: [Seccion] = []

    /// Las de «Más», en el orden de la barra lateral del iPad.
    private var deMas: [Seccion] { Seccion.allCases.filter { !Seccion.principalesCompactas.contains($0) } }

    private var pestana: Binding<PestanaCompacta> {
        Binding(get: { PestanaCompacta.de(nav.seccion) }, set: { nueva in
            switch nueva {
            case let .seccion(s): nav.seccion = s
            case .mas:
                // Volver a «Más» deja lo que se viera alli.
                if PestanaCompacta.de(nav.seccion) != .mas { nav.seccion = caminoMas.last }
            }
        })
    }

    var body: some View {
        TabView(selection: pestana) {
            ForEach(Seccion.principalesCompactas) { s in
                NavigationStack {
                    ContenidoSeccion(seccion: s, almacen: almacen, sincro: sincro)
                        // Galeria y Tareas traen su propia cabecera: sin la
                        // barra de navegacion vacia encima.
                        .toolbar(s.traeCabeceraPropia ? .hidden : .automatic, for: .navigationBar)
                }
                .tabItem { Label(s.titulo, systemImage: s.icono) }
                .tag(PestanaCompacta.seccion(s))
            }
            mas
                .tabItem { Label("Más", systemImage: "ellipsis.circle") }
                .tag(PestanaCompacta.mas)
        }
        .onAppear { seguir(nav.seccion) }
        .onChange(of: nav.seccion) { _, s in seguir(s) }
        .onChange(of: caminoMas) { _, camino in
            // Atras dentro de «Más»: la seccion vuelve a ser la lista.
            if PestanaCompacta.de(nav.seccion) == .mas, nav.seccion?.tienePilaPropia != true,
               nav.seccion != camino.last {
                nav.seccion = camino.last
            }
        }
    }

    /// Lleva lo de «Más» a la seccion pedida desde fuera (Funciones, Buscar...).
    private func seguir(_ s: Seccion?) {
        guard PestanaCompacta.de(s) == .mas else { return }
        if let s, !s.tienePilaPropia {
            if caminoMas != [s] { caminoMas = [s] }
        } else if s == nil, !caminoMas.isEmpty {
            caminoMas = []
        }
    }

    // MARK: Más

    /// «Más»: la lista de las demas secciones; las que traen su propia pila
    /// (Ajustes, Aparatos) se ven en su sitio con «‹ Más» encima.
    @ViewBuilder private var mas: some View {
        if let s = nav.seccion, s.tienePilaPropia {
            ContenidoSeccion(seccion: s, almacen: almacen, sincro: sincro)
                .safeAreaInset(edge: .top, spacing: 0) { volverAMas }
        } else {
            NavigationStack(path: $caminoMas) {
                listaMas
                    .navigationDestination(for: Seccion.self) { s in
                        ContenidoSeccion(seccion: s, almacen: almacen, sincro: sincro)
                    }
            }
        }
    }

    private var listaMas: some View {
        List {
            Section {
                ForEach(deMas) { s in
                    if s.tienePilaPropia {
                        Button { nav.seccion = s } label: { filaMas(s, conFlecha: true) }
                            .foregroundStyle(.primary)
                    } else {
                        NavigationLink(value: s) { filaMas(s, conFlecha: false) }
                    }
                }
            }
            Section {
                // Lo que en el iPad va debajo de la barra lateral.
                BotonCapturar()
                Button { gestor.panelAbierto.toggle() } label: {
                    Label("Pines abiertos", systemImage: gestor.pines.isEmpty ? "pin" : "pin.fill")
                }
            }
        }
        .navigationTitle("Más")
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) { BotonPinesAbiertos() }
        }
    }

    private func filaMas(_ s: Seccion, conFlecha: Bool) -> some View {
        HStack {
            Label(s.titulo, systemImage: s.icono)
            if conFlecha {
                Spacer()
                Image(systemName: "chevron.right")
                    .font(.footnote.weight(.semibold))
                    .foregroundStyle(.tertiary)
            }
        }
        .contentShape(Rectangle())
    }

    /// La franja de volver a la lista de «Más» encima de Ajustes o Aparatos.
    private var volverAMas: some View {
        HStack {
            Button { nav.seccion = nil } label: {
                Label("Más", systemImage: "chevron.left")
                    .font(.body.weight(.medium))
            }
            .accessibilityLabel("Volver a Más")
            Spacer()
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 6)
        .background(.bar)
    }
}

extension Seccion {
    /// Las secciones que pintan su propia cabecera (`Cabecera`), sin titulo
    /// de la barra de navegacion.
    var traeCabeceraPropia: Bool { self == .galeria || self == .tareas }
}
