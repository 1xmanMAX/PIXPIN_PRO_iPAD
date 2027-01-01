// **La pestana Funciones** de la seccion Proyectos (Windows 2e0da60,
// 768b73f, a274ac0 y 9620ac8, 25-oct-2026; el Mac `FuncionesDeLaLista.swift`;
// el usuario: «que Figuras sea como Funciones, donde solo aparezcan unas
// pocas funciones fuertes … y quitarlas de los chats»).
//
// La segunda parte del interruptor de la lista (`InterruptorChatFunciones`,
// en `Proyectos/VistaProyectos.swift`). Elegida, la columna de la lista de
// chats (estrecha, la pantalla entera) ensena una rejilla de mosaicos
// grandes con su icono, su titulo y una linea de descripcion: Grabar
// reunion, Nuevo lienzo, Tareas, Timeline, Horario, Capturas y Figuras. Las
// cuentas son de Rust (`funciones.rs` del nucleo, sobre `pixpin_ui::funciones`,
// el mismo crate que Windows y el Mac): el orden, los textos del catalogo,
// donde cae cada mosaico y lo que hace cada tecla. Aqui se pinta, se sigue
// el dedo o el puntero y se hace lo tocado.
//
// Como Android (`PestanaDeFunciones.kt`): cada funcion abre su pantalla
// empujada encima de Funciones, con su «‹» para volver (Tareas, Timeline
// con las Lecciones dentro, Galeria; Horario es Tareas en su vista Horario)
// o, en el iPad, en la columna de la derecha; Grabar clase y Figuras, su
// hoja encima; el lienzo nuevo se abre a pantalla completa. Con teclado: las flechas, Inicio y
// Fin recorren, Tab da la vuelta, Intro o Espacio hacen el elegido y Escape
// vuelve al chat (`docs/ui-funciones-y-chats.md` de Windows).

import PixPinCore
import SwiftUI

/// Los textos de Funciones y del interruptor, del catalogo de Windows en el
/// idioma de la app (los mismos que `main.ftl`).
enum TextosFunciones {
    static let actuales = textosDeFunciones(locale: Lengua.catalogo.etiqueta())
}

/// Las vistas de Tareas a las que se va desde fuera: el mosaico Horario abre
/// Tareas en su vista Horario (Windows 9620ac8: el horario vive dentro de
/// Tareas). La seccion Tareas lee `VistaTareas.vistaPedida` al aparecer y
/// escucha `.pixpinAbrirVistaTareas` si ya estaba a la vista.
public enum VistaPedidaDeTareas: String {
    case horario
}

extension VistaTareas {
    /// La vista que se pidio antes de que la seccion existiera.
    @MainActor static var vistaPedida: VistaPedidaDeTareas?

    /// **Abre Tareas en `vista`** (pasa a la seccion y cambia a ella).
    @MainActor
    static func abrir(vista: VistaPedidaDeTareas) {
        vistaPedida = vista
        Navegacion.compartida.cerrarVisor()
        Navegacion.compartida.abrirFuncion(.tareas)
        NotificationCenter.default.post(name: .pixpinAbrirVistaTareas, object: vista.rawValue)
    }
}

extension Notification.Name {
    /// Abrir Tareas en una vista (`VistaPedidaDeTareas.rawValue` en `object`).
    static let pixpinAbrirVistaTareas = Notification.Name("PixPinAbrirVistaTareas")
}

/// **Lo que hace cada funcion** (`hacer` de Windows): aparte de la vista
/// para que una prueba ate cada mosaico a lo suyo.
enum AccionDeFuncion: Equatable {
    /// La barra de grabar una clase o reunion.
    case grabarClase
    /// Un lienzo en blanco en el chat abierto.
    case nuevoLienzo
    /// Una ventana de la app, por su id.
    case ventana(String)
    /// Tareas en una de sus vistas.
    case vistaDeTareas(VistaPedidaDeTareas)
    /// La biblioteca de figuras.
    case figuras
    /// Todos los cuadernos de todos los chats (Windows cef497e9).
    case cuadernos
    /// Un lienzo en hojas A4 de cuaderno (Windows 0d291f7b).
    case cuadernoDeHojas
    /// Un archivo del Mac en su visor.
    case abrirArchivo
    /// Ajustes › Apariencia, «¿Qué color de tema quieres?».
    case colorDelTema

