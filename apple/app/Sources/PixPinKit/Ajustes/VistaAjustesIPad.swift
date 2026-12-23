// **Ajustes** del iPad y el iPhone: una **portada por temas** con su icono y
// lo que hay dentro, pantallas pequenas (`PantallasDeAjustes.swift`) y un
// **buscador** que lleva a cada ajuste. Las filas (`FilasAjustes`) son las de
// la ventana de Ajustes de Windows y del Mac.
//
// Cada cambio se guarda al momento (en la cola del `ModeloAjustes`, el mismo
// que usa Aparatos) y se puede deshacer (⌘Z, hasta 100 pasos). «Volver a
// fábrica» va al final de cada pantalla, y el de todo, en Avanzado.
//
// Lo de Windows y el Mac que aqui no sale: la captura de pantalla (iOS no
// deja capturar otras apps), los atajos globales, «Abrir al iniciar sesion»
// y las apps predeterminadas.

import PixPinCore
import SwiftUI
import UIKit

public struct VistaAjustesIPad: View {
    let almacen: Almacen
    let sincro: Sincronizador?

    public init(almacen: Almacen, sincro: Sincronizador?) {
        self.almacen = almacen
        self.sincro = sincro
    }

    public var body: some View {
        CuerpoAjustes(modelo: ModeloAjustes.compartido(nucleo: almacen.nucleo, sincro: sincro), sincro: sincro)
            .onAppear { FilasAjustes.almacen = almacen }
    }
}

struct CuerpoAjustes: View {
    @ObservedObject var modelo: ModeloAjustes
    let sincro: Sincronizador?
    @State private var busqueda = ""
    @State private var camino: [RutaDeAjustes] = Self.deArranque
    @Environment(\.isPresented) private var enHoja
    @Environment(\.dismiss) private var cerrar

    /// `-PixPinSeccion ajustes -PixPinModo voz`: las fotos de cada pantalla.
    private static var deArranque: [RutaDeAjustes] {
        guard UserDefaults.standard.string(forKey: "PixPinSeccion") == "ajustes",
              let p = UserDefaults.standard.string(forKey: "PixPinModo").flatMap(PantallaAjustes.init(rawValue:)) else { return [] }
        return [RutaDeAjustes(pantalla: p)]
    }

    private var buscando: Bool { !busqueda.trimmingCharacters(in: .whitespaces).isEmpty }

    var body: some View {
        NavigationStack(path: $camino) {
            List {
                if let error = modelo.error {
                    Section { Label(error, systemImage: "exclamationmark.triangle").foregroundStyle(.red) }
                }
                if buscando {
                    resultados
                } else {
                    portada
                }
            }
            .listStyle(.insetGrouped)
            .navigationTitle(Lengua.t("comando-abrir-ajustes"))
            .searchable(text: $busqueda, placement: .navigationBarDrawer(displayMode: .always), prompt: "Buscar un ajuste…")
            .toolbar {
                if enHoja {
                    ToolbarItem(placement: .confirmationAction) { Button("Listo") { cerrar() } }
                }
            }
            .navigationDestination(for: RutaDeAjustes.self) { r in
                PantallaDeAjustes(ruta: r, modelo: modelo, sincro: sincro)
            }
        }
        // Se relee al entrar: el asistente y Aparatos tambien escriben el TOML.
        .task { await modelo.cargar() }
    }

    // MARK: La portada

    @ViewBuilder private var portada: some View {
        Section {
            NavigationLink(value: RutaDeAjustes(pantalla: .aparato)) { FilaDelAparato(sincro: sincro) }
        }
        ForEach(PantallaAjustes.portada, id: \.self) { bloque in
            Section {
                ForEach(bloque) { p in
                    NavigationLink(value: RutaDeAjustes(pantalla: p)) {
                        FilaDePortada(titulo: p.titulo, resumen: p.resumen, icono: p.icono, color: p.color)
                    }
                }
            }
        }
    }

    // MARK: Buscar

