// **La barra de arriba comun** de Galeria, Tareas, Lecciones, Timeline y
// Buscar, como `cabecera.rs` de Windows y `Cabecera.swift` del Mac: 64 de
// alto en el fondo de `Paleta.v2` (#1C1C1E de noche, #F2F2F7 de dia) con
// una linea fina debajo; el titulo (17, negrita) y su subtitulo (12, gris)
// a la izquierda y, a la derecha, la lupa (que vuelve caja el titulo, como en
// un chat) y los botones propios de cada seccion a la derecha (40 de alto, pastillas de cristal).
//
// En el iPad no hay ventanas que cerrar ni arrastrar: es la cabecera de la
// seccion (la barra lateral hace de bandeja). Mismos nombres que en el Mac
// (`Cabecera`, `BuscadorCabecera`, `BotonCabecera`, `SegmentosCabecera`,
// `ventanaConCabecera()`) para que las vistas copiadas del Mac (Lecciones)
// compilen sin tocarlas.

import SwiftUI

/// El buscador de la barra: el texto lo lleva cada seccion.
public struct BuscadorCabecera {
    let texto: Binding<String>
    let pista: String
    /// Con el foco nada mas aparecer («Buscar en PixPin»: se abre para
    /// escribir).
    let enfocar: Bool
    /// Al oir este aviso, el foco vuelve a la caja (⌃⌥G con la galeria ya
    /// abierta; Mac 130eea2).
    let aviso: Notification.Name?

    public init(_ texto: Binding<String>, pista: String, enfocar: Bool = false, aviso: Notification.Name? = nil) {
        self.texto = texto
        self.pista = pista
        self.enfocar = enfocar
        self.aviso = aviso
    }
}

public struct Cabecera<Botones: View>: View {
    public static var alto: CGFloat { 64 }

    let titulo: String
    let subtitulo: String
    let buscador: BuscadorCabecera?
    let botones: Botones
    @Environment(\.horizontalSizeClass) private var clase
    /// Empujada en una pila (o en la columna de la derecha del iPad): el
    /// «‹» de volver va aqui, a la izquierda del titulo, en la misma fila.
    @Environment(\.volverDeLaPila) private var volver
    /// Sin fondo ni raya: lo de debajo pasa por detras (el degradado lo pone
    /// quien la usa).
    @Environment(\.cabeceraFlotante) private var flotante
    /// **Buscar, como en un chat** (el usuario, 24-dic): solo una lupa; al
    /// tocarla el titulo se vuelve la caja, y al soltarla vuelve.
    @State private var abierta = false

    public init(_ titulo: String, subtitulo: String = "", buscador: BuscadorCabecera? = nil,
                @ViewBuilder botones: () -> Botones) {
        self.titulo = titulo
        self.subtitulo = subtitulo
        self.buscador = buscador
        self.botones = botones()
    }

    /// En una ventana estrecha (Split View, Slide Over) el titulo encoge.
    private var anchoTitulo: CGFloat { clase == .compact ? 120 : 200 }

    /// La caja siempre a la vista: la de una pantalla que es para buscar.
    private var siempre: BuscadorCabecera? { buscador?.enfocar == true ? buscador : nil }
    /// La caja en el sitio del titulo, si se esta buscando.
    private var enElTitulo: BuscadorCabecera? {
        guard let b = buscador, siempre == nil, abierta || !b.texto.wrappedValue.isEmpty else { return nil }
        return BuscadorCabecera(b.texto, pista: b.pista, enfocar: true, aviso: b.aviso)
    }

    private func cerrarBusqueda() {
        buscador?.texto.wrappedValue = ""
        withAnimation(.easeOut(duration: 0.18)) { abierta = false }
    }

    private func abrirBusqueda() { withAnimation(.easeOut(duration: 0.18)) { abierta = true } }

    public var body: some View {
        Group {
            if clase == .compact {
                compacta
            } else {
                entera
            }
        }
        .onReceive(NotificationCenter.default.publisher(for: buscador?.aviso ?? Notification.Name("pixpin.sin-aviso"))) { _ in
            abierta = true
        }
    }