    static func de(_ f: FuncionDeLaLista) -> AccionDeFuncion {
        switch f {
        case .grabar: .grabarClase
        case .lienzo: .nuevoLienzo
        case .tareas: .ventana(IdVentana.tareas)
        // Con las lecciones dentro, en su pestana.
        case .timeline: .ventana(IdVentana.timeline)
        case .horario: .vistaDeTareas(.horario)
        case .galeria: .ventana(IdVentana.galeria)
        case .figuras: .figuras
        case .cuadernos: .cuadernos
        case .cuadernoDelLienzo: .cuadernoDeHojas
        case .abrir: .abrirArchivo
        case .color: .colorDelTema
        }
    }
}

/// Lo que hace un mosaico: una funcion del nucleo o, en la edicion
/// restringida, las dos de Android del relanzamiento (7-nov-2026).
enum AccionDeMosaico: Equatable {
    case nucleo(FuncionDeLaLista)
    /// «Abrir un archivo»: la puerta a los visores sin chats.
    case abrir
    /// El chat del asistente.
    case asistente
    /// Mesa, las colecciones (Windows e2cdd250; en el Mac, en su bandeja).
    case mesa
}

/// Un mosaico tal como se pinta.
struct EntradaDeFunciones {
    let titulo: String
    let detalle: String
    let icono: String
    let color: UInt32
    let accion: AccionDeMosaico

    /// **La funcion del catalogo de cada mosaico** (`Funciones.kt` de
    /// Android): oculta, el mosaico no sale.
    static func delCatalogo(_ f: FuncionDeLaLista) -> String {
        switch f {
        case .grabar: Disponible.grabar
        case .lienzo, .figuras: Disponible.lienzo
        case .tareas: Disponible.tareas
        case .timeline: Disponible.lecciones
        case .horario: Disponible.horario
        case .galeria: Disponible.capturas
        // Las de Windows 0.24.6-0.24.8 (Mac 4b9e783, 6366624).
        case .cuadernos: Disponible.chats
        case .cuadernoDelLienzo: Disponible.lienzo
        case .abrir, .color: Disponible.visores
        }
    }

    /// Las que en la apariencia sencilla ya tienen su icono abajo.
    static func estaAbajo(_ a: AccionDeMosaico) -> Bool {
        switch a {
        case .asistente, .nucleo(.tareas): true
        default: false
        }
    }

    static func delCatalogo(_ a: AccionDeMosaico) -> String {
        switch a {
        case let .nucleo(f): delCatalogo(f)
        case .abrir: Disponible.visores
        case .asistente: Disponible.asistente
        case .mesa: Disponible.chats
        }
    }