    /// Lo encontrado, con el camino de cada uno. Lo sencillo se cambia aqui
    /// mismo; lo demas lleva a su pantalla.
    @ViewBuilder private var resultados: some View {
        let lista = FilasAjustes.buscar(busqueda)
        if lista.isEmpty {
            Section { ContentUnavailableView.search(text: busqueda) }
        } else {
            Section {
                ForEach(lista) { f in
                    if let r = PantallaAjustes.donde(f.id) {
                        NavigationLink(value: r) {
                            FilaDePortada(titulo: f.titulo.isEmpty ? f.grupo : f.titulo,
                                          resumen: [r.pantalla.titulo, r.dentro].compactMap { $0 }.joined(separator: " › "),
                                          icono: r.pantalla.icono, color: r.pantalla.color)
                        }
                    }
                }
            }
        }
    }
}

/// El icono de color, el titulo y lo que hay dentro.
struct FilaDePortada: View {
    let titulo: String
    let resumen: String
    let icono: String
    let color: Color

    var body: some View {
        HStack(spacing: 14) {
            IconoDeAjuste(icono: icono, color: color)
            VStack(alignment: .leading, spacing: 1) {
                Text(titulo)
                Text(resumen).font(.footnote).foregroundStyle(.secondary).lineLimit(1)
            }
        }
        .padding(.vertical, 3)
        .accessibilityElement(children: .combine)
    }
}

/// El cuadrito redondeado de color con su simbolo en blanco.
struct IconoDeAjuste: View {
    let icono: String
    let color: Color
    var lado: CGFloat = 32

    var body: some View {
        Image(systemName: icono)
            .font(.system(size: lado * 0.5, weight: .semibold))
            .foregroundStyle(.white)
            .frame(width: lado, height: lado)
            .background(color.gradient, in: RoundedRectangle(cornerRadius: lado * 0.25, style: .continuous))
            .accessibilityHidden(true)
    }
}

/// Lo primero de la portada: este aparato, con su nombre.
private struct FilaDelAparato: View {
    let sincro: Sincronizador?

    var body: some View {
        if let sincro { ConNombre(sincro: sincro) } else { fila(nombreDeEsteAparato()) }
    }

    private struct ConNombre: View {
        @ObservedObject var sincro: Sincronizador
        var body: some View {
            FilaDelAparato(sincro: nil).fila(sincro.aparato?.nombre ?? nombreDeEsteAparato())
                .task { if sincro.aparato == nil { await sincro.refrescar() } }
        }
    }

    fileprivate func fila(_ nombre: String) -> some View {
        HStack(spacing: 14) {
            IconoDeAjuste(icono: PantallaAjustes.aparato.icono, color: PantallaAjustes.aparato.color, lado: 52)
            VStack(alignment: .leading, spacing: 2) {
                Text(nombre).font(.title3.weight(.semibold)).lineLimit(1)
                Text(PantallaAjustes.aparato.resumen).font(.footnote).foregroundStyle(.secondary)
            }
        }
        .padding(.vertical, 4)
        .accessibilityElement(children: .combine)
    }
}

// MARK: - Cada pantalla

/// **La pantalla de un tema** (o una de las de dentro): sus grupos, las lineas
/// a lo menos usado y, si algo no esta como viene, volver a fabrica.
struct PantallaDeAjustes: View {
    let ruta: RutaDeAjustes
    @ObservedObject var modelo: ModeloAjustes
    let sincro: Sincronizador?
    @State private var restaurando = false
    @State private var restaurandoTodo = false
    /// La fila que se buscaba, tenida un momento.
    @State private var senalada: String?

    private var pantalla: PantallaAjustes { ruta.pantalla }
    private var grupoDeDentro: GrupoDeAjustes? {
        ruta.dentro.flatMap { d in pantalla.grupos.first { $0.titulo == d } }
    }

    /// Lo de esta pantalla, para volverlo a fabrica.
    private var suyas: [FilaAjuste] {
        grupoDeDentro.map { pantalla.filas(de: $0) } ?? pantalla.filas
    }

