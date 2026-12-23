// **La barra de herramientas del lienzo**, con el aspecto de la de Windows
// (`apps/pixpin/src/caja_dibujo.rs`, que copia la de Excalidraw): una isla
// blanca flotando arriba en el centro, botones cuadrados de 36 con el icono
// oscuro, fondo lila en la herramienta puesta y al pasar el raton,
// separadores entre secciones y la letra del atajo en la esquina. Cada
// grupo ensena su cara y un piquito; al pulsarlo coge la cara y despliega
// sus hermanas debajo, en otra isla con su nombre y su tecla. Si la ventana
// es estrecha, la barra se parte en dos filas por un separador, como en
// Windows (`CajaHerramientas::barra_superior`).
//
// Del Mac, con lo minimo para el iPad: los botones algo mas grandes para el
// dedo, la imagen sale del selector de Fotos, las figuras en un menu y
// cerrar es cerrar el visor (la ✕ de la barra del visor hace lo mismo).

import PixPinCore
import SwiftUI

/// Las medidas de Windows (`caja_herramientas.rs` y `panel_lateral.rs`), en
/// puntos.
enum MedidasBarraLienzo {
    /// 36 en Windows; 40 en el iPad, para el dedo.
    static let lado: CGFloat = 40
    static let hueco: CGFloat = 4
    static let relleno: CGFloat = 4
    static let distanciaBorde: CGFloat = 16
    static let separador: CGFloat = 1
    static let margenSeparador: CGFloat = 4
    static let altoSeparador: CGFloat = 24
    static let radio: CGFloat = 8
    static let icono: CGFloat = 18
    /// El desplegable de un grupo: 212 de ancho, filas de 32.
    static let anchoMenu: CGFloat = 212
    static let filaMenu: CGFloat = 32
    static let rellenoMenu: CGFloat = 6
    static let bajoLaBarra: CGFloat = 6
    /// El panel de estilo, debajo de la barra (16 + 40 + 24).
    static let yPanel: CGFloat = 80
    /// El panel compacto (`panel_lateral::ANCHO_LOGICO`): 168 de ancho.
    static let anchoPanel: CGFloat = 168
}

/// Los colores de la barra, del tema claro u oscuro de Excalidraw
/// (`TemaBarra` de Windows).
struct TemaBarraLienzo {
    let isla: Color
    let icono: Color
    let hover: Color
    let activoFondo: Color
    let activoIcono: Color
    let tecla: Color
    let separador: Color
    let menuElegida: Color
    let menuIconoElegido: Color
    /// Si es el tema oscuro: el cristal de la isla se pone del mismo modo.
    var esOscuro = false

    static func hex(_ v: UInt32) -> Color {
        Color(.sRGB, red: Double((v >> 16) & 0xff) / 255, green: Double((v >> 8) & 0xff) / 255,
              blue: Double(v & 0xff) / 255, opacity: 1)
    }

    static let claro = TemaBarraLienzo(
        isla: hex(0xffffff), icono: hex(0x1b1b1f), hover: hex(0xf1f0ff), activoFondo: hex(0xe0dfff),
        activoIcono: hex(0x030064), tecla: hex(0xb8b8b8), separador: hex(0xf1f0ff),
        menuElegida: hex(0xe3e2fe), menuIconoElegido: hex(0x5b57d1))

    static let oscuro = TemaBarraLienzo(
        isla: hex(0x232329), icono: hex(0xe3e3e8), hover: hex(0x2e2d39), activoFondo: hex(0x403e6a),
        activoIcono: hex(0xe0dfff), tecla: hex(0x7a7a7a), separador: hex(0x2e2d39),
        menuElegida: hex(0x4f4d6f), menuIconoElegido: hex(0xb2aeff), esOscuro: true)

    @MainActor static func de(_ modelo: ModeloEditorLienzo) -> TemaBarraLienzo {
        modelo.verOscuro ? oscuro : claro
    }
}

/// La isla de la barra: de cristal (Liquid Glass en iOS 26, material en
/// iOS 18) con las esquinas redondeadas. El cristal toma el modo del tema
/// del lienzo (claro sobre papel claro, oscuro sobre papel oscuro o con la
/// luna puesta), asi los iconos del tema se leen siempre.
struct IslaLienzo: ViewModifier {
    let tema: TemaBarraLienzo