    /// La lupa que abre la caja (⌘F con teclado).
    @ViewBuilder private var lupa: some View {
        if buscador != nil, siempre == nil {
            BotonCabecera(icono: "magnifyingglass", ayuda: "Buscar", accion: abrirBusqueda).keyboardShortcut("f")
        }
    }

    /// La caja y su ✕, en el sitio del titulo.
    private func cajaEnElTitulo(_ b: BuscadorCabecera) -> some View {
        HStack(spacing: 8) {
            CajaBuscador(buscador: b, alSoltar: { if b.texto.wrappedValue.isEmpty { cerrarBusqueda() } })
            BotonCabecera(icono: "xmark", ayuda: "Cerrar la búsqueda", accion: cerrarBusqueda)
        }
    }

    /// El titulo y su subtitulo.
    private var titulos: some View {
        VStack(alignment: .leading, spacing: 3) {
            Text(titulo)
                .font(.system(size: flotante ? 20 : 17, weight: flotante ? .semibold : .bold))
                .foregroundStyle(Paleta.v2.texto)
            if !subtitulo.isEmpty {
                Text(subtitulo)
                    .font(.system(size: 12))
                    .foregroundStyle(Paleta.v2.gris)
            }
        }
        .lineLimit(1)
        .truncationMode(.tail)
    }

    /// El «‹» de volver, de cristal, si la pantalla esta empujada.
    @ViewBuilder private func botonVolver(margen: CGFloat) -> some View {
        if let volver {
            BotonDeCristal("chevron.left", ayuda: "Volver", accion: volver)
                .keyboardShortcut("[", modifiers: .command)
                .padding(.leading, margen)
        }
    }

    /// **En el iPhone** (o una ventana estrecha): el titulo y los botones
    /// arriba; el buscador, si lo hay, en su fila debajo (no caben juntos).
    private var compacta: some View {
        VStack(spacing: 0) {
            HStack(spacing: 8) {
                botonVolver(margen: 12)
                if let b = enElTitulo {
                    cajaEnElTitulo(b).padding(.leading, volver == nil ? 12 : 0).padding(.trailing, 12)
                } else {
                    titulos
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(.leading, volver == nil ? 16 : 2)
                    HStack(spacing: 8) {
                        lupa
                        botones
                    }
                    .fixedSize(horizontal: true, vertical: false)
                    .padding(.trailing, 12)
                }
            }
            .frame(height: 56)
            if let buscador = siempre {
                CajaBuscador(buscador: buscador)
                    .frame(maxWidth: .infinity)
                    .padding(.horizontal, 16)
                    .padding(.bottom, 10)
            }
        }
        .frame(maxWidth: .infinity)
        .background(flotante ? .clear : Paleta.v2.fondo)
        .overlay(alignment: .bottom) {
            if !flotante { Paleta.v2.linea.frame(height: 1) }
        }
    }

    /// **En el iPad**, segun lo que quepa en la columna: todo en una fila; el
    /// buscador en su fila debajo; o los botones en la suya, que corre de
    /// lado. Nunca se aprietan los rotulos («K», «H», «…»).
    private var entera: some View {
        Group {
            if let b = enElTitulo {
                HStack(spacing: 0) {
                    botonVolver(margen: 16)
                    cajaEnElTitulo(b).frame(maxWidth: 620).padding(.horizontal, 16)
                    Spacer(minLength: 0)
                }
                .frame(height: Self.alto)
            } else {
                ViewThatFits(in: .horizontal) {
                    enUnaFila
                    buscadorDebajo
                    botonesDebajo
                }
            }
        }
        .frame(maxWidth: .infinity)
        .background(flotante ? .clear : Paleta.v2.fondo)
        .overlay(alignment: .bottom) {
            if !flotante { Paleta.v2.linea.frame(height: 1) }
        }
    }

    private var titulosConVolver: some View {
        HStack(spacing: 0) {
            botonVolver(margen: 16)
            titulos
                .padding(.leading, volver == nil ? 20 : 12)
        }
    }