    var body: some View {
        ScrollViewReader { lector in
            Form {
                if let g = grupoDeDentro {
                    contenido(g, conTitulo: false)
                } else {
                    propio
                    ForEach(Array(pantalla.grupos.enumerated()), id: \.offset) { _, g in
                        if g.aparte == nil { contenido(g, conTitulo: true) }
                    }
                    masCosas
                }
                deFabrica
            }
            .formStyle(.grouped)
            .disabled(!modelo.cargado)
            .task {
                guard let f = ruta.fila else { return }
                try? await Task.sleep(for: .milliseconds(350))
                withAnimation { lector.scrollTo(f, anchor: .center) }
                withAnimation { senalada = f }
                try? await Task.sleep(for: .seconds(1.6))
                withAnimation(.easeOut(duration: 0.6)) { senalada = nil }
            }
        }
        .navigationTitle(ruta.dentro ?? pantalla.titulo)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            if modelo.sePuedeDeshacer {
                ToolbarItem(placement: .primaryAction) {
                    Button { modelo.deshacer() } label: {
                        Label(Lengua.t("bandeja2-deshacer"), systemImage: "arrow.uturn.backward")
                    }
                    .keyboardShortcut("z", modifiers: .command)
                }
            }
        }
    }

    // MARK: Lo de dentro

    /// Lo que cada tema pinta a su manera.
    @ViewBuilder private var propio: some View {
        switch pantalla {
        case .aparato:
            if let sincro { SeccionNombreAjustes(sincro: sincro) }
        case .recordatorios: SeccionAvisosDeTareas(nucleo: modelo.nucleo)
        case .funciones: SeccionFuncionesQueUso(nucleo: modelo.nucleo)
        default: EmptyView()
        }
    }

    @ViewBuilder private func contenido(_ g: GrupoDeAjustes, conTitulo: Bool) -> some View {
        let filas = visibles(pantalla.filas(de: g))
        if g.porGrupos {
            let titulos = filas.reduce(into: [String]()) { v, f in if !v.contains(f.grupo) { v.append(f.grupo) } }
            ForEach(titulos, id: \.self) { t in
                Section(filas.first?.grupo == t ? "" : t) { ForEach(filas.filter { $0.grupo == t }) { fila($0) } }
            }
        } else {
            Section {
                ForEach(filas) { fila($0) }
            } header: {
                if conTitulo, let t = g.titulo { Text(t) }
            } footer: {
                if let pie = g.pie { Text(pie) }
            }
        }
    }

    /// Con el iman apagado, lo suyo sobra.
    private func visibles(_ filas: [FilaAjuste]) -> [FilaAjuste] {
        modelo.organizarActual.imanActivo ? filas : filas.filter { !$0.id.hasPrefix("iman-") }
    }

    private func fila(_ f: FilaAjuste) -> some View {
        FilaAjusteIPad(fila: f, modelo: modelo)
            .id(f.id)
            .listRowBackground(senalada == f.id ? Paleta.v2.acento.opacity(0.18) : nil)
    }

    /// Las lineas que llevan a las pantallas de dentro, juntas.
    @ViewBuilder private var masCosas: some View {
        let aparte = pantalla.grupos.filter { $0.aparte != nil }
        if !aparte.isEmpty {
            Section {
                ForEach(aparte, id: \.titulo) { g in
                    NavigationLink(value: RutaDeAjustes(pantalla: pantalla, dentro: g.titulo)) {
                        Label(g.titulo ?? "", systemImage: g.aparte ?? "chevron.right")
                    }
                }
            }
        }
    }

    // MARK: Volver a fabrica

    @ViewBuilder private var deFabrica: some View {
        if FilasAjustes.hayCambios(suyas, modelo) {
            Section {
                Button("Volver a los valores de fábrica") { restaurando = true }
                    .confirmationDialog("¿Volver a como viene PinDesk?", isPresented: $restaurando, titleVisibility: .visible) {
                        Button("Volver a fábrica", role: .destructive) { FilasAjustes.restablecer(suyas, modelo) }
                        Button(Lengua.t("chat-cancelar-caja"), role: .cancel) {}
                    } message: {
                        Text("Solo lo de esta pantalla. Se puede deshacer.")
                    }
            }
        }
        if pantalla == .avanzado {
            Section {
                Button("Restablecer todos los ajustes", role: .destructive) { restaurandoTodo = true }
                    .disabled(!FilasAjustes.hayCambios(FilasAjustes.todas, modelo))
                    .confirmationDialog("¿Restablecer todos los ajustes?", isPresented: $restaurandoTodo, titleVisibility: .visible) {
                        Button("Restablecer", role: .destructive) {
                            for s in SeccionAjustes.allCases { FilasAjustes.restablecer(s, modelo) }
                        }
                        Button(Lengua.t("chat-cancelar-caja"), role: .cancel) {}
                    } message: {
                        Text("Tus chats, notas y archivos no se tocan.")
                    }
            } footer: {
                Text("Tus chats, notas y archivos no se tocan.")
            }
        }
    }
}