    func body(content: Content) -> some View {
        content
            .cristal(RoundedRectangle(cornerRadius: MedidasBarraLienzo.radio + 6))
            .environment(\.colorScheme, tema.esOscuro ? .dark : .light)
    }
}

/// Donde cae cada grupo en la barra, para colgarle su desplegable.
struct AnclasGruposLienzo: PreferenceKey {
    static let defaultValue: [GrupoHerramientaLienzo: Anchor<CGRect>] = [:]

    static func reduce(value: inout [GrupoHerramientaLienzo: Anchor<CGRect>],
                       nextValue: () -> [GrupoHerramientaLienzo: Anchor<CGRect>]) {
        value.merge(nextValue()) { $1 }
    }
}

extension ModeloEditorLienzo {
    /// El clic en el boton de un grupo (`dibujo::grupos::pulsar`).
    func pulsarGrupo(_ g: GrupoHerramientaLienzo) {
        let clic = GruposBarraLienzo.pulsar(g, activa: herramienta, desplegado: desplegado, ocultas: ocultas)
        if let h = clic.elegir { elegir(h) }
        desplegado = clic.desplegado
    }

    /// Una hermana elegida en el desplegable: se coge (o se hace, si es una
    /// accion, y queda de cara del grupo) y se cierra.
    func elegirDelDesplegable(_ id: String) {
        desplegado = nil
        guard let h = HerramientaLienzo.con(id: id), h.accion else {
            elegir(id)
            return
        }
        GruposBarraLienzo.usado(id)
        hacer(id)
    }

    /// Las acciones de los grupos.
    func hacer(_ accion: String) {
        switch accion {
        case "imagen": meterImagen()
        case "zona_chat":
            // La zona puesta, y lo que recorte va al chat.
            elegir("zona")
            zonaAlChat = chat != nil && nucleo != nil
        case "compartir": compartir()
        case "imprimir": imprimir()
        default: break
        }
    }

    /// El boton de imagen: elegir una foto (el selector de Fotos, que pone
    /// SwiftUI) y meterla en el centro.
    func meterImagen() {
        desplegado = nil
        pidiendoImagen = true
    }

    /// El boton de cerrar: cerrar el visor (se guarda al cerrarse), o lo que
    /// diga quien lo hospeda (`alCerrar`).
    func cerrarVentana() {
        cerrarVisor()
    }
}

/// La barra entera, en su isla: en una fila o, si no cabe, en dos partida
/// en `corte`.
struct BarraHerramientasLienzo: View {
    @ObservedObject var modelo: ModeloEditorLienzo
    /// Los botones (los del lienzo, o `barraDeCaptura` en la captura).
    var botones = BotonBarraLienzo.barra
    var corte = BotonBarraLienzo.barra.count
    /// Lo que hay de ancho para la barra (solo lo mira la del iPhone).
    var ancho: CGFloat = 343
    /// Lo propio de quien la hospeda (dibujar con el dedo, los espacios de
    /// un documento...), en una isla pequena al lado.
    var extras: AnyView?
    @Environment(\.horizontalSizeClass) private var clase

    var body: some View {
        let tema = TemaBarraLienzo.de(modelo)
        // Sin lo apagado en Ajustes → Lienzo.
        let (botones, corte) = BotonBarraLienzo.visibles(self.botones, corte: self.corte, ocultas: modelo.ocultas)
        if clase == .compact {
            compacta(botones, tema: tema)
        } else {
            VStack(spacing: 8) {
                entera(botones, corte: corte, tema: tema)
                if let extras { islaDeExtras(extras, tema: tema) }
            }
        }
    }

    /// Si el panel de estilo tiene algo que hacer (lo mismo que lo ensena
    /// al lado en el iPad).
    private var hayEstilo: Bool {
        modelo.hayElegidos || !HerramientaLienzo.sinEstilo.contains(modelo.herramienta)
    }