    /// **Los mosaicos que se ven**: en la completa, los siete de siempre;
    /// en la restringida, los del catalogo mas «Abrir un archivo» y
    /// «Asistente» (como Android).
    static func visibles(_ textos: TextosDeFunciones) -> [EntradaDeFunciones] {
        var v = textos.mosaicos
            .filter { Disponible.ve(delCatalogo($0.funcion)) }
            // Lo apagado en «Funciones que uso» (Windows 0.25.9) no se ve.
            .filter { FuncionesQueUso.mosaico($0.nombre) }
            .map { EntradaDeFunciones(titulo: $0.titulo, detalle: $0.detalle, icono: $0.icono,
                                      color: $0.color, accion: .nucleo($0.funcion)) }
        // Mesa guarda cada coleccion en su chat: donde no hay chats, no sale.
        if Disponible.ve(Disponible.chats) {
            v.append(EntradaDeFunciones(titulo: Lengua.t("col-mesa"), detalle: Lengua.t("col-colecciones"),
                                        icono: "table_chart", color: 0x12A594, accion: .mesa))
        }
        if !Disponible.completa {
            if Disponible.ve(Disponible.visores) {
                v.append(EntradaDeFunciones(titulo: "Abrir un archivo", detalle: "PDF, Word, Excel, PowerPoint, planos y 3D",
                                            icono: "folder", color: 0x0A84FF, accion: .abrir))
            }
            if Disponible.ve(Disponible.asistente) {
                v.append(EntradaDeFunciones(titulo: "Asistente", detalle: "Pregúntale lo que quieras",
                                            icono: "forum", color: 0x6E56CF, accion: .asistente))
            }
        }
        return v
    }
}

/// La rejilla de Funciones, en el sitio de la lista de chats.
struct FuncionesDeLaLista: View {
    @ObservedObject var almacen: Almacen
    /// El chat abierto: «Nuevo lienzo» y «Grabar» van a el (sin ninguno, a
    /// «Mensajes guardados»).
    let abierto: String?
    /// Escape: de vuelta a Chat.
    let volver: () -> Void
    /// El mosaico bajo el puntero.
    @State private var sobre: Int?
    /// El elegido con el teclado.
    @State private var elegida: UInt32?
    /// El teclado es de la rejilla.
    @FocusState private var foco: Bool
    private let textos = TextosFunciones.actuales
    private let medidas = medidasDeFunciones()
    /// Lo que se ve cambia con el catalogo (la edicion restringida).
    @ObservedObject private var disponible = Disponible.compartido
    /// «Abrir un archivo»: el selector de Archivos.
    @State private var abriendo = false
    /// Sube al cambiar «Funciones que uso»: la rejilla se rehace.
    @State private var eleccionCambiada = 0

    private var entradas: [EntradaDeFunciones] { EntradaDeFunciones.visibles(textos) }

    @ObservedObject private var apariencia = AparienciaDeLaApp.compartida

    var body: some View {
        Group {
            if apariencia.sencilla { enFilas } else { rejilla }
        }
        .onReceive(NotificationCenter.default.publisher(for: .pixpinFuncionesQueUso)) { _ in eleccionCambiada += 1 }
        .fileImporter(isPresented: $abriendo, allowedContentTypes: [.item]) { r in
            if case let .success(url) = r { abrirArchivo(url) }
        }
    }