/// Una fila: el titulo con su explicacion y el control de su clase, siempre a
/// la derecha si cabe. Mantener pulsado: «Volver al valor de fábrica».
struct FilaAjusteIPad: View {
    let fila: FilaAjuste
    @ObservedObject var modelo: ModeloAjustes

    /// Los controles propios que son un solo valor: van a la derecha.
    private static let enLinea: Set<String> = ["idioma", "escala", "version"]

    private var titulo: TituloAjuste { TituloAjuste(fila.titulo, fila.ayuda, entera: fila.id == "siri") }

    var body: some View {
        control
            .contextMenu {
                if fila.restablecible, fila.cambiada(modelo) {
                    Button("Volver al valor de fábrica") { FilasAjustes.restablecer(fila, modelo) }
                }
            }
    }

    @ViewBuilder private var control: some View {
        switch fila.control {
        case .opcion where fila.id == "tema":
            MuestrasDeTema(modelo: modelo)
        case let .interruptor(get, set):
            Toggle(isOn: Binding(get: { get(modelo) }, set: { set(modelo, $0) })) { titulo }
        case let .opcion(opciones, get, set):
            let enlace = Binding(get: { get(modelo) }, set: { set(modelo, $0) })
            if opciones.count <= 3, opciones.allSatisfy({ $0.count <= 11 }) {
                VStack(alignment: .leading, spacing: 10) {
                    titulo
                    Picker(fila.titulo, selection: enlace) {
                        ForEach(opciones.indices, id: \.self) { i in Text(opciones[i]).tag(i) }
                    }
                    .pickerStyle(.segmented)
                    .labelsHidden()
                }
                .padding(.vertical, 4)
            } else {
                HStack(spacing: 12) {
                    titulo
                    Spacer(minLength: 0)
                    Menu {
                        Picker(fila.titulo, selection: enlace) {
                            ForEach(opciones.indices, id: \.self) { i in Text(opciones[i]).tag(i) }
                        }
                    } label: {
                        HStack(spacing: 4) {
                            Text(opciones.indices.contains(enlace.wrappedValue) ? opciones[enlace.wrappedValue] : "")
                                .lineLimit(2).multilineTextAlignment(.trailing)
                            Image(systemName: "chevron.up.chevron.down").font(.caption2)
                        }
                        .foregroundStyle(Color.secondary)
                    }
                    .frame(maxWidth: 160, alignment: .trailing)
                }
            }
        case let .numero(rango, paso, texto, get, set):
            VStack(alignment: .leading, spacing: 8) {
                titulo
                Stepper(value: Binding(get: { get(modelo) }, set: { set(modelo, $0) }), in: rango, step: paso) {
                    Text(texto(get(modelo))).monospacedDigit().foregroundStyle(.secondary)
                }
            }
        case let .vista(hacer) where Self.enLinea.contains(fila.id):
            HStack(spacing: 12) {
                titulo
                Spacer(minLength: 0)
                hacer(modelo)
            }
        case let .vista(hacer):
            VStack(alignment: .leading, spacing: 10) {
                if !fila.titulo.isEmpty { titulo }
                hacer(modelo)
            }
            .padding(.vertical, 4)
        case .nada:
            titulo
        }
    }
}

/// El titulo de una fila con su explicacion debajo. Las largas se ven en dos
/// renglones, con «Más» para leerlas enteras.
struct TituloAjuste: View {
    let titulo: String
    let ayuda: String
    @State private var entera: Bool

    init(_ titulo: String, _ ayuda: String, entera: Bool = false) {
        self.titulo = titulo
        self.ayuda = ayuda
        _entera = State(initialValue: entera)
    }

    private var larga: Bool { ayuda.count > 90 }

    var body: some View {
        VStack(alignment: .leading, spacing: 3) {
            Text(titulo)
            if !ayuda.isEmpty {
                Text(ayuda).font(.footnote).foregroundStyle(.secondary)
                    .lineLimit(larga && !entera ? 2 : nil)
                    .fixedSize(horizontal: false, vertical: true)
                if larga {
                    Button(entera ? "Menos" : "Más") { withAnimation { entera.toggle() } }
                        .font(.footnote).buttonStyle(.borderless)
                }
            }
        }
    }
}

/// **El tema, viendolo**: un movil pequeno de cada uno con su nombre; el
/// elegido, con su marca.
struct MuestrasDeTema: View {
    @ObservedObject var modelo: ModeloAjustes