    /// **En el iPhone, abajo**: las herramientas, un boton por grupo, en una
    /// fila de todo el ancho que se desliza, con la paleta del estilo al
    /// final (abre su hoja); deshacer y rehacer, encima en su capsula, al
    /// alcance del pulgar. Solo la captura lleva ✕: en lo demas se sale con
    /// el mismo boton con que se entro. Los grupos se despliegan encima
    /// (`MenuGrupoLienzo`).
    private func compacta(_ botones: [BotonBarraLienzo], tema: TemaBarraLienzo) -> some View {
        let fila = botones.filter { $0 != .deshacer && $0 != .rehacer && $0 != .salir }
        let conDeshacer = botones.contains(.deshacer) || botones.contains(.rehacer)
        return VStack(alignment: .leading, spacing: 8) {
            if conDeshacer || extras != nil {
                HStack(spacing: 8) {
                    if conDeshacer {
                        HStack(spacing: MedidasBarraLienzo.hueco) {
                            if botones.contains(.deshacer) { boton(.deshacer, tema: tema) }
                            if botones.contains(.rehacer) { boton(.rehacer, tema: tema) }
                        }
                        .padding(MedidasBarraLienzo.relleno)
                        .modifier(IslaLienzo(tema: tema))
                        .fixedSize()
                    }
                    if let extras { islaDeExtras(extras, tema: tema) }
                }
            }
            HStack(spacing: 6) {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: MedidasBarraLienzo.hueco) {
                    ForEach(fila, id: \.self) { b in boton(b, tema: tema) }
                    if hayEstilo {
                        Button { modelo.desplegado = nil; modelo.estiloEnHoja = true } label: {
                            Image(systemName: "paintpalette")
                                .font(.system(size: 17))
                                .foregroundStyle(tema.icono)
                                .frame(width: MedidasBarraLienzo.lado, height: MedidasBarraLienzo.lado)
                                .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel("Estilo")
                    }
                }
                .padding(MedidasBarraLienzo.relleno)
            }
            .scrollBounceBehavior(.basedOnSize, axes: .horizontal)
            .fixedSize(horizontal: false, vertical: true)
            .modifier(IslaLienzo(tema: tema))
            if botones.contains(.salir) {
                boton(.salir, tema: tema)
                    .padding(MedidasBarraLienzo.relleno)
                    .modifier(IslaLienzo(tema: tema))
                    .fixedSize()
            }
            }
        }
    }

    private func islaDeExtras(_ extras: AnyView, tema: TemaBarraLienzo) -> some View {
        extras
            .padding(MedidasBarraLienzo.relleno)
            .modifier(IslaLienzo(tema: tema))
            .fixedSize()
    }

    /// La barra de siempre, en una o dos filas.
    private func entera(_ botones: [BotonBarraLienzo], corte: Int, tema: TemaBarraLienzo) -> some View {
        let n = botones.count
        return VStack(alignment: .leading, spacing: MedidasBarraLienzo.relleno) {
            fila(0..<min(corte, n), botones, tema: tema)
            if corte < n { fila(corte..<n, botones, tema: tema) }
        }
        .padding(MedidasBarraLienzo.relleno)
        .modifier(IslaLienzo(tema: tema))
        .fixedSize()
    }

    /// Una fila de la barra. Donde se parte no hay separador: ya separa el
    /// cambio de fila.
    private func fila(_ indices: Range<Int>, _ botones: [BotonBarraLienzo], tema: TemaBarraLienzo) -> some View {
        HStack(spacing: MedidasBarraLienzo.hueco) {
            ForEach(Array(indices), id: \.self) { i in
                boton(botones[i], tema: tema)
                if i + 1 < indices.upperBound, BotonBarraLienzo.corte(tras: i, en: botones) {
                    Rectangle().fill(tema.separador)
                        .frame(width: MedidasBarraLienzo.separador, height: MedidasBarraLienzo.altoSeparador)
                        .padding(.leading, MedidasBarraLienzo.margenSeparador)
                }
            }
        }
    }

    @ViewBuilder
    private func boton(_ b: BotonBarraLienzo, tema: TemaBarraLienzo) -> some View {
        switch b {
        case let .herramienta(id):
            if let h = HerramientaLienzo.con(id: id) {
                BotonIslaLienzo(icono: h.icono, tecla: h.tecla, elegido: !h.accion && modelo.herramienta == id,
                                tema: tema, ayuda: Self.ayuda(h)) {
                    modelo.desplegado = nil
                    // Una accion suelta (la imagen) se hace; las demas se cogen.
                    if h.accion { modelo.hacer(id) } else { modelo.elegir(id) }
                }
            }
        case let .grupo(g):
            let cara = GruposBarraLienzo.cara(g, activa: modelo.herramienta, ocultas: modelo.ocultas)
            BotonIslaLienzo(icono: cara?.icono ?? .dots, tecla: cara?.tecla,
                            elegido: cara?.id == modelo.herramienta || modelo.desplegado == g,
                            piquito: g.miembros(sin: modelo.ocultas).count > 1, tema: tema,
                            ayuda: "\(g.titulo): \(cara.map(Self.ayuda) ?? "")") {
                modelo.pulsarGrupo(g)
            }
            .anchorPreference(key: AnclasGruposLienzo.self, value: .bounds) { [g: $0] }
        case .figuras:
            MenuFigurasLienzo(modelo: modelo, tema: tema)
        // Las piezas de anotar (Windows 8543a811, Mac eaf09c0): su panel.
        case .piezas:
            BotonIslaLienzo(icono: .pin, elegido: modelo.panelDePiezas, tema: tema, ayuda: Lengua.t("herramientas-piezas")) {
                modelo.desplegado = nil
                modelo.panelDePiezas.toggle()
            }
            .popover(isPresented: Binding(get: { modelo.panelDePiezas }, set: { modelo.panelDePiezas = $0 }),
                     arrowEdge: .bottom) {
                ScrollView { PanelDePiezas(modelo: modelo) }
                    .presentationCompactAdaptation(.sheet)
            }
        case .deshacer:
            BotonIslaLienzo(icono: .undo, tema: tema, apagado: !modelo.puedeDeshacer && modelo.alDeshacer == nil, ayuda: "Deshacer (⌘Z)") {
                modelo.deshacer()
            }
            .keyboardShortcut("z", modifiers: .command)
        case .rehacer:
            BotonIslaLienzo(icono: .redo, tema: tema, ayuda: "Rehacer (⇧⌘Z)") { modelo.rehacer() }
                .keyboardShortcut("z", modifiers: [.command, .shift])
        case .salir:
            BotonIslaLienzo(icono: .close, tema: tema, ayuda: "Cerrar el lienzo") { modelo.cerrarVentana() }
        }
    }

    static func ayuda(_ h: HerramientaLienzo) -> String {
        if let t = h.tecla { return "\(h.titulo) — \(String(t).uppercased())" }
        return h.titulo
    }
}