    private var losBotones: some View {
        HStack(spacing: 10) {
            lupa
            botones
        }
    }

    private var enUnaFila: some View {
        HStack(spacing: 0) {
            botonVolver(margen: 16)
            titulos
                .frame(width: anchoTitulo, alignment: .leading)
                .padding(.leading, volver == nil ? 20 : 12)
            if let buscador = siempre {
                CajaBuscador(buscador: buscador)
                    .frame(minWidth: 200, idealWidth: 200, maxWidth: 520)
                    .padding(.leading, 12)
                    .layoutPriority(-1)
            }
            Spacer(minLength: 12)
            losBotones
                .padding(.trailing, 16)
        }
        .frame(height: Self.alto)
    }

    private var buscadorDebajo: some View {
        VStack(spacing: 0) {
            HStack(spacing: 0) {
                titulosConVolver
                Spacer(minLength: 12)
                losBotones
                    .padding(.trailing, 16)
            }
            .frame(height: Self.alto)
            if let buscador = siempre {
                CajaBuscador(buscador: buscador)
                    .frame(minWidth: 200, idealWidth: 200, maxWidth: .infinity)
                    .padding(.horizontal, 16)
                    .padding(.bottom, 10)
            }
        }
    }

    private var botonesDebajo: some View {
        VStack(spacing: 0) {
            HStack(spacing: 12) {
                titulosConVolver
                if let buscador = siempre {
                    CajaBuscador(buscador: buscador)
                        .frame(maxWidth: .infinity)
                } else {
                    Spacer(minLength: 0)
                }
            }
            .padding(.trailing, 16)
            .frame(height: Self.alto)
            ScrollView(.horizontal) {
                losBotones
                    .padding(.horizontal, 16)
            }
            .scrollIndicators(.hidden)
            .frame(height: 40)
            .padding(.bottom, 10)
        }
    }
}

public extension Cabecera where Botones == EmptyView {
    init(_ titulo: String, subtitulo: String = "", buscador: BuscadorCabecera? = nil) {
        self.init(titulo, subtitulo: subtitulo, buscador: buscador) { EmptyView() }
    }
}

/// La caja de buscar: lupa, el texto o su pista y, con algo escrito, la ✕
/// de vaciarlo. ⌘F (teclado del iPad) le da el foco.
struct CajaBuscador: View {
    let buscador: BuscadorCabecera
    /// Al irse el foco (la caja que sale de la lupa se cierra vacia).
    var alSoltar: () -> Void = {}
    @FocusState private var foco: Bool

    var body: some View {
        HStack(spacing: 8) {
            Image(systemName: "magnifyingglass")
                .font(.system(size: 13))
                .foregroundStyle(foco ? Paleta.v2.acento : Paleta.v2.gris)
            TextField("", text: buscador.texto,
                      prompt: Text(buscador.pista).foregroundStyle(Paleta.v2.gris))
                .textFieldStyle(.plain)
                .font(.system(size: 15))
                .foregroundStyle(Paleta.v2.texto)
                .autocorrectionDisabled()
                .textInputAutocapitalization(.never)
                .submitLabel(.search)
                .focused($foco)
            if !buscador.texto.wrappedValue.isEmpty {
                Button { buscador.texto.wrappedValue = "" } label: {
                    Image(systemName: "xmark.circle.fill")
                        .font(.system(size: 15))
                        .foregroundStyle(Paleta.v2.gris)
                        .frame(width: 30, height: 30)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(Lengua.t("clase-temas-vaciar"))
            }
        }
        .padding(.leading, 12)
        .padding(.trailing, 6)
        .frame(height: 40)
        .background(Paleta.v2.tarjeta, in: RoundedRectangle(cornerRadius: 10))
        .overlay {
            RoundedRectangle(cornerRadius: 10)
                .strokeBorder(foco ? Paleta.v2.acento : Color.primary.opacity(0.1), lineWidth: 1)
        }
        .onAppear { if buscador.enfocar { foco = true } }
        .onChange(of: foco) { _, si in if !si { alSoltar() } }
        .onReceive(NotificationCenter.default.publisher(for: buscador.aviso ?? Notification.Name("pixpin.sin-aviso"))) { _ in
            foco = true
        }
        .background {
            // ⌘F con el teclado del iPad: al buscador.
            Button("") { foco = true }
                .keyboardShortcut("f")
                .opacity(0)
                .allowsHitTesting(false)
        }
    }
}

/// La chapita de un atajo («⌘Z»), como `ui::chapa` de Windows.
struct Chapa: View {
    let texto: String