    private func nombre(_ t: Tema) -> String { t == .sistema ? "Como iOS" : t.nombre }

    var body: some View {
        LazyVGrid(columns: Array(repeating: GridItem(.flexible(minimum: 50, maximum: 110), spacing: 6, alignment: .top), count: Tema.allCases.count)) {
            ForEach(Tema.allCases) { t in
                let si = modelo.tema == t
                Button { modelo.tema = t } label: {
                    VStack(spacing: 7) {
                        dibujo(t)
                            .frame(width: 58, height: 92)
                            .scaleEffect(0.9)
                            .frame(width: 52, height: 83)
                            .clipShape(RoundedRectangle(cornerRadius: 11, style: .continuous))
                            .overlay(RoundedRectangle(cornerRadius: 11, style: .continuous)
                                .strokeBorder(si ? Paleta.v2.acento : Color.secondary.opacity(0.35), lineWidth: si ? 2.5 : 1))
                        Text(nombre(t)).font(.caption).lineLimit(1).minimumScaleFactor(0.7)
                        Image(systemName: si ? "checkmark.circle.fill" : "circle")
                            .foregroundStyle(si ? Paleta.v2.acento : Color.secondary.opacity(0.5))
                    }
                    .frame(maxWidth: .infinity)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(t.nombre)
                .accessibilityAddTraits(si ? .isSelected : [])
            }
        }
        .padding(.vertical, 6)
    }

    @ViewBuilder private func dibujo(_ t: Tema) -> some View {
        switch t {
        case .claro: pantallita(oscura: false)
        case .oscuro: pantallita(oscura: true)
        case .cosmos:
            pantallita(oscura: true).overlay {
                Image(systemName: "sparkles").font(.title3).foregroundStyle(.white.opacity(0.8)).offset(y: 22)
            }
        case .sistema, .automatico:
            // Mitad y mitad; el automatico, con su reloj.
            HStack(spacing: 0) {
                pantallita(oscura: false).frame(width: 58).frame(width: 29, alignment: .leading).clipped()
                pantallita(oscura: true).frame(width: 58).frame(width: 29, alignment: .trailing).clipped()
            }
            .overlay {
                if t == .automatico {
                    Image(systemName: "clock.fill").font(.title3).symbolRenderingMode(.palette).foregroundStyle(.white, .orange).offset(y: 22)
                }
            }
        }
    }

    private func pantallita(oscura: Bool) -> some View {
        let raya = oscura ? Color.white.opacity(0.28) : Color.black.opacity(0.16)
        return ZStack(alignment: .topLeading) {
            oscura ? Color(hex: 0x1C1C1E) : Color(hex: 0xF2F2F7)
            VStack(alignment: .leading, spacing: 6) {
                Capsule().fill(raya).frame(width: 26, height: 6)
                ForEach(0 ..< 3, id: \.self) { _ in
                    HStack(spacing: 4) {
                        Circle().fill(raya).frame(width: 9, height: 9)
                        Capsule().fill(raya).frame(width: 28, height: 5)
                    }
                }
            }
            .padding(8)
        }
    }
}

/// «Nombre de este iPad»: como lo ven los demas del grupo (y las personas
/// de los chats compartidos, si no se puso otro alli).
private struct SeccionNombreAjustes: View {
    @ObservedObject var sincro: Sincronizador
    @State private var cambiando = false

    var body: some View {
        Section {
            Button { cambiando = true } label: {
                HStack {
                    Text("Nombre").foregroundStyle(Color.primary)
                    Spacer()
                    Text(sincro.aparato?.nombre ?? nombreDeEsteAparato()).foregroundStyle(Color.secondary).lineLimit(1)
                    Image(systemName: "chevron.right").font(.footnote.weight(.semibold)).foregroundStyle(Color(uiColor: .tertiaryLabel))
                }
                .contentShape(Rectangle())
            }
            .disabled(sincro.ocupado)
        } footer: {
            Text("Así te verán tus otros aparatos.")
        }
        .task { if sincro.aparato == nil { await sincro.refrescar() } }
        .sheet(isPresented: $cambiando) {
            HojaNombre(nombre: sincro.aparato?.nombre ?? nombreDeEsteAparato()) { nuevo in
                Task { await sincro.renombrar(nuevo) }
            }
        }
    }
}