/// Un boton cuadrado de la isla: el icono centrado, la letra en la esquina
/// y el piquito de los grupos.
struct BotonIslaLienzo: View {
    let icono: IconoLienzo
    var tecla: Character?
    var elegido = false
    var piquito = false
    let tema: TemaBarraLienzo
    var apagado = false
    let ayuda: String
    let accion: () -> Void

    @State private var encima = false
    @Environment(\.horizontalSizeClass) private var clase

    var body: some View {
        let color = elegido ? tema.activoIcono : tema.icono
        Button(action: accion) {
            ZStack {
                RoundedRectangle(cornerRadius: MedidasBarraLienzo.radio)
                    .fill(elegido ? tema.activoFondo : (encima && !apagado ? tema.hover : Color.clear))
                IconoLienzoVista(icono: icono, lado: MedidasBarraLienzo.icono, color: color)
                    .opacity(apagado ? 0.35 : 1)
                // La letra del teclado: en el iPhone sobra.
                if let tecla, clase != .compact {
                    Text(String(tecla).uppercased())
                        .font(.system(size: 10))
                        .foregroundStyle(elegido ? tema.activoIcono : tema.tecla)
                        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottomTrailing)
                        .padding(.trailing, 4)
                        .padding(.bottom, 1)
                }
                if piquito {
                    // El piquito de los grupos con hermanas: sin el, nada
                    // dice que ese boton esconde mas herramientas.
                    Canvas { ctx, tam in
                        let (cx, y) = (tam.width / 2, tam.height - 6)
                        var p = Path()
                        p.move(to: CGPoint(x: cx - 3, y: y))
                        p.addLine(to: CGPoint(x: cx + 3, y: y))
                        p.addLine(to: CGPoint(x: cx, y: y + 2.5))
                        p.closeSubpath()
                        ctx.fill(p, with: .color(color))
                    }
                    .allowsHitTesting(false)
                }
            }
            .frame(width: MedidasBarraLienzo.lado, height: MedidasBarraLienzo.lado)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(apagado)
        .onHover { encima = $0 }
        .help(ayuda)
        .accessibilityLabel(ayuda)
    }
}