    /// En la apariencia sencilla: filas, sin colores. Las tareas y el
    /// asistente ya estan en los iconos de abajo.
    private var enFilas: some View {
        let _ = eleccionCambiada
        return ScrollView {
            VStack(spacing: 0) {
                ForEach(Array(entradas.enumerated()), id: \.offset) { _, e in
                    if !EntradaDeFunciones.estaAbajo(e.accion) {
                        Button { hacer(e.accion) } label: {
                            HStack(spacing: 15) {
                                Image(systemName: e.icono).font(.system(size: 19)).foregroundStyle(Paleta.proyectos.apagado).frame(width: 28)
                                VStack(alignment: .leading, spacing: 1) {
                                    Text(e.titulo).font(.system(size: 17)).foregroundStyle(Paleta.proyectos.texto)
                                    if !e.detalle.isEmpty {
                                        Text(e.detalle).font(.caption).foregroundStyle(Paleta.proyectos.apagado).lineLimit(1)
                                    }
                                }
                                Spacer(minLength: 0)
                            }
                            .frame(minHeight: 58)
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .hoverEffect(.highlight)
                    }
                }
            }
            .padding(.horizontal, 20)
            .padding(.bottom, 90)
            .frame(maxWidth: 620)
            .frame(maxWidth: .infinity)
        }
        .background(Paleta.proyectos.lista)
    }

    private var rejilla: some View {
        GeometryReader { geo in
            let _ = eleccionCambiada
            let entradas = self.entradas
            let g = rejillaDeFuncionesCon(ancho: UInt32(max(0, geo.size.width)),
                                          alto: UInt32(max(0, geo.size.height)),
                                          cuantos: UInt32(entradas.count))
            ZStack(alignment: .topLeading) {
                Paleta.proyectos.lista
                if g.titulo.ancho > 0 {
                    Text(textos.titulo)
                        .font(.system(size: CGFloat(medidas.tamTituloRejilla)))
                        .foregroundStyle(Paleta.proyectos.texto)
                        .lineLimit(1)
                        .frame(width: CGFloat(g.titulo.ancho), height: CGFloat(g.titulo.alto), alignment: .leading)
                        .offset(x: CGFloat(g.titulo.x), y: CGFloat(g.titulo.y))
                }
                // Cada mosaico en su caja (con `position`, que mueve tambien
                // su marco, no solo lo pintado). No lleva gestos propios: el
                // clic y el raton los mira la rejilla entera con el punto.
                ForEach(entradas.indices, id: \.self) { i in
                    if i < g.mosaicos.count {
                        let caja = g.mosaicos[i]
                        MosaicoFuncion(mosaico: entradas[i], medidas: medidas,
                                       soloIconos: g.soloIconos, conDetalle: g.conDetalle,
                                       elegido: foco && elegida == UInt32(i), sobre: sobre == i)
                            .frame(width: CGFloat(caja.ancho), height: CGFloat(caja.alto))
                            // La ayuda antes de colocarlo: despues ocuparia
                            // la rejilla entera.
                            .help(entradas[i].detalle)
                            .position(x: CGFloat(caja.x) + CGFloat(caja.ancho) / 2,
                                      y: CGFloat(caja.y) + CGFloat(caja.alto) / 2)
                    }
                }
            }
            .frame(width: geo.size.width, height: geo.size.height, alignment: .topLeading)
            .clipped()
            .contentShape(Rectangle())
            // **Lo pulsado es lo que hay en ese punto** (`funcion_en` de
            // Windows): Rust dice que mosaico cae bajo el raton con la misma
            // rejilla con que se pinta. Antes cada mosaico llevaba su gesto
            // sobre un `offset`, que deja el marco de todos en la esquina de
            // arriba: el ultimo pintado (Figuras) se quedaba los clics de
            // Grabar. Pulsar fuera de un mosaico solo le da el teclado.
            .onTapGesture(coordinateSpace: .local) { p in
                foco = true
                guard let i = indice(en: p, rejilla: g) else { return }
                elegida = UInt32(i)
                hacer(entradas[i].accion)
            }
            .onContinuousHover(coordinateSpace: .local) { fase in
                if case let .active(p) = fase {
                    sobre = indice(en: p, rejilla: g)
                } else {
                    sobre = nil
                }
            }
            .focusable()
            .focusEffectDisabled()
            .focused($foco)
            .onKeyPress(keys: [.leftArrow, .rightArrow, .upArrow, .downArrow, .home, .end,
                               .tab, .return, .space, .escape]) { k in
                tecla(k, columnas: g.columnas, cuantos: entradas.count)
            }
        }
        // Al elegir la pestana el teclado (si hay uno) es suyo.
        .onAppear { foco = true }
    }

    /// El mosaico bajo el punto `p` de la columna, el que Rust dice que hay
    /// ahi en la misma rejilla con que se pinta.
    private func indice(en p: CGPoint, rejilla g: RejillaDeFunciones) -> Int? {
        funcionEnLaRejilla(r: g, x: Int32(p.x.rounded(.down)), y: Int32(p.y.rounded(.down))).map(Int.init)
    }

    private func tecla(_ k: KeyPress, columnas: UInt32, cuantos: Int) -> KeyPress.Result {
        guard k.modifiers.isDisjoint(with: [.command, .control, .option]) else { return .ignored }
        let t: TeclaDeFunciones
        switch k.key {
        case .leftArrow: t = .izquierda
        case .rightArrow: t = .derecha
        case .upArrow: t = .arriba
        case .downArrow: t = .abajo
        case .home: t = .inicio
        case .end: t = .fin
        case .tab: t = .tab
        case .return, .space: t = .hacer
        case .escape: t = .escape
        default: return .ignored
        }
        // Con menos mosaicos (la restringida) las cuentas son de aqui.
        if cuantos != textos.mosaicos.count {
            return teclaCorta(t, columnas: Int(max(columnas, 1)), cuantos: cuantos)
        }
        let r = teclaEnFunciones(elegida: elegida, tecla: t, columnas: columnas)
        elegida = r.elegida
        if let f = r.hacer { hacer(.nucleo(f)) }
        if r.volver {
            foco = false
            volver()
        }
        return .handled
    }

    /// Las flechas con menos mosaicos que los de siempre.
    private func teclaCorta(_ t: TeclaDeFunciones, columnas: Int, cuantos: Int) -> KeyPress.Result {
        guard cuantos > 0 else { return .ignored }
        let i = elegida.map(Int.init)
        switch t {
        case .izquierda: elegida = UInt32(max(0, (i ?? 0) - 1))
        case .derecha, .tab: elegida = UInt32(i.map { ($0 + 1) % cuantos } ?? 0)
        case .arriba: elegida = UInt32(max(0, (i ?? 0) - columnas))
        case .abajo: elegida = UInt32(min(cuantos - 1, (i ?? -columnas) + columnas))
        case .inicio: elegida = 0
        case .fin: elegida = UInt32(cuantos - 1)
        case .hacer:
            if let i, i < cuantos { hacer(entradas[i].accion) }
        case .escape:
            foco = false
            volver()
        }
        return .handled
    }

    /// «Abrir un archivo»: a «Mensajes guardados» y a su visor, como lo que
    /// se abre desde Archivos (`AbrirFicheroDeFuera`).
    private func abrirArchivo(_ url: URL) {
        let accedido = url.startAccessingSecurityScopedResource()
        Task {
            defer { if accedido { url.stopAccessingSecurityScopedResource() } }
            guard let chat = await HacerFuncion.destino(almacen, abierto) else { return }
            await AbrirFicheroDeFuera.abrir(url, en: chat, almacen: almacen)
        }
    }

    /// **Hace lo del mosaico** (de Pro sin Pro: se ofrece Pro).
    private func hacer(_ a: AccionDeMosaico) {
        let id = EntradaDeFunciones.delCatalogo(a)
        guard Disponible.puede(id) else { return Disponible.ofrecerPro(id) }
        switch a {
        case let .nucleo(f): hacer(f)
        case .abrir: abriendo = true
        case .asistente: Navegacion.compartida.abrirFuncion(.asistente)
        case .mesa: Navegacion.compartida.abrirFuncion(.mesa)
        }
    }

    private func hacer(_ f: FuncionDeLaLista) {
        // Un archivo de Archivos en su visor (el selector de siempre).
        if f == .abrir { abriendo = true } else { HacerFuncion.hacer(f, almacen: almacen, abierto: abierto) }
    }
}

/// **Lo que hace cada funcion**, desde la rejilla y desde la barra de abajo.
@MainActor
enum HacerFuncion {
    /// **Hace la funcion**: cada una a su seccion o a su hoja, como hacian
    /// los botones de la cabecera de la lista; el chat sigue a lo suyo.
    /// `abierto`: el chat abierto (sin ninguno, «Mensajes guardados»).
    static func hacer(_ f: FuncionDeLaLista, almacen: Almacen, abierto: String?) {
        let nav = Navegacion.compartida
        switch f {
        case .grabar:
            _ = Task<Void, Never> {
                guard let chat = await destino(almacen, abierto) else { return }
                GrabarClase.abrir(chat: chat, almacen: almacen)
            }
        case .lienzo: _ = Task<Void, Never> { await nuevoLienzo(almacen, abierto) }
        case .tareas: nav.abrirFuncion(.tareas)
        // Con las Lecciones dentro (su pestana), como el PC; en Android el
        // mosaico Timeline abre las lecciones.
        case .timeline: nav.abrirFuncion(.timeline)
        case .horario: VistaTareas.abrir(vista: .horario)
        case .galeria: nav.abrirFuncion(.galeria)
        case .figuras: VistaFiguras.abrir(almacen: almacen, chat: abierto)
        // Todos los cuadernos de todos los chats (Windows cef497e9).
        case .cuadernos: VistaCuadernos.abrir(almacen: almacen)
        // Un lienzo en hojas A4 de cuaderno (Windows 0d291f7b).
        case .cuadernoDelLienzo: _ = Task<Void, Never> { await nuevoLienzo(almacen, abierto, cuaderno: true) }
        // El selector lo ensena la rejilla.
        case .abrir: break
        // Ajustes › Apariencia, «¿Qué color de tema quieres?».
        case .color: nav.abrirFuncion(.ajustes)
        }
    }