    var body: some View {
        Text(texto)
            .font(.system(size: 11.5, weight: .medium))
            .foregroundStyle(Paleta.v2.cuerpo)
            .padding(.horizontal, 5)
            .frame(height: 20)
            .background(Color(claro: 0xE5E5EA, oscuro: 0x2E2E31), in: RoundedRectangle(cornerRadius: 5))
            .overlay(RoundedRectangle(cornerRadius: 5).strokeBorder(Color.primary.opacity(0.12), lineWidth: 1))
    }
}

/// Un boton propio de la seccion en la barra: icono y rotulo (o solo
/// icono, redondo), 40 de alto, en una pastilla de cristal (Liquid Glass en
/// iOS 26, material en iOS 18); encendido, cristal tenido de azul. `tenue`:
/// sin fondo.
public struct BotonCabecera: View {
    let icono: String?
    let rotulo: String
    let ayuda: String
    var activo = false
    var tenue = false
    let accion: () -> Void
    @Environment(\.isEnabled) private var habilitado
    @Environment(\.horizontalSizeClass) private var clase

    /// En el iPhone, con icono, solo el icono (el rotulo queda de ayuda).
    private var rotuloVisible: String {
        clase == .compact && icono != nil ? "" : rotulo
    }

    public init(icono: String? = nil, rotulo: String = "", ayuda: String = "", activo: Bool = false,
                tenue: Bool = false, accion: @escaping () -> Void) {
        self.icono = icono
        self.rotulo = rotulo
        self.ayuda = ayuda.isEmpty ? rotulo : ayuda
        self.activo = activo
        self.tenue = tenue
        self.accion = accion
    }

    public var body: some View {
        Button(action: accion) {
            HStack(spacing: 8) {
                if let icono {
                    Image(systemName: icono)
                        .font(.system(size: tenue ? 14 : 15, weight: .regular))
                        .frame(width: 20)
                }
                if !rotuloVisible.isEmpty {
                    Text(rotuloVisible).font(.system(size: 13.5, weight: .medium)).lineLimit(1)
                }
            }
            .foregroundStyle(activo ? Color.white : tenue ? Paleta.v2.gris : Paleta.v2.texto)
            .padding(.horizontal, rotuloVisible.isEmpty ? 0 : 14)
            .frame(minWidth: 40, minHeight: 40)
            .contentShape(Capsule())
        }
        .buttonStyle(.plain)
        .modifier(FondoBotonCabecera(activo: activo, tenue: tenue))
        .opacity(habilitado ? 1 : 0.4)
        .hoverEffect(.highlight)
        .help(ayuda)
        .accessibilityLabel(ayuda)
    }
}

/// El fondo de `BotonCabecera`: nada si es tenue; si no, cristal (tenido de
/// azul si esta encendido).
private struct FondoBotonCabecera: ViewModifier {
    let activo: Bool
    let tenue: Bool

    func body(content: Content) -> some View {
        if tenue && !activo {
            content
        } else {
            content.cristal(Capsule(), interactivo: true, tinte: activo ? Paleta.v2.azulLleno : nil)
        }
    }
}

/// El **control segmentado** de la barra (las pestanas del timeline): un
/// contenedor #2C2C2E con radio 12 y el elegido en una pildora azul.
public struct SegmentosCabecera<Valor: Hashable>: View {
    let opciones: [(Valor, String)]
    @Binding var eleccion: Valor