/// **El desplegable del grupo abierto**, colgado bajo su boton: una isla
/// con una fila por hermana (icono, nombre y tecla), la puesta marcada.
struct MenuGrupoLienzo: View {
    @ObservedObject var modelo: ModeloEditorLienzo
    let anclas: [GrupoHerramientaLienzo: Anchor<CGRect>]

    var body: some View {
        GeometryReader { geo in
            if let g = modelo.desplegado, let ancla = anclas[g] {
                let r = geo[ancla]
                let tema = TemaBarraLienzo.de(modelo)
                let x = min(max(r.minX, 0), max(0, geo.size.width - MedidasBarraLienzo.anchoMenu))
                // Con la barra abajo (el iPhone) no cabe debajo: va encima.
                let y = MenuGrupoLienzo.arriba(de: r, filas: g.miembros(sin: modelo.ocultas).count,
                                               alto: geo.size.height)
                VStack(spacing: 1) {
                    ForEach(g.miembros(sin: modelo.ocultas)) { h in
                        FilaMenuLienzo(h: h, elegida: h.id == modelo.herramienta, tema: tema) {
                            modelo.elegirDelDesplegable(h.id)
                        }
                    }
                }
                .padding(MedidasBarraLienzo.rellenoMenu)
                .frame(width: MedidasBarraLienzo.anchoMenu)
                .modifier(IslaLienzo(tema: tema))
                .offset(x: x, y: y)
            }
        }
    }

    /// **Donde va el desplegable** de un grupo cuyo boton esta en `r`:
    /// debajo, como en Windows; si no cabe debajo (la barra de abajo del
    /// iPhone), encima del boton.
    nonisolated static func arriba(de r: CGRect, filas: Int, alto: CGFloat) -> CGFloat {
        let n = CGFloat(max(filas, 1))
        let menu = n * MedidasBarraLienzo.filaMenu + (n - 1) + 2 * MedidasBarraLienzo.rellenoMenu
        let hueco = MedidasBarraLienzo.relleno + MedidasBarraLienzo.bajoLaBarra
        let debajo = r.maxY + hueco
        if debajo + menu <= alto { return debajo }
        return max(0, r.minY - hueco - menu)
    }
}

/// Una fila del desplegable (el `DropdownMenu` de Excalidraw).
struct FilaMenuLienzo: View {
    let h: HerramientaLienzo
    let elegida: Bool
    let tema: TemaBarraLienzo
    let accion: () -> Void

    @State private var encima = false

    var body: some View {
        Button(action: accion) {
            HStack(spacing: 10) {
                IconoLienzoVista(icono: h.icono, lado: MedidasBarraLienzo.icono,
                                 color: elegida ? tema.menuIconoElegido : tema.icono)
                Text(h.titulo).font(.system(size: 13)).foregroundStyle(tema.icono)
                Spacer(minLength: 4)
                if let t = h.tecla {
                    Text(String(t).uppercased()).font(.system(size: 12)).foregroundStyle(tema.tecla)
                }
            }
            .padding(.horizontal, 8)
            .frame(height: MedidasBarraLienzo.filaMenu)
            .background(elegida ? tema.menuElegida : (encima ? tema.hover : Color.clear),
                        in: RoundedRectangle(cornerRadius: 6))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .onHover { encima = $0 }
        .accessibilityLabel(h.titulo)
    }
}

// MARK: - Lo propio del iPad

extension BotonBarraLienzo {
    /// **La barra del iPad**: la de Windows sin «Cerrar» (lo cierra la ✕ de
    /// la barra del visor, encima).
    public static let barraIPad: [BotonBarraLienzo] = barra.filter { $0 != .salir }
}

/// **Las figuras** (`FigurasLienzo.swift` del Mac): un menu del sistema
/// colgado del boton, con la grafica, las tablas, los instrumentos y la
/// biblioteca.
struct MenuFigurasLienzo: View {
    @ObservedObject var modelo: ModeloEditorLienzo
    let tema: TemaBarraLienzo