    /// El chat abierto o, sin ninguno, «Mensajes guardados».
    static func destino(_ almacen: Almacen, _ abierto: String?) async -> String? {
        if let abierto { return abierto }
        if let g = almacen.chats.first(where: \.esGuardados) { return g.id }
        let nucleo = almacen.nucleo
        return await Task.detached(priority: .userInitiated) { try? nucleo.chatGuardados().id }.value
    }

    /// **Nuevo lienzo**: uno en blanco en el chat abierto (sale en su
    /// conversacion, como el «Lienzo» del clip) o, sin chat abierto, en
    /// «Mensajes guardados»; y se abre al momento a pantalla completa.
    private static func nuevoLienzo(_ almacen: Almacen, _ abierto: String?, cuaderno: Bool = false) async {
        guard Compra.deja(.cosa) else { return }
        guard let chat = await destino(almacen, abierto) else {
            return almacen.ponerError("No se pudo crear el lienzo")
        }
        let creado: MensajeChat?
        if cuaderno {
            // Primero se elige el papel (Windows de727cc9); cancelado, nada.
            guard let papel = await ElegirPapel.preguntar() else { return }
            let nucleo = almacen.nucleo
            creado = try? await Task.detached {
                try nucleo.crearCuadernoConPapel(chat: chat, pauta: papel.pauta, tamano: papel.tamano,
                                                 horizontal: papel.horizontal, color: papel.color)
            }.value
            if let creado {
                almacen.anadir([creado], en: chat)
                Compra.apuntar(.cosa)
            }
        } else {
            creado = await almacen.crearLienzo(en: chat)
        }
        guard let m = creado else { return }
        // Sube en la lista, como en Windows (`subir_en_la_lista`).
        await almacen.cargarChats()
        Navegacion.compartida.abrir(.lienzo(chat: chat, mensaje: m, foto: nil))
    }
}

/// Un mosaico: rectangulo redondeado del color del buscador con el circulo
/// de color y su icono en blanco, el titulo y debajo su linea. Bajito, el
/// icono a la izquierda del titulo y sin la linea; muy estrecho, solo el
/// circulo. Con el puntero encima, el color de fila resaltada; elegido con
/// el teclado, el de fila elegida con el texto en blanco.
struct MosaicoFuncion: View {
    let mosaico: EntradaDeFunciones
    let medidas: MedidasDeFunciones
    let soloIconos: Bool
    let conDetalle: Bool
    let elegido: Bool
    let sobre: Bool