    public init(_ opciones: [(Valor, String)], eleccion: Binding<Valor>) {
        self.opciones = opciones
        _eleccion = eleccion
    }

    public var body: some View {
        HStack(spacing: 0) {
            ForEach(opciones.indices, id: \.self) { i in
                let (valor, rotulo) = opciones[i]
                Button { eleccion = valor } label: {
                    Text(rotulo)
                        .font(.system(size: 13.5))
                        .lineLimit(1)
                        .foregroundStyle(valor == eleccion ? Color.white : Paleta.v2.texto)
                        .padding(.horizontal, 12)
                        .frame(maxHeight: .infinity)
                        .background { Capsule().fill(valor == eleccion ? Paleta.v2.acento : .clear) }
                        .contentShape(Capsule())
                }
                .buttonStyle(.plain)
            }
        }
        .padding(3)
        .frame(height: 40)
        .background(Paleta.v2.caja, in: RoundedRectangle(cornerRadius: 12))
    }
}

private struct ClaveVolverDeLaPila: EnvironmentKey {
    static let defaultValue: (() -> Void)? = nil
}

private struct ClaveCabeceraFlotante: EnvironmentKey {
    static let defaultValue = false
}

extension EnvironmentValues {
    /// La `Cabecera`, suelta sobre lo que hay debajo.
    var cabeceraFlotante: Bool {
        get { self[ClaveCabeceraFlotante.self] }
        set { self[ClaveCabeceraFlotante.self] = newValue }
    }
}

public extension EnvironmentValues {
    /// **Volver de la pila**: lo pone la raiz en las pantallas empujadas que
    /// traen su propia `Cabecera` (Tareas, Galeria, Timeline, Lecciones...),
    /// con la barra de navegacion del sistema escondida; la `Cabecera` pinta
    /// entonces el «‹» de cristal a la izquierda de su titulo. `nil`: sin
    /// boton (la raiz, una hoja).
    var volverDeLaPila: (() -> Void)? {
        get { self[ClaveVolverDeLaPila.self] }
        set { self[ClaveVolverDeLaPila.self] = newValue }
    }
}

public extension View {
    /// **Una seccion de la barra comun**, como las ventanas de Windows, con
    /// el fondo de `Paleta.v2` (sigue al modo claro u oscuro del sistema).
    /// El titulo (y el «‹» de volver, `volverDeLaPila`) lo pone la
    /// `Cabecera`; la raiz esconde la barra de navegacion del sistema
    /// (`conCabeceraEnLaPila`), y si se viera seria fina y del mismo color.
    func ventanaConCabecera() -> some View {
        background(Paleta.v2.fondo)
            .navigationBarTitleDisplayMode(.inline)
            .toolbarBackground(Paleta.v2.fondo, for: .navigationBar)
            .toolbarBackground(.visible, for: .navigationBar)
    }
}

extension String {
    /// La primera letra en mayuscula («hoy · jueves» → «Hoy · jueves»).
    var capitalizedPrimera: String {
        guard let p = first else { return self }
        return p.uppercased() + dropFirst()
    }
}

/// El aviso de abajo de las secciones («Llevada a la papelera», con
/// «Deshacer» si se puede), como el de Windows.
struct AvisoAbajo: View {
    let texto: String
    var esError = false
    var deshacer: (() -> Void)?

    var body: some View {
        HStack(spacing: 12) {
            Text(texto).font(.system(size: 13.5)).foregroundStyle(Paleta.v2.texto).lineLimit(2)
            if let deshacer {
                Button(Lengua.t("bandeja2-deshacer"), action: deshacer)
                    .buttonStyle(.plain)
                    .foregroundStyle(Paleta.v2.acento)
                    .keyboardShortcut("z")
            }
        }
        .padding(.horizontal, 16)
        .frame(minHeight: 44)
        .cristal(tinte: esError ? Paleta.v2.rojo.opacity(0.35) : nil)
        .padding(.bottom, 16)
        .transition(.move(edge: .bottom).combined(with: .opacity))
    }
}