    var body: some View {
        Menu {
            Self.opciones(modelo)
        } label: {
            IconoLienzoVista(icono: .library, lado: MedidasBarraLienzo.icono, color: tema.icono)
                .frame(width: MedidasBarraLienzo.lado, height: MedidasBarraLienzo.lado)
                .contentShape(Rectangle())
        }
        .menuStyle(.button)
        .buttonStyle(.plain)
        .simultaneousGesture(TapGesture().onEnded { modelo.desplegado = nil })
        .help("Figuras: gráfica, tabla, plano y las guardadas")
        .accessibilityLabel("Figuras")
    }

    /// Lo de dentro del menu (tambien va en el «⋯» del iPhone).
    @ViewBuilder static func opciones(_ modelo: ModeloEditorLienzo) -> some View {
            Button("Gráfica de una función…") { modelo.pedirGrafica() }
            Button("Tabla en blanco…") { modelo.pedirTablaEnBlanco() }
            Button("Pegar tabla (de Excel)") { modelo.pegarTabla() }
            if modelo.hayTablaElegida {
                Button("Editar la tabla…") { modelo.editarTabla() }
            }
            if modelo.alSeguirEnlace != nil, modelo.proyectoConPdf {
                Divider()
                Button("Fusionar páginas del PDF…") { modelo.pedirFusionarPaginas() }
            }
            Divider()
            Button("Plano de funciones") { modelo.estamparInstrumento(2) }
            Button("Recta de funciones") { modelo.estamparInstrumento(1) }
            Button("Espacio xyz") { modelo.estamparInstrumento(3) }
            // Las figuras de serie y las propias, en su galeria (como el Mac
            // y Windows, 22-oct: una ventana grande en vez de submenus; son
            // muchas). Lo elegido se inserta en medio de lo que se ve.
            if let nucleo = modelo.nucleo {
                Divider()
                Button("Figuras…") { VistaFiguras.abrir(nucleo: nucleo, destino: modelo, paraElChat: nil) }
                if modelo.hayElegidos {
                    Button("Guardar lo elegido como figura…") { modelo.guardarComoFigura() }
                }
            }
    }
}

/// **El «⋯» de la barra del iPhone**: lo que no cabe a la vista, en un menu
/// del sistema; cada grupo en su seccion, con la puesta marcada.
struct MenuRestoLienzo: View {
    @ObservedObject var modelo: ModeloEditorLienzo
    let botones: [BotonBarraLienzo]
    let tema: TemaBarraLienzo

    var body: some View {
        Menu {
            ForEach(botones, id: \.self) { b in opcion(b) }
        } label: {
            Image(systemName: "ellipsis")
                .font(.system(size: 17, weight: .semibold))
                .foregroundStyle(tema.icono)
                .frame(width: MedidasBarraLienzo.lado, height: MedidasBarraLienzo.lado)
                .contentShape(Rectangle())
        }
        .menuStyle(.button)
        .buttonStyle(.plain)
        .simultaneousGesture(TapGesture().onEnded { modelo.desplegado = nil })
        .accessibilityLabel("Más herramientas")
    }

    @ViewBuilder private func opcion(_ b: BotonBarraLienzo) -> some View {
        switch b {
        case let .herramienta(id):
            if let h = HerramientaLienzo.con(id: id) {
                fila(h) { if h.accion { modelo.hacer(id) } else { modelo.elegir(id) } }
            }
        case let .grupo(g):
            Section(g.titulo) {
                ForEach(g.miembros(sin: modelo.ocultas)) { h in
                    fila(h) { modelo.elegirDelDesplegable(h.id) }
                }
            }
        case .figuras:
            Menu("Figuras") { MenuFigurasLienzo.opciones(modelo) }
        case .piezas:
            Button { modelo.panelDePiezas = true } label: { Label(Lengua.t("herramientas-piezas"), systemImage: "pin") }
        case .deshacer:
            Button { modelo.deshacer() } label: { Label("Deshacer", systemImage: "arrow.uturn.backward") }
        case .rehacer:
            Button { modelo.rehacer() } label: { Label("Rehacer", systemImage: "arrow.uturn.forward") }
        case .salir:
            Button { modelo.cerrarVentana() } label: { Label("Cerrar", systemImage: "xmark") }
        }
    }