    private var lado: CGFloat { CGFloat(medidas.iconoLado) }
    private var relleno: CGFloat { CGFloat(medidas.relleno) }

    var body: some View {
        let forma = RoundedRectangle(cornerRadius: CGFloat(medidas.radio))
        let fondo = elegido ? Paleta.proyectos.filaElegida : sobre ? Paleta.proyectos.filaEncima : Paleta.proyectos.buscador
        let colorTexto = elegido ? Color.white : Paleta.proyectos.texto
        let colorDetalle = elegido ? Color.white.opacity(0.8) : Paleta.proyectos.apagado
        ZStack(alignment: .topLeading) {
            forma.fill(fondo)
            if soloIconos {
                circulo.frame(maxWidth: .infinity, maxHeight: .infinity)
            } else if conDetalle {
                // De arriba abajo: el icono, el titulo y su linea.
                VStack(alignment: .leading, spacing: 0) {
                    circulo
                    Text(mosaico.titulo)
                        .font(.system(size: CGFloat(medidas.tamTitulo)))
                        .foregroundStyle(colorTexto)
                        .lineLimit(1)
                        .padding(.top, 8)
                    Text(mosaico.detalle)
                        .font(.system(size: CGFloat(medidas.tamDetalle)))
                        .foregroundStyle(colorDetalle)
                        .lineLimit(1)
                        .truncationMode(.tail)
                        .padding(.top, 2)
                }
                .padding(relleno)
            } else {
                HStack(spacing: 10) {
                    circulo
                    Text(mosaico.titulo)
                        .font(.system(size: CGFloat(medidas.tamTitulo)))
                        .foregroundStyle(colorTexto)
                        .lineLimit(1)
                    Spacer(minLength: 0)
                }
                .padding(.horizontal, relleno)
                .frame(maxHeight: .infinity)
            }
        }
        .contentShape(forma)
        .hoverEffect(.highlight)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(mosaico.titulo)
        .accessibilityHint(mosaico.detalle)
        .accessibilityAddTraits(.isButton)
    }