    /// Una herramienta: su nombre, con la marca si es la puesta.
    private func fila(_ h: HerramientaLienzo, _ accion: @escaping () -> Void) -> some View {
        Button(action: accion) {
            if !h.accion, h.id == modelo.herramienta {
                Label(h.titulo, systemImage: "checkmark")
            } else {
                Text(h.titulo)
            }
        }
    }
}

/// **La hoja del estilo en el iPhone**: el mismo panel de al lado, con su
/// titulo y «Listo».
struct HojaEstiloLienzo: View {
    @ObservedObject var modelo: ModeloEditorLienzo

    var body: some View {
        NavigationStack {
            ScrollView {
                PanelEstiloLienzo(modelo: modelo)
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 12)
            }
            .navigationTitle("Estilo")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Listo") { modelo.estiloEnHoja = false }
                }
            }
        }
        .presentationDetents([.medium, .large])
    }
}

/// **Los atajos del teclado del iPad** (los de Windows): las letras de las
/// herramientas, 1-2-3 los grosores, borrar, elegir todo y pegar. Botones
/// invisibles que solo estan por su atajo; mientras se escribe un texto no
/// cuentan (las teclas son del texto).
struct AtajosLienzo: View {
    @ObservedObject var modelo: ModeloEditorLienzo

    var body: some View {
        ZStack {
            // Mirando, solo los de sacar el dibujo.
            if modelo.editando {
                ForEach(HerramientaLienzo.herramientas.filter { $0.tecla != nil && !modelo.ocultas.contains($0.id) }) { h in
                    atajo(KeyEquivalent(h.tecla ?? " "), []) {
                        // La letra del angulo con el angulo ya en la mano: la
                        // variante de 90 grados y vuelta (Windows, `dibujo/mano.rs`).
                        if h.id == "angulo", modelo.herramienta == "angulo" {
                            _ = modelo.editor.alternarAnguloRecto()
                            modelo.vista?.trasCambio()
                        } else {
                            modelo.elegir(h.id)
                        }
                    }
                }
                // ↑↓ con el angulo en la mano: la letra griega de la marca recien
                // puesta (cuando el lienzo no tiene el teclado; si lo tiene, lo
                // hace `pressesBegan`).
                if modelo.herramienta == "angulo" {
                    atajo(.upArrow, []) { modelo.vista?.cambiarLetraDeAngulo(1) }
                    atajo(.downArrow, []) { modelo.vista?.cambiarLetraDeAngulo(-1) }
                }
                ForEach(Array(["1", "2", "3"].enumerated()), id: \.offset) { _, c in
                    atajo(KeyEquivalent(Character(c)), []) {
                        if let g = OpcionesEstiloLienzo.grosor(tecla: c) { modelo.cambiarEstilo(.grosor(grosor: g)) }
                    }
                }
                // Intro con una tabla elegida: su cajetin (Windows).
                atajo(.return, []) { if modelo.hayTablaElegida { modelo.editarTabla() } }
                atajo(.delete, []) { modelo.borrarSeleccion() }
                atajo(.deleteForward, []) { modelo.borrarSeleccion() }
                atajo("a", .command) { modelo.seleccionarTodo() }
                atajo("v", .command) { modelo.vista?.pegarDelPortapapeles() }
            }
            atajo("p", .command) { modelo.imprimir() }
            atajo("s", [.command, .shift]) { modelo.compartir() }
            atajo("c", [.command, .shift]) { modelo.copiarComoPNG() }
        }
        .frame(width: 0, height: 0)
        .opacity(0)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
        .disabled(modelo.escribiendo)
    }

    private func atajo(_ tecla: KeyEquivalent, _ mods: EventModifiers, _ hacer: @escaping () -> Void) -> some View {
        Button("", action: hacer).keyboardShortcut(tecla, modifiers: mods)
    }
}