    /// El circulo de color con el icono en blanco: el mismo de dia y de noche.
    private var circulo: some View {
        IconoMaterial(nombre: mosaico.icono, lado: lado * 0.58)
            .foregroundStyle(Color.white)
            .frame(width: lado, height: lado)
            .background(Color(hex: mosaico.color), in: Circle())
    }
}

/// **El interruptor Chat · Funciones** (`InterruptorChatFunciones` de
/// Android y `pixpin_ui::interruptor` de Windows): una sola pastilla de
/// cristal con las dos partes y la puesta del color de lo puesto.
/// «Funciones» se queda puesta como una pestana: la lista se cambia por la
/// rejilla de Funciones; «Chat» devuelve la lista.
struct InterruptorChatFunciones: View {
    @Binding var funciones: Bool

    var body: some View {
        HStack(spacing: 0) {
            ParteInterruptor(titulo: TextosFunciones.actuales.interruptorChat, puesta: !funciones) {
                funciones = false
            }
            ParteInterruptor(titulo: TextosFunciones.actuales.interruptorFunciones, puesta: funciones) {
                funciones = true
            }
        }
        .padding(3)
        .cristal()
        .animation(.easeOut(duration: 0.15), value: funciones)
    }
}

/// Una parte del interruptor: puesta, en la capsula del color de lo puesto
/// con el texto en blanco; si no, plana con el texto del modo.
struct ParteInterruptor: View {
    let titulo: String
    let puesta: Bool
    let accion: () -> Void

    var body: some View {
        Button(action: accion) {
            Text(titulo)
                .font(.system(size: 15, weight: puesta ? .semibold : .regular))
                .foregroundStyle(puesta ? Color.white : Color.primary.opacity(0.8))
                .lineLimit(1)
                .fixedSize()
                .padding(.horizontal, 14)
                .frame(height: 34)
                .background(puesta ? Color.accentColor : Color.clear, in: Capsule())
                .contentShape(Capsule())
        }
        .buttonStyle(.plain)
        .hoverEffect(.highlight)
        .accessibilityAddTraits(puesta ? .isSelected : [])
    }
}
