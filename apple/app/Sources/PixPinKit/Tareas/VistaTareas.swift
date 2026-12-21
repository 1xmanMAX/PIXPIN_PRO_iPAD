// Las tareas de todos los chats en el iPad (`VentanaTareas` del Mac, la de
// Windows): la barra comun con el conmutador de las **tres vistas**
// (Windows 5139e5d, 25-oct-2026): **Tarjetas** (cada lista con lo pendiente
// en cuadrados, con su primera foto de fondo, y lo hecho plegado),
// **Kanban** (una columna por lista) y **Horario** (el calendario semanal de
// las clases, `VistaHorarioIPad`, con las tareas con hora como chapitas).
// La vista se guarda con la palabra de Windows (lo que el iPad guardaba
// antes, «Por fecha» o «Por lista», abre en las tarjetas). Con teclado,
// ⌃⌘T, ⌃⌘K y ⌃⌘H cambian de vista, como en el Mac.
//
// Fuera del Horario, el buscador (texto o `#etiqueta`) y, debajo, la caja
// para apuntar en el Inbox de «Mensajes guardados» (o en la lista de una
// asignatura), con fotos.
//
// Con el dedo: tocar la casilla la marca; mantenerla pulsada da el menu:
// corregir, urgencia, etiquetas, recordarla (`⏰`, la hace sonar el vigia
// de `Recordatorios`), moverla a otra lista, ver su chat y borrar (con
// deshacer). Una tarjeta se arrastra a otra columna del Kanban para
// pasarla a esa lista.
//
// Todo lo cambia el nucleo en el mensaje de su chat (`ModeloTareas`, en
// `Tareas.swift`): es lo que viaja a los demas aparatos.
//
// **Lo tachado se queda en su sitio** (Windows 8ce1927, Mac 8885dcd): se
// guarda al momento, pero las tarjetas no se mueven bajo el dedo hasta
// salir de Tareas (otra seccion, la app al fondo), volver a pedirla, otra
// vista u otra busqueda (`TareasQuietas` del nucleo).
//
// **Las asignaturas, con su lista** (Windows 71bf70f): la de cada
// asignatura sale aunque este vacia, cada encabezado tiene su «+» (lo
// apuntado va a esa lista) y el libro de la caja elige entre el Inbox, las
// asignaturas y las demas listas (`destinosDeTareas`).

import PhotosUI
import PixPinCore
import SwiftUI
import UIKit
import UniformTypeIdentifiers

public struct VistaTareas: View {
    @StateObject private var modelo: ModeloTareas
    /// El horario semanal de la vista Horario.
    @StateObject private var semana: ModeloSemana
    /// La vista elegida, con la palabra de Windows (`tareas-vista.txt`).
    @AppStorage("PixPinTareasVista") private var vistaGuardada = "kanban"
    /// En el Horario, si se ve el domingo (el boton de la barra).
    @AppStorage("PixPinHorarioDomingo") private var conDomingo = false
    @State private var nueva = ""
    @State private var imagenes: [URL] = []
    @State private var elegidas: [PhotosPickerItem] = []
    /// El clip: las fotos o los archivos que se estan eligiendo.
    @State private var eligiendoFotos = false
    @State private var eligiendoArchivos = false
    /// El microfono (Windows e766ffbd, Android 0.280): dicta y guarda la
    /// grabacion como adjunto de la tarea, para «Con mi voz».
    @StateObject private var dictado = DictadoAsistente()
    /// Donde se apunta: vacio el Inbox, o una asignatura (Windows, 18-oct).
    @State private var destino = ""
    @State private var asignaturas: [String] = []
    /// La tarea que se esta corrigiendo, la que pide etiqueta o fecha.
    @State private var corrigiendo: TareaConLista?
    @State private var etiquetando: TareaConLista?
    @State private var fechando: TareaConLista?
    /// La tarea que se ensena en las tarjetas (una chapita del Horario).
    @State private var resaltada: String?
    /// El horario como texto (`horario.md`).
    @State private var horarioComoTexto = false
    /// La campana de lo que va a sonar.
    @State private var campana = false
    /// «＋ Nuevo grupo» abierto (Windows e766ffbd, Android 0.280, el Mac e4c43bd0).
    @State private var creandoGrupo = false
    /// La lista abierta desde el chat: lo apuntado va a ella (Windows
    /// `apuntar_en`, Mac b897291), hasta que se elija otro destino.
    @State private var apuntarEn: ListaTareas?
    /// La lista pedida que aun no se ha leido (la seccion recien abierta).
    @State private var pedida: String?
    @ObservedObject private var calendario = CalendarioDelIPad.compartido
    @Environment(\.horizontalSizeClass) private var clase
    @Environment(\.scenePhase) private var fase
    @FocusState private var enLaCaja: Bool

    public init(almacen: Almacen) {
        _modelo = StateObject(wrappedValue: ModeloTareas(nucleo: almacen.nucleo))
        _semana = StateObject(wrappedValue: ModeloSemana(nucleo: almacen.nucleo))
    }

    /// (En minusculas: el iPad guardaba «Kanban» con mayuscula.)
    private var vista: VistaDeTareas { vistaTareasDeTexto(texto: vistaGuardada.lowercased()) }

    private func cambiarVista(_ v: VistaDeTareas) {
        if v == .horario, vista != .horario { semana.abrir() }
        if v != .horario, vista == .horario {
            // Pudo nacer una asignatura en el Horario: para apuntar en ella.
            _ = Task<Void, Never> { asignaturas = await ModeloTareas.asignaturasFuera(de: modelo) }
        }
        // Otra vista es mirar de otra manera: lo tachado, a «Hechas».
        if v != vista { modelo.soltarQuietas() }
        vistaGuardada = vistaTareasComoTexto(vista: v)
    }

    /// Lo que esta elegido ahora en la caja (`destino::elegido` de Windows):
    /// la asignatura si hay una, si no la lista, y si no el Inbox.
    private var elegido: DestinoTarea {
        if !destino.isEmpty { return .asignatura(nombre: destino) }
        if let l = apuntarEn { return .lista(clave: "\(l.chat)/\(l.mensaje)") }
        return .inbox
    }

    /// Lo elegido en el libro o con el «+» de una lista (`elegir_destino`
    /// de Windows): adonde va lo que se apunte en la caja.
    private func elegirDestino(_ d: DestinoTarea) {
        switch d {
        case .inbox:
            destino = ""
            apuntarEn = nil
        case let .asignatura(nombre):
            destino = nombre
            apuntarEn = nil
        case let .lista(clave):
            destino = ""
            apuntarEn = modelo.lista(clave: clave)
        }
    }

    /// El «+» del encabezado de la lista `l`: lo apuntado va a ella (la de
    /// una asignatura, como su asignatura, que sigue a su enlace).
    private func apuntarEnLaLista(_ l: ListaTareas) {
        if vista == .horario { cambiarVista(.kanban) }
        elegirDestino(destinoDeLaLista(l: l, asignaturas: asignaturas))
        enLaCaja = true
    }

    private var eleccion: Binding<VistaDeTareas> {
        Binding(get: { vista }, set: { cambiarVista($0) })
    }

    /// La vista pedida desde fuera (el mosaico Horario de Funciones, el
    /// pedido `ventana horario`).
    private func irAVista(_ texto: String?) {
        guard let texto else { return }
        VistaTareas.vistaPedida = nil
        cambiarVista(vistaTareasDeTexto(texto: texto))
    }

    /// **Abre una lista pedida** (tocada en el chat), como Windows y el Mac
    /// (b897291): NO se busca (buscarla por su nombre la dejaba vacia: buscar
    /// solo mira el texto de cada tarea); se ensenan todas, se va hasta ella
    /// y lo apuntado va a ella. Desde el Horario pasa a las tarjetas.
    private func irALista(_ clave: String?) {
        guard let clave, !clave.isEmpty else { return }
        VistaTareas.listaPedida = nil
        if vista == .horario { cambiarVista(.kanban) }
        pedida = clave
        resolverPedida()
    }

    /// La pedida, si ya esta leida (si no, se espera a `cargar`).
    private func resolverPedida() {
        guard let clave = pedida, modelo.cargado else { return }
        pedida = nil
        // La clave (`chat/mensaje`), o solo el mensaje.
        let mensaje = clave.split(separator: "/").last.map(String.init) ?? clave
        guard let l = modelo.lista(clave: clave) ?? modelo.listas.first(where: { $0.mensaje == mensaje }) else { return }
        // Volver a pedir Tareas (una lista tocada en el chat) es volver: lo
        // tachado mientras se estaba fuera ya no se queda arriba.
        modelo.soltarQuietas()
        modelo.busqueda = ""
        destino = ""
        apuntarEn = l
        resaltada = l.tareas.first(where: { !$0.hecha }).map { TareaConLista(lista: l, tarea: $0).id }
    }

    public var body: some View {
        VStack(spacing: 0) {
            cabecera
            if clase == .compact { barraCompacta }
            if vista == .horario {
                VistaHorarioIPad(modelo: semana, tareas: modelo, dias: conDomingo ? 7 : 6,
                                 alPulsarTarea: { t in
                                     // La chapita: esa tarea en las tarjetas.
                                     modelo.busqueda = ""
                                     resaltada = t.id
                                     cambiarVista(.kanban)
                                 },
                                 abrirEnTareas: { nombre in
                                     // Su lista (la de su enlace, Windows
                                     // 71bf70f), y lo apuntado va a ella.
                                     if let l = modelo.listaDeAsignatura(nombre) {
                                         irALista("\(l.chat)/\(l.mensaje)")
                                     } else {
                                         modelo.busqueda = nombre
                                         cambiarVista(.kanban)
                                     }
                                     destino = nombre
                                     apuntarEn = nil
                                 })
            } else {
                caja
                if let quedara = ComoQuedaraTarea.vista(nueva) {
                    // Mientras se escribe, como quedara (lo entiende el nucleo).
                    Text(quedara)
                        .font(.system(size: 12.5))
                        .foregroundStyle(Paleta.v2.gris)
                        .lineLimit(1)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(.leading, 46).padding(.trailing, 16).padding(.bottom, 8)
                        .background(Paleta.v2.fondo)
                        .accessibilityLabel("Quedará así: \(quedara)")
                }
                Paleta.v2.linea.frame(height: 1)
                Group {
                    // Solo el Kanban: la rejilla de Tarjetas se quito (Windows
                    // aaf73429, Android a05992b9, Mac ceabe1d).
                    if clase == .compact {
                        // En el movil (como Android): las columnas de lado.
                        KanbanDeLado(modelo: modelo, acciones: acciones, alApuntarEn: { apuntarEnLaLista($0) })
                    } else {
                        TableroKanban(modelo: modelo, acciones: acciones, alApuntarEn: { apuntarEnLaLista($0) })
                    }
                }
                .background(Paleta.v2.fondo)
                .refreshable { await modelo.cargar() }
                .overlay {
                    // Sin nada que ensenar y sin buscar (las listas de las
                    // asignaturas salen aunque esten vacias).
                    if modelo.cargado, modelo.grupos.isEmpty,
                       modelo.busqueda.trimmingCharacters(in: .whitespaces).isEmpty {
                        ContentUnavailableView("Sin tareas", systemImage: "checklist",
                                               description: Text("Las listas de tareas de tus chats aparecen aquí."))
                    }
                }
            }
        }
        .ventanaConCabecera()
        .background {
            // ⌃⌘T, ⌃⌘K y ⌃⌘H: las vistas (el Ctrl+T/K/H de Windows).
            ForEach(VistaDeTareas.todas, id: \.self) { v in
                Button(v.rotulo) { cambiarVista(v) }
                    .keyboardShortcut(KeyEquivalent(v.letraAtajo), modifiers: [.control, .command])
                    .hidden()
            }
        }
        .overlay(alignment: .bottom) {
            if let t = modelo.borrada {
                AvisoAbajo(texto: "Borrada: \(t.tarea.texto)") { Task { await modelo.deshacer() } }
            } else if let e = modelo.error {
                AvisoAbajo(texto: e, esError: true)
            } else if let a = modelo.avisoGrupo {
                // Lo que se acaba de archivar (o de volver), con su «Deshacer».
                AvisoAbajo(texto: a.texto, deshacer: a.deshacer.isEmpty ? nil : { Task { await modelo.deshacerArchivo() } })
            }
        }
        .sheet(isPresented: $creandoGrupo) {
            NuevoGrupoIPad(modelo: modelo) { clave in
                creandoGrupo = false
                Task {
                    await modelo.cargar()
                    irALista(clave)
                }
            }
            .presentationDetents([.medium, .large])
        }
        .onChange(of: claveElegida, initial: true) { _, k in modelo.elegida = k }
        .task {
            ArranqueOrganizar.apuntar()
            await modelo.cargar()
            asignaturas = await ModeloTareas.asignaturasFuera(de: modelo)
        }
        .onAppear {
            irAVista(VistaTareas.vistaPedida?.rawValue)
            irALista(VistaTareas.listaPedida)
        }
        .onReceive(NotificationCenter.default.publisher(for: .pixpinAbrirListaTareas)) { irALista($0.object as? String) }
        .onChange(of: modelo.cargado) { _, _ in resolverPedida() }
        .onChange(of: destino) { _, d in if !d.isEmpty { apuntarEn = nil } }
        .onReceive(NotificationCenter.default.publisher(for: .pixpinAbrirVistaTareas)) { irAVista($0.object as? String) }
        .onReceive(NotificationCenter.default.publisher(for: .pixpinTrajoCambios)) { _ in
            Task { await modelo.cargar() }
        }
        .onReceive(NotificationCenter.default.publisher(for: .pixpinTareasCambiadas)) { n in
            // Sin chat: el vigia del horario creo o renombro las listas de
            // las asignaturas.
            let sinChat = n.object == nil
            _ = Task<Void, Never> {
                await modelo.cargar()
                if sinChat { asignaturas = await ModeloTareas.asignaturasFuera(de: modelo) }
            }
        }
        // Salir de Tareas (otra seccion, la app al fondo) es como cerrar la
        // ventana en el Mac: lo tachado se va a «Hechas».
        .onDisappear { modelo.soltarQuietas() }
        .onChange(of: fase) { _, f in if f == .background { modelo.soltarQuietas() } }
        .onChange(of: elegidas) { _, items in
            guard !items.isEmpty else { return }
            elegidas = []
            Task { await traer(items) }
        }
        .photosPicker(isPresented: $eligiendoFotos, selection: $elegidas, matching: .images)
        .fileImporter(isPresented: $eligiendoArchivos, allowedContentTypes: [.item], allowsMultipleSelection: true) { r in
            if case let .success(urls) = r { traerArchivos(urls) }
        }
        .onDisappear { dictado.parar() }
        .sheet(item: $corrigiendo) { t in
            HojaTexto(titulo: "Corregir la tarea", pista: "Tarea", inicial: t.tarea.texto,
                      boton: "Guardar") { nuevo in Task { await modelo.editar(t, a: nuevo) } }
        }
        .sheet(item: $etiquetando) { t in
            HojaTexto(titulo: "Añadir etiqueta", pista: "#etiqueta", inicial: "", boton: "Añadir") { e in
                Task { await modelo.editar(t, a: ModeloTareas.conEtiqueta(t.tarea.texto, e)) }
            }
        }
        .sheet(item: $fechando) { t in
            HojaFecha(inicial: t.tarea.recuerda.map(fechaDeLocales) ?? Date().addingTimeInterval(3600)) { cuando in
                Task { await modelo.recordar(t, en: cuando) }
            }
        }
        .sheet(isPresented: $horarioComoTexto) {
            HojaTextoHorario(inicial: semana.texto() ?? "") { semana.escribir($0) }
        }
    }

    /// La barra comun de Windows (`Cabecera`): el conmutador de vistas y lo
    /// propio de cada una (releer; en el Horario, «Domingo», la nota de voz
    /// de la proxima clase, el calendario del iPad y «Como texto»).
    @ViewBuilder private var cabecera: some View {
        if clase == .compact {
            cabeceraCompacta
        } else {
            cabeceraAncha
        }
    }

    private var cabeceraAncha: some View {
        let compacta = clase == .compact
        return Cabecera("Tareas", subtitulo: subtitulo,
                        buscador: vista == .horario ? nil
                            : BuscadorCabecera($modelo.busqueda, pista: "Buscar: texto o #etiqueta")) {
            SegmentosCabecera(VistaDeTareas.todas.map { ($0, $0.rotulo) }, eleccion: eleccion)
                .help(VistaDeTareas.todas.map(\.pista).joined(separator: "\n"))
            if vista == .horario {
                BotonCabecera(icono: "calendar", rotulo: compacta ? "" : "Domingo",
                              ayuda: conDomingo ? "Quitar el domingo" : "Ver el domingo", activo: conDomingo) {
                    conDomingo.toggle()
                }
                BotonCabecera(icono: "mic", rotulo: "", ayuda: "Nota de voz para la próxima clase") {
                    HorarioIPad.grabarParaLaProxima(nucleo: semana.nucleo)
                }
                BotonCabecera(icono: "calendar.badge.clock", rotulo: "",
                              ayuda: calendario.activo ? "Dejar de avisar de los eventos del calendario del \(esteAparato)"
                                  : "Avisar también de los eventos del calendario del \(esteAparato)",
                              activo: calendario.activo) {
                    _ = Task<Void, Never> {
                        await calendario.alternar()
                        semana.releer()
                    }
                }
                BotonCabecera(icono: "pencil", rotulo: compacta ? "" : "Como texto",
                              ayuda: "Editar el horario como texto") { horarioComoTexto = true }
            } else {
                // «Archivados: N» (Windows b8d50fb9): cada uno vuelve al tablero.
                if !modelo.archivadas.isEmpty {
                    Menu { menuArchivados } label: {
                        Text(Lengua.t("kanban-archivados", ["n": "\(modelo.archivadas.count)"]))
                            .font(.callout)
                            .foregroundStyle(Paleta.v2.cuerpo)
                    }
                    .fixedSize()
                }
                // «＋ Nuevo grupo» (Android 0.280): su nombre y su uso.
                BotonCabecera(icono: "plus.rectangle.on.rectangle", ayuda: Lengua.t("kanban-nuevo-grupo")) { creandoGrupo = true }
                // La campana: lo que va a sonar (Windows a0d35a83, Mac 130eea2).
                BotonCabecera(icono: "bell", ayuda: Lengua.t("rec-proximos")) { campana.toggle() }
                    .popover(isPresented: $campana) { CampanaRecordatorios().presentationCompactAdaptation(.popover) }
                BotonCabecera(icono: "arrow.clockwise", ayuda: "Releer (⌘R)") { Task { await modelo.cargar() } }
                    .keyboardShortcut("r")
            }
        }
    }

    /// Los grupos archivados, para traerlos de vuelta.
    @ViewBuilder private var menuArchivados: some View {
        Text(Lengua.t("kanban-archivados-titulo"))
        ForEach(modelo.archivadas, id: \.mensaje) { l in
            let hechas = l.tareas.filter { $0.nivel == 0 && $0.hecha }.count
            let total = l.tareas.filter { $0.nivel == 0 }.count
            Button("↩ " + Lengua.t("kanban-recuperar-desc", ["nombre": l.titulo]) + " · " + l.nombreChat + " · "
                   + Lengua.t("kanban-hechas-de", ["hechas": "\(hechas)", "total": "\(total)"])) {
                Task { await modelo.recuperar(l) }
            }
        }
    }

    /// **El grupo elegido en el tablero** (`clave_elegida` de Windows
    /// b8d50fb9): la lista de la asignatura o la elegida; en el horario,
    /// ninguno. Mientras se mira, no se archiva.
    private var claveElegida: String? {
        guard vista != .horario else { return nil }
        if !destino.isEmpty { return modelo.listaDeAsignatura(destino).map { "\($0.chat)/\($0.mensaje)" } }
        return apuntarEn.map { "\($0.chat)/\($0.mensaje)" }
    }

    /// **En el movil** (iPhone, o el iPad muy estrecho): la barra solo con
    /// el titulo y un boton (releer, o el «⋯» del Horario con lo suyo); el
    /// conmutador de vistas y el buscador bajan a su fila (`barraCompacta`).
    private var cabeceraCompacta: some View {
        Cabecera("Tareas", subtitulo: subtitulo) {
            if vista == .horario {
                Menu {
                    Toggle(isOn: $conDomingo) { Label("Domingo", systemImage: "calendar") }
                    Button { HorarioIPad.grabarParaLaProxima(nucleo: semana.nucleo) } label: {
                        Label("Nota de voz para la próxima clase", systemImage: "mic")
                    }
                    Toggle(isOn: Binding(get: { calendario.activo }, set: { _ in
                        _ = Task<Void, Never> {
                            await calendario.alternar()
                            semana.releer()
                        }
                    })) {
                        Label("Avisar de los eventos del calendario", systemImage: "calendar.badge.clock")
                    }
                    Button { horarioComoTexto = true } label: { Label("Como texto", systemImage: "pencil") }
                } label: {
                    Image(systemName: "ellipsis")
                        .font(.system(size: 15))
                        .foregroundStyle(Paleta.v2.texto)
                        .frame(width: 40, height: 40)
                        .background(Paleta.v2.caja, in: RoundedRectangle(cornerRadius: 10))
                }
                .accessibilityLabel(Lengua.t("v2menus-mas"))
            } else {
                // La campana: lo que va a sonar (Windows a0d35a83, Mac 130eea2).
                BotonCabecera(icono: "bell", ayuda: Lengua.t("rec-proximos")) { campana.toggle() }
                    .popover(isPresented: $campana) { CampanaRecordatorios().presentationCompactAdaptation(.popover) }
                // En el movil, «⋯»: nuevo grupo, los archivados y releer.
                Menu {
                    Button { creandoGrupo = true } label: {
                        Label(Lengua.t("kanban-nuevo-grupo"), systemImage: "plus.rectangle.on.rectangle")
                    }
                    if !modelo.archivadas.isEmpty {
                        Menu { menuArchivados } label: {
                            Label(Lengua.t("kanban-archivados", ["n": "\(modelo.archivadas.count)"]), systemImage: "archivebox")
                        }
                    }
                    Button { Task { await modelo.cargar() } } label: {
                        Label("Releer", systemImage: "arrow.clockwise")
                    }
                } label: {
                    Image(systemName: "ellipsis")
                        .font(.system(size: 15))
                        .foregroundStyle(Paleta.v2.texto)
                        .frame(width: 40, height: 40)
                        .background(Paleta.v2.caja, in: RoundedRectangle(cornerRadius: 10))
                }
                .accessibilityLabel(Lengua.t("v2menus-mas"))
            }
        }
    }

    /// La fila de debajo de la barra en el movil: las tres vistas a todo lo
    /// ancho y, fuera del Horario, el buscador.
    private var barraCompacta: some View {
        VStack(spacing: 8) {
            SegmentosCabecera(VistaDeTareas.todas.map { ($0, $0.rotulo) }, eleccion: eleccion)
            if vista != .horario {
                CajaBuscador(buscador: BuscadorCabecera($modelo.busqueda, pista: "Buscar: texto o #etiqueta"))
            }
        }
        .frame(maxWidth: .infinity)
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .background(Paleta.v2.fondo)
    }

    private var subtitulo: String {
        if vista == .horario { return semana.subtitulo }
        let pendientes = modelo.listas.reduce(0) { $0 + Int($1.pendientes) }
        let listas = modelo.listas.count == 1 ? "1 lista" : "\(modelo.listas.count) listas"
        return "\(listas) · \(pendientes) pendientes"
    }

    /// La caja de apuntar (`urgente`, `#etiqueta`, `recordar a las 5`…: lo
    /// entiende el nucleo como en Windows).
    private var caja: some View {
        HStack(spacing: 10) {
            if clase != .compact {
                Image(systemName: "plus.circle.fill").foregroundStyle(Paleta.v2.acento).font(.system(size: 20))
            }
            TextField("", text: $nueva,
                      prompt: Text(pistaDeLaCaja).foregroundStyle(Paleta.v2.gris))
                .textFieldStyle(.plain)
                .foregroundStyle(Paleta.v2.texto)
                .submitLabel(.done)
                .focused($enLaCaja)
                .onSubmit(apuntar)
            if !imagenes.isEmpty {
                Button { imagenes = [] } label: {
                    Label("\(imagenes.count)", systemImage: "xmark.circle")
                }
                .buttonStyle(.plain)
                .foregroundStyle(Paleta.v2.cuerpo)
                .accessibilityLabel("\(imagenes.count) adjuntos; tocar para quitarlos")
            }
            // El libro (Windows 71bf70f, `destino::opciones`): el Inbox, las
            // asignaturas del horario y todas las demas listas.
            libro
            // El clip: fotos y cualquier archivo, en un solo boton.
            Menu {
                Button { eligiendoFotos = true } label: {
                    Label(Lengua.t("tareas-adjuntar-galeria"), systemImage: "photo")
                }
                Button { eligiendoArchivos = true } label: {
                    Label(Lengua.t("tareas-adjuntar-archivo"), systemImage: "folder")
                }
            } label: {
                Image(systemName: "paperclip").font(.system(size: 17)).frame(minWidth: 28, minHeight: 28)
            }
            .foregroundStyle(Paleta.v2.gris)
            .accessibilityLabel(Lengua.t("tareas-adjuntar"))
            Button(action: microfono) {
                Image(systemName: dictado.escuchando ? "mic.fill" : "mic")
                    .font(.system(size: 17)).frame(minWidth: 28, minHeight: 28)
            }
            .buttonStyle(.plain)
            .foregroundStyle(dictado.escuchando ? Color.red : Paleta.v2.gris)
            .accessibilityLabel(dictado.escuchando ? "Dejar de dictar" : "Dictar la tarea")
            BotonCabecera(icono: clase == .compact ? "arrow.up" : nil, rotulo: clase == .compact ? "" : "Apuntar",
                          ayuda: "Apuntar", activo: true, accion: apuntar)
                .disabled(nueva.trimmingCharacters(in: .whitespaces).isEmpty && imagenes.isEmpty)
        }
        .padding(.horizontal, clase == .compact ? 12 : 16)
        .padding(.vertical, 10)
        .background(Paleta.v2.fondo)
    }

    /// **El libro** de la caja: adonde va lo apuntado (el Inbox, una
    /// asignatura o cualquier lista), marcado si no es el Inbox.
    private var libro: some View {
        let opciones = destinosDeTareas(inbox: Lengua.t("tareas-sin-asignatura"), asignaturas: asignaturas,
                                        listas: modelo.listas, elegido: elegido)
        return Menu {
            ForEach(Array(opciones.enumerated()), id: \.offset) { _, o in
                Button { elegirDestino(o.destino) } label: {
                    if o.destino == elegido {
                        Label(o.rotulo, systemImage: "checkmark")
                    } else {
                        Text(o.rotulo)
                    }
                }
            }
        } label: {
            Image(systemName: elegido == .inbox ? "book.closed" : "book.closed.fill")
                .font(.system(size: 17))
                .foregroundStyle(elegido == .inbox ? Paleta.v2.gris : Paleta.v2.acento)
                .frame(minWidth: 28, minHeight: 28)
        }
        .accessibilityLabel(pistaDelDestino)
        .help(pistaDelDestino)
    }

    /// Lo que pone la caja vacia: adonde ira lo apuntado (el «+» de una
    /// lista o el libro la cambian).
    private var pistaDeLaCaja: String {
        if let l = apuntarEn, destino.isEmpty {
            return Lengua.t("tareas-apuntar-en-pista", ["lista": l.titulo.isEmpty ? "Tareas" : l.titulo])
        }
        if !destino.isEmpty { return "Nueva tarea de \(destino)…" }
        return clase == .compact ? "Apuntar (urgente, #etiqueta, a las 5)"
            : "Apuntar en el Inbox (urgente, #etiqueta, recordar a las 5)"
    }

    /// La pista del libro (`tareas-destino-pista`), con lo elegido detras.
    private var pistaDelDestino: String {
        let pista = Lengua.t("tareas-destino-pista")
        if !destino.isEmpty { return "\(pista): \(destino)" }
        if let l = apuntarEn { return "\(pista): \(l.titulo.isEmpty ? "Tareas" : l.titulo)" }
        return pista
    }

    private func acciones(_ t: TareaConLista) -> AccionesTarea {
        AccionesTarea(
            marcar: { h in Task { await modelo.marcar(t, hecha: h) } },
            recordar: { c in Task { await modelo.recordar(t, en: c) } },
            nivel: { n in Task { await modelo.ponerNivel(t, n) } },
            subtarea: { s, a in
                let y = TareaConLista(lista: t.lista, tarea: s)
                Task {
                    switch a {
                    case let .marcar(h): await modelo.marcar(y, hecha: h)
                    case let .anadir(texto): await modelo.anadirSubtarea(y, texto)
                    case .subir: await modelo.moverSubtarea(y, arriba: true)
                    case .bajar: await modelo.moverSubtarea(y, arriba: false)
                    case .quitar: await modelo.borrar(y)
                    }
                }
            },
            elegirHora: { fechando = t },
            corregir: { corrigiendo = t },
            urgencia: { u in Task { await modelo.editar(t, a: ModeloTareas.conUrgencia(t.tarea.texto, u)) } },
            etiquetar: { etiquetando = t },
            quitarEtiqueta: { e in Task { await modelo.editar(t, a: ModeloTareas.sinEtiqueta(t.tarea.texto, e)) } },
            borrar: { Task { await modelo.borrar(t) } },
            mover: { l in Task { await modelo.mover(t, a: l) } },
            verEnChat: { Navegacion.compartida.irAlChat(t.lista.chat, mensaje: t.lista.mensaje) },
            pinear: { PinesDeTareasIPad.compartidos.abrir(t, nucleo: modelo.nucleoParaLeer) }
        )
    }

    private func apuntar() {
        let texto = nueva
        let fotos = imagenes
        guard !texto.trimmingCharacters(in: .whitespaces).isEmpty || !fotos.isEmpty else { return }
        nueva = ""
        imagenes = []
        let donde = destino
        let lista = donde.isEmpty ? apuntarEn : nil
        Task {
            await modelo.apuntar(texto, imagenes: fotos, asignatura: donde, en: lista)
            enLaCaja = true
        }
    }

    /// **El microfono de Tareas**: lo dicho va a la caja y la grabacion se
    /// adjunta. Pulsarlo otra vez lo suelta.
    private func microfono() {
        if dictado.escuchando { return dictado.parar() }
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("grabacion-\(UUID().uuidString).m4a")
        Task {
            await dictado.empezar(caja: nueva, grabarEn: url, alTexto: { nueva = $0 }, alAcabar: { t in
                nueva = t
                if let g = dictado.grabacion { imagenes.append(g) }
            })
            if let a = dictado.aviso { CuadrosIPad.avisar(a) }
        }
    }

    /// Los archivos elegidos, copiados con su nombre: el permiso de Archivos
    /// se acaba al soltarlos.
    private func traerArchivos(_ urls: [URL]) {
        for url in urls {
            let accedido = url.startAccessingSecurityScopedResource()
            defer { if accedido { url.stopAccessingSecurityScopedResource() } }
            let carpeta = FileManager.default.temporaryDirectory.appendingPathComponent("tarea-\(UUID().uuidString)")
            let copia = carpeta.appendingPathComponent(url.lastPathComponent)
            do {
                try FileManager.default.createDirectory(at: carpeta, withIntermediateDirectories: true)
                try FileManager.default.copyItem(at: url, to: copia)
                imagenes.append(copia)
            } catch {
                CuadrosIPad.avisar(Lengua.t("tareas-adjunto-no-se-pudo"))
            }
        }
    }

    /// Las fotos elegidas, a temporales que el nucleo se lleva al apuntar.
    private func traer(_ items: [PhotosPickerItem]) async {
        for item in items {
            guard let datos = try? await item.loadTransferable(type: Data.self) else { continue }
            let ext = item.supportedContentTypes.first?.preferredFilenameExtension ?? "jpg"
            let url = FileManager.default.temporaryDirectory
                .appendingPathComponent("pixpin-tarea-\(UUID().uuidString).\(ext)")
            if (try? datos.write(to: url)) != nil { imagenes.append(url) }
        }
    }
}

// MARK: - Cambiar el texto (urgencia y etiquetas)

/// La urgencia de una tarea, con la marca de Windows (`🔼` urgente, `⏫` muy
/// urgente: las que pone el nucleo al entender «urgente»).
public enum UrgenciaTarea: String, CaseIterable, Identifiable {
    case normal, urgente, muyUrgente = "muy_urgente"
    public var id: String { rawValue }

    public var titulo: String {
        switch self {
        case .normal: "Normal"
        case .urgente: "Urgente"
        case .muyUrgente: "Muy urgente"
        }
    }

    var marca: String {
        switch self {
        case .normal: ""
        case .urgente: "🔼"
        case .muyUrgente: "⏫"
        }
    }
}

extension ModeloTareas {
    /// Las marcas de prioridad que entiende el formato de las tareas.
    nonisolated static let marcasDeUrgencia = ["⏫", "🔼", "🔺", "🔽", "⏬"]

    /// `texto` con otra urgencia: fuera la marca que tuviera y, si no es
    /// normal, la nueva al final (el nucleo la entiende al corregir).
    nonisolated static func conUrgencia(_ texto: String, _ u: UrgenciaTarea) -> String {
        var t = texto
        for m in marcasDeUrgencia { t = t.replacingOccurrences(of: m, with: "") }
        t = t.split(separator: " ", omittingEmptySubsequences: true).joined(separator: " ")
        return u == .normal ? t : "\(t) \(u.marca)"
    }

    /// `texto` con una `#etiqueta` mas (sin repetirla).
    nonisolated static func conEtiqueta(_ texto: String, _ etiqueta: String) -> String {
        let limpia = etiqueta.trimmingCharacters(in: .whitespaces)
            .replacingOccurrences(of: "#", with: "")
            .replacingOccurrences(of: " ", with: "_")
        guard !limpia.isEmpty else { return texto }
        let palabras = texto.split(separator: " ").map(String.init)
        guard !palabras.contains("#\(limpia)") else { return texto }
        return "\(texto) #\(limpia)"
    }

    /// `texto` sin esa `#etiqueta`.
    nonisolated static func sinEtiqueta(_ texto: String, _ etiqueta: String) -> String {
        texto.split(separator: " ").map(String.init).filter { $0 != "#\(etiqueta)" }.joined(separator: " ")
    }

    /// Las asignaturas del horario, leidas fuera del hilo principal.
    static func asignaturasFuera(de modelo: ModeloTareas) async -> [String] {
        let nucleo = modelo.nucleoParaLeer
        let d = desfaseLocalMs()
        return await Task.detached(priority: .utility) { nucleo.nombresDeAsignaturas(desfaseMs: d) }.value
    }
}

// MARK: - La fila

/// El titulo de una lista, su chat y cuantas van hechas.
struct CabeceraLista: View {
    let l: ListaTareas
    /// El color de la lista (`DEGRADADOS` de Windows, del nucleo: Mac
    /// b897291), en su marca redonda.
    var color: Color?
    /// El «+» (Windows 71bf70f): lo que se apunte en la caja va a esta lista
    /// (el usuario no encontraba como añadir tareas a sus asignaturas).
    var alApuntar: (() -> Void)?
    /// Para el menu del grupo (mantener el dedo en su encabezado).
    var modelo: ModeloTareas?

    var body: some View {
        HStack {
            if let color {
                Capsule().fill(color).frame(width: 6, height: 15)
            }
            Text(l.titulo.isEmpty ? "Tareas" : l.titulo).bold().foregroundStyle(Paleta.v2.texto)
            Text(l.guardados ? "Mensajes guardados" : l.nombreChat).foregroundStyle(Paleta.v2.gris).lineLimit(1)
            Spacer()
            if let alApuntar {
                Button(action: alApuntar) {
                    Image(systemName: "plus")
                        .font(.system(size: 14, weight: .semibold))
                        .foregroundStyle(Paleta.v2.gris)
                        .frame(width: 32, height: 32)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(Lengua.t("tareas-apuntar-en-pista", ["lista": l.titulo.isEmpty ? "Tareas" : l.titulo]))
            }
            Text("\(l.tareas.count - Int(l.pendientes)) de \(l.tareas.count)").monospacedDigit()
                .foregroundStyle(Paleta.v2.gris)
        }
        .textCase(nil)
        .contentShape(Rectangle())
        .contextMenu { if let modelo, !l.esInbox { MenuDeGrupo(l: l, modelo: modelo) } }
    }
}

/// **El menu de un grupo** (mantener el dedo en su encabezado; Windows
/// `menu_de_grupo`, el Mac b0ac636c): el uso, marcado el de ahora, y
/// «Archivar ahora».
struct MenuDeGrupo: View {
    let l: ListaTareas
    @ObservedObject var modelo: ModeloTareas

    var body: some View {
        let uno = modelo.deUnUso(l)
        Section(Lengua.t("kanban-menu-grupo", ["nombre": l.titulo])) {
            Button { Task { await modelo.ponerUso(l, uno: false) } } label: {
                Label(Lengua.t("kanban-uso-varios"), systemImage: uno ? "circle" : "checkmark.circle.fill")
            }
            Button { Task { await modelo.ponerUso(l, uno: true) } } label: {
                Label(Lengua.t("kanban-uso-uno"), systemImage: uno ? "checkmark.circle.fill" : "circle")
            }
        }
        Button { Task { await modelo.archivar(l) } } label: {
            Label(Lengua.t("kanban-archivar"), systemImage: "archivebox")
        }
    }
}

/// **«＋ Nuevo grupo»** (Android 0.280, el Mac e4c43bd0): el nombre y el uso
/// (varios usos o un solo uso, con lo que significa cada uno).
struct NuevoGrupoIPad: View {
    @ObservedObject var modelo: ModeloTareas
    var hecho: (String) -> Void
    @State private var nombre = ""
    @State private var uno = false
    @FocusState private var foco: Bool
    @Environment(\.dismiss) private var cerrar

    var body: some View {
        NavigationStack {
            Form {
                TextField(Lengua.t("kanban-nombre-del-grupo"), text: $nombre)
                    .focused($foco)
                    .submitLabel(.done)
                    .onSubmit(crear)
                Section(Lengua.t("kanban-uso-titulo")) {
                    Picker("", selection: $uno) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(Lengua.t("kanban-uso-varios"))
                            Text(Lengua.t("kanban-uso-varios-explica")).font(.caption).foregroundStyle(.secondary)
                        }
                        .tag(false)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(Lengua.t("kanban-uso-uno"))
                            Text(Lengua.t("kanban-uso-uno-explica")).font(.caption).foregroundStyle(.secondary)
                        }
                        .tag(true)
                    }
                    .pickerStyle(.inline)
                    .labelsHidden()
                }
            }
            .navigationTitle(Lengua.t("kanban-nuevo-grupo"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(Lengua.t("chat-cancelar-caja")) { cerrar() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(Lengua.t("kanban-crear"), action: crear)
                        .disabled(nombre.trimmingCharacters(in: .whitespaces).isEmpty)
                }
            }
        }
        .onAppear { foco = true }
    }

    private func crear() {
        if let clave = modelo.nuevoGrupo(nombre, uno: uno) { hecho(clave) }
    }
}

/// Lo que se hace con una subtarea desde la fila de su tarea
/// (Windows a0d35a83, Mac 130eea2).
enum AccionSubtarea {
    case marcar(Bool)
    case anadir(String)
    case subir, bajar, quitar
}

extension ListaTareas {
    /// **Las subtareas de `t`**: las que la siguen con mas nivel.
    func subtareas(de t: Tarea) -> [Tarea] {
        guard let i = tareas.firstIndex(where: { $0.indice == t.indice }) else { return [] }
        var v: [Tarea] = []
        for s in tareas[(i + 1)...] {
            if s.nivel <= t.nivel { break }
            v.append(s)
        }
        return v
    }
}

/// Lo que se puede hacer con una tarea desde su fila o su tarjeta.
struct AccionesTarea {
    var marcar: (Bool) -> Void = { _ in }
    /// Poner la hora de recordarla (`nil` la quita).
    var recordar: (Date?) -> Void = { _ in }
    /// Como avisa a su hora (1 tarjeta, 2 llamada, 3 escalonado).
    var nivel: (UInt8) -> Void = { _ in }
    /// Lo de sus subtareas (marcar, anadir dentro, subir, bajar, quitar).
    var subtarea: (Tarea, AccionSubtarea) -> Void = { _, _ in }
    /// Elegir la fecha y la hora a mano.
    var elegirHora: () -> Void = {}
    var corregir: () -> Void = {}
    var urgencia: (UrgenciaTarea) -> Void = { _ in }
    var etiquetar: () -> Void = {}
    var quitarEtiqueta: (String) -> Void = { _ in }
    var borrar: () -> Void = {}
    var mover: (ListaTareas) -> Void = { _ in }
    var verEnChat: () -> Void = {}
    /// «📌 Fijar como pin»: la tarea sola, encima de todo.
    var pinear: () -> Void = {}
}

/// Una tarea: su casilla, el texto con sus chapitas (prioridad y
/// #etiquetas), su hora de recordar, cuantos dias lleva y, si se pide, su
/// lista y su chat.
struct FilaTarea: View {
    let t: TareaConLista
    let conLista: Bool
    var listas: [ListaTareas] = []
    var acciones = AccionesTarea()
    /// La subtarea que se esta escribiendo: dentro de cual (su indice).
    @State private var anadiendoEn: UInt32?
    @State private var nuevaSub = ""
    @FocusState private var focoSub: Bool

    private var marcas: MarcasTarea { marcasDeTarea(texto: t.tarea.texto, desfaseMs: desfaseLocalMs()) }

    private var subtareas: [Tarea] { t.lista.subtareas(de: t.tarea) }

    /// **Sus subtareas** con su sangria, casilla y menu; y la caja para
    /// anadir una cuando se pide (Windows a0d35a83, Mac 130eea2).
    @ViewBuilder private var vistaSubtareas: some View {
        ForEach(subtareas, id: \.indice) { s in
            VStack(alignment: .leading, spacing: 2) {
                HStack(alignment: .firstTextBaseline, spacing: 6) {
                    Button { acciones.subtarea(s, .marcar(!s.hecha)) } label: {
                        Image(systemName: s.hecha ? "checkmark.square.fill" : "square")
                            .foregroundStyle(s.hecha ? Paleta.v2.verde : Paleta.v2.gris)
                            .frame(width: 24, height: 24)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    Text(marcasDeTarea(texto: s.texto, desfaseMs: desfaseLocalMs()).vista)
                        .font(.system(size: 14))
                        .strikethrough(s.hecha)
                        .foregroundStyle(s.hecha ? Paleta.v2.gris : Paleta.v2.texto)
                    if let p = s.progreso {
                        Text(p).font(.system(size: 11).monospacedDigit()).foregroundStyle(Paleta.v2.gris)
                    }
                }
                .padding(.leading, CGFloat(max(0, Int(s.nivel) - 1)) * 16)
                .contextMenu {
                    Button(Lengua.t("tareas-sub-anadir-dentro")) { pedirSubtarea(en: s.indice) }
                    Button(Lengua.t("tareas-sub-subir")) { acciones.subtarea(s, .subir) }
                    Button(Lengua.t("tareas-sub-bajar")) { acciones.subtarea(s, .bajar) }
                    Divider()
                    Button(Lengua.t("tareas-sub-quitar"), role: .destructive) { acciones.subtarea(s, .quitar) }
                }
                if anadiendoEn == s.indice { cajaSubtarea(madre: s) }
            }
        }
        if anadiendoEn == t.tarea.indice { cajaSubtarea(madre: t.tarea) }
    }

    private func cajaSubtarea(madre: Tarea) -> some View {
        TextField(Lengua.t("tareas-sub-pista", ["tarea": marcasDeTarea(texto: madre.texto, desfaseMs: desfaseLocalMs()).vista]),
                  text: $nuevaSub)
            .textFieldStyle(.roundedBorder)
            .focused($focoSub)
            .submitLabel(.done)
            .onSubmit {
                let texto = nuevaSub
                nuevaSub = ""
                anadiendoEn = nil
                acciones.subtarea(madre, .anadir(texto))
            }
    }

    private func pedirSubtarea(en indice: UInt32) {
        nuevaSub = ""
        anadiendoEn = indice
        DispatchQueue.main.async { focoSub = true }
    }

    var body: some View {
        let m = marcas
        HStack(alignment: .firstTextBaseline, spacing: 10) {
            Button { acciones.marcar(!t.tarea.hecha) } label: {
                Image(systemName: t.tarea.hecha ? "checkmark.circle.fill" : "circle")
                    .font(.system(size: 22))
                    .foregroundStyle(t.tarea.hecha ? Paleta.v2.verde : Paleta.v2.gris)
                    .frame(width: 30, height: 30)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(t.tarea.hecha ? "Desmarcar" : "Marcar como hecha")
            VStack(alignment: .leading, spacing: 4) {
                HStack(spacing: 4) {
                    ForEach(m.chapitas, id: \.self) { Text($0) }
                    Text(m.vista.isEmpty ? "(sin texto)" : m.vista)
                        .strikethrough(t.tarea.hecha)
                        .foregroundStyle(t.tarea.hecha ? Paleta.v2.gris : Paleta.v2.texto)
                }
                .font(.system(size: 15))
                // La prioridad de Jev, si el usuario no marco la suya
                // (Windows fa4ca12: lo suyo manda).
                let jev = m.urgencia == nil ? t.tarea.chapitaDeJev : nil
                let chapitas = m.urgencia != nil || !m.etiquetas.isEmpty || t.tarea.recuerda != nil || jev != nil
                if chapitas {
                    HStack(spacing: 4) {
                        if let jev {
                            // Su porque al mantenerla pulsada (en Windows y el
                            // Mac, al pasar el raton).
                            ChapitaTarea(texto: jev.texto, color: Color(hex: jev.color), suave: jev.suave)
                                .contextMenu { Text(t.tarea.pistaDeJev) }
                                .accessibilityHint(t.tarea.pistaDeJev)
                        }
                        if let u = m.urgencia {
                            ChapitaTarea(texto: (m.marcaUrgencia ?? "") + (u == "muy_urgente" ? " muy urgente" : " urgente"),
                                         color: u == "muy_urgente" ? Paleta.v2.rojo : Paleta.v2.naranja)
                        }
                        ForEach(m.etiquetas, id: \.self) { ChapitaTarea(texto: "#\($0)", color: Paleta.v2.acento) }
                        if let r = t.tarea.recuerda {
                            ChapitaTarea(texto: "⏰ " + AtajosDeHora.legible(fechaDeLocales(r), ahora: Date()),
                                         color: Paleta.v2.amarillo)
                        }
                    }
                }
                if conLista {
                    Text("\(t.lista.titulo.isEmpty ? "Tareas" : t.lista.titulo) · \(t.lista.guardados ? "Mensajes guardados" : t.lista.nombreChat)")
                        .font(.caption).foregroundStyle(Paleta.v2.gris)
                }
                if let p = t.tarea.progreso {
                    Text(p).font(.caption.monospacedDigit()).foregroundStyle(Paleta.v2.gris)
                }
                if !t.tarea.adjuntos.isEmpty { ChapasDeAdjuntos(adjuntos: t.tarea.adjuntos) }
                vistaSubtareas
            }
            Spacer(minLength: 4)
            if !t.tarea.imagenes.isEmpty {
                Image(systemName: "photo").foregroundStyle(Paleta.v2.gris)
                    .accessibilityLabel("\(t.tarea.imagenes.count) imágenes")
            }
            if let d = t.tarea.dias, !t.tarea.hecha {
                Text(d == 0 ? "hoy" : "\(d) d")
                    .font(.caption.monospacedDigit())
                    .foregroundStyle(d > 7 ? Paleta.v2.naranja : Paleta.v2.gris)
                    .accessibilityLabel("Creada el \(t.tarea.creada ?? "")")
            }
        }
        .contentShape(Rectangle())
        .swipeActions(edge: .leading) {
            Button { acciones.marcar(!t.tarea.hecha) } label: {
                Label(t.tarea.hecha ? "Pendiente" : "Hecha", systemImage: t.tarea.hecha ? "arrow.uturn.backward" : "checkmark")
            }
            .tint(Paleta.v2.verde)
        }
        .swipeActions(edge: .trailing) {
            Button(role: .destructive) { acciones.borrar() } label: { Label(Lengua.t("chat-borrar"), systemImage: "trash") }
        }
        .contextMenu { menu(m) }
    }

    @ViewBuilder
    private func menu(_ m: MarcasTarea) -> some View {
        Button { acciones.corregir() } label: { Label("Corregir", systemImage: "pencil") }
        if !t.tarea.hecha {
            Button { pedirSubtarea(en: t.tarea.indice) } label: { Label(Lengua.t("tareas-sub-anadir"), systemImage: "text.badge.plus") }
        }
        Button { acciones.marcar(!t.tarea.hecha) } label: {
            Label(t.tarea.hecha ? "Marcar pendiente" : "Marcar hecha", systemImage: "checkmark.circle")
        }
        Menu {
            ForEach(UrgenciaTarea.allCases) { u in
                Button(u.titulo) { acciones.urgencia(u) }
            }
        } label: { Label("Urgencia", systemImage: "exclamationmark.triangle") }
        Menu {
            Button("Añadir etiqueta…") { acciones.etiquetar() }
            ForEach(m.etiquetas, id: \.self) { e in
                Button("Quitar #\(e)", role: .destructive) { acciones.quitarEtiqueta(e) }
            }
        } label: { Label("Etiquetas", systemImage: "number") }
        if !t.tarea.hecha {
            Menu {
                ForEach(AtajosDeHora.atajos(ahora: Date()), id: \.titulo) { a in
                    Button(a.titulo) { acciones.recordar(a.cuando) }
                }
                // La hoja propia de dia y hora (Windows fee52fc5, Mac a7c7e79).
                Button {
                    let acciones = self.acciones
                    HojaDeFecha.pedir(titulo: Lengua.t("fecha-titulo-recordar"),
                                      inicial: t.tarea.recuerda.map(HojaDeFecha.fecha)) { acciones.recordar($0) }
                } label: { Label(Lengua.t("fecha-elegir"), systemImage: "calendar") }
            } label: { Label(Lengua.t("chat-recordar"), systemImage: "alarm") }
        }
        if t.tarea.recuerda != nil {
            Button { acciones.recordar(nil) } label: { Label(Lengua.t("chat-recordatorio-quitar"), systemImage: "alarm.waves.left.and.right") }
            // Como avisa a su hora (Windows ad70080e, Mac 426659a).
            Menu {
                ForEach([UInt8(1), 2, 3], id: \.self) { n in
                    Button(Lengua.t("mr-tarea-nivel-\(n)")) { acciones.nivel(n) }
                }
                // 4, con mi voz (Windows e766ffbd): suena su grabacion; solo
                // si la tarea la lleva.
                if t.tarea.adjuntos.contains(where: \.audio) {
                    Button(Lengua.t("aviso-nivel-4")) { acciones.nivel(4) }
                }
            } label: { Label(Lengua.t("mr-tarea-como-avisa"), systemImage: "bell.badge") }
        }
        let otras = listas.filter { $0.mensaje != t.lista.mensaje || $0.chat != t.lista.chat }
        if !otras.isEmpty {
            Menu {
                ForEach(otras, id: \.mensaje) { l in
                    Button("\(l.titulo.isEmpty ? "Tareas" : l.titulo) · \(l.guardados ? "Mensajes guardados" : l.nombreChat)") {
                        acciones.mover(l)
                    }
                }
            } label: { Label("Mover a…", systemImage: "arrow.right.square") }
        }
        if !t.tarea.hecha {
            Button { acciones.pinear() } label: { Label("Fijar como pin", systemImage: "pin") }
        }
        Button { acciones.verEnChat() } label: { Label("Ver en el chat", systemImage: "bubble.left.and.bubble.right") }
        Button { UIPasteboard.general.string = m.titulo } label: { Label(Lengua.t("chat-copiar"), systemImage: "doc.on.doc") }
        Divider()
        Button(role: .destructive) { acciones.borrar() } label: { Label(Lengua.t("chat-borrar"), systemImage: "trash") }
    }
}

/// **Las grabaciones y archivos de una tarea** (Windows e766ffbd, Android
/// `AdjuntosDeTarea`): una chapa por cada uno; al tocarla se abre en su
/// visor (la grabacion suena).
struct ChapasDeAdjuntos: View {
    let adjuntos: [AdjuntoDeTarea]

    var body: some View {
        ScrollView(.horizontal) {
            HStack(spacing: 6) {
                ForEach(adjuntos, id: \.ruta) { a in
                    Button {
                        Navegacion.compartida.abrirFichero(URL(fileURLWithPath: a.ruta), titulo: a.nombre)
                    } label: {
                        Label(a.audio ? Lengua.t("tareas-grabacion") : a.nombre, systemImage: a.audio ? "waveform" : "doc")
                            .font(.system(size: 12.5))
                            .lineLimit(1)
                            .foregroundStyle(Paleta.v2.cuerpo)
                            .padding(.horizontal, 9).padding(.vertical, 5)
                            .background(Paleta.v2.caja, in: Capsule())
                    }
                    .buttonStyle(.plain)
                    .frame(maxWidth: 180)
                }
            }
        }
        .scrollIndicators(.hidden)
    }
}

/// Una chapita de una tarea (su urgencia, una etiqueta, su hora).
struct ChapitaTarea: View {
    let texto: String
    let color: Color
    /// La «Normal» de Jev: con la mitad de fondo (Windows 4fe2730).
    var suave = false

    var body: some View {
        Text(texto)
            .font(.caption)
            .padding(.horizontal, 6).padding(.vertical, 1)
            .background(color.opacity(suave ? 0.09 : 0.18), in: Capsule())
            .foregroundStyle(color)
    }
}

// MARK: - Tarjetas

/// **Las tarjetas** (tareas-v4 de Windows): cada lista con su encabezado y
/// lo pendiente en cuadrados (una foto de la tarea, de fondo; con varias,
/// los bordes de las de detras), y lo hecho plegado en filas: un cuadrado
/// entero para algo ya tachado pesaba tanto como lo pendiente.
struct RejillaTarjetas: View {
    @ObservedObject var modelo: ModeloTareas
    @Binding var resaltada: String?
    let acciones: (TareaConLista) -> AccionesTarea
    /// El «+» del encabezado de una lista: lo apuntado va a ella.
    var alApuntarEn: (ListaTareas) -> Void = { _ in }
    /// Las listas con lo hecho abierto.
    @State private var abiertas: Set<String> = []
    @Environment(\.horizontalSizeClass) private var clase

    var body: some View {
        ScrollViewReader { lector in
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 18) {
                    // Los grupos del nucleo (`TareasQuietas`): lo recien
                    // tachado se queda en su sitio y las listas de las
                    // asignaturas salen aunque esten vacias.
                    ForEach(modelo.grupos, id: \.clave) { g in
                        if let l = modelo.lista(de: g) { grupo(g, l) }
                    }
                }
                .padding(12)
            }
            .onChange(of: resaltada) { _, id in
                guard let id else { return }
                withAnimation { lector.scrollTo(id, anchor: .center) }
            }
            .onAppear {
                if let id = resaltada {
                    DispatchQueue.main.async { lector.scrollTo(id, anchor: .center) }
                }
            }
        }
    }

    /// Las columnas de las tarjetas: en el movil, una o dos a todo lo ancho
    /// (dos desde 320 de ancho util); en el iPad, cuadrados de 200 a 260.
    static func columnas(compacta: Bool) -> [GridItem] {
        compacta ? [GridItem(.adaptive(minimum: 150), spacing: 10, alignment: .top)]
            : [GridItem(.adaptive(minimum: 200, maximum: 260), spacing: 12, alignment: .top)]
    }

    private func grupo(_ g: GrupoTareas, _ l: ListaTareas) -> some View {
        let pendientes = modelo.tareas(g.arriba, de: l)
        let hechas = modelo.tareas(g.hechas, de: l)
        let clave = g.clave
        return VStack(alignment: .leading, spacing: 10) {
            CabeceraLista(l: l, color: Color(hex: g.desde), alApuntar: { alApuntarEn(l) }, modelo: modelo).font(.callout)
            LazyVGrid(columns: Self.columnas(compacta: clase == .compact),
                      alignment: .leading, spacing: 12) {
                ForEach(pendientes, id: \.indice) { t in
                    let x = TareaConLista(lista: l, tarea: t)
                    TarjetaTarea(t: x, modelo: modelo, acciones: acciones(x), resaltada: resaltada == x.id)
                        .id(x.id)
                }
            }
            if !hechas.isEmpty {
                DisclosureGroup(isExpanded: Binding(
                    get: { abiertas.contains(clave) || !modelo.busqueda.isEmpty },
                    set: { if $0 { abiertas.insert(clave) } else { abiertas.remove(clave) } })) {
                    ForEach(hechas, id: \.indice) { t in
                        let x = TareaConLista(lista: l, tarea: t)
                        FilaTarea(t: x, conLista: false, listas: modelo.listas, acciones: acciones(x))
                            .padding(.vertical, 2)
                            .id(x.id)
                    }
                } label: {
                    Text("Hechas (\(hechas.count))").font(.caption).foregroundStyle(Paleta.v2.gris)
                }
            }
        }
    }
}

/// **Una tarjeta**: la fila de la tarea en un cuadrado, del alto de lo suyo
/// (entre la mitad del lado y el lado), con su primera foto de fondo.
/// Se arrastra a otra columna del Kanban.
struct TarjetaTarea: View {
    let t: TareaConLista
    @ObservedObject var modelo: ModeloTareas
    let acciones: AccionesTarea
    var resaltada = false
    /// El lado de la tarjeta (`LADO_CUADRADO` de Windows).
    static let lado: CGFloat = 200
    @Environment(\.colorScheme) private var esquema

    var body: some View {
        let fotos = t.tarea.imagenes
        VStack(alignment: .leading, spacing: 0) {
            FilaTarea(t: t, conLista: false, listas: modelo.listas, acciones: acciones)
            Spacer(minLength: 0)
        }
        // Sobre la foto oscurecida el texto va claro, aunque sea de dia.
        .environment(\.colorScheme, fotos.isEmpty ? esquema : .dark)
        .padding(10)
        // Con subtareas crece lo que haga falta: si no, se cortaban.
        .frame(maxWidth: .infinity, minHeight: fotos.isEmpty ? Self.lado / 2 : Self.lado,
               maxHeight: t.lista.subtareas(de: t.tarea).isEmpty ? Self.lado : nil, alignment: .topLeading)
        .background {
            if let primera = fotos.first {
                FotoDeTarjeta(ruta: primera)
                    .overlay(LinearGradient(colors: [.black.opacity(0.75), .black.opacity(0.25)],
                                            startPoint: .top, endPoint: .bottom))
            } else {
                Paleta.v2.tarjeta
            }
        }
        .clipShape(RoundedRectangle(cornerRadius: 12))
        .overlay {
            RoundedRectangle(cornerRadius: 12)
                .strokeBorder(resaltada ? Paleta.v2.acento : Color.primary.opacity(0.08), lineWidth: resaltada ? 2 : 1)
        }
        // Con varias fotos, los bordes de detras: uno con dos, dos con mas.
        .background(alignment: .topTrailing) {
            ForEach(0 ..< min(2, max(0, fotos.count - 1)), id: \.self) { k in
                RoundedRectangle(cornerRadius: 12)
                    .strokeBorder(Color.primary.opacity(0.25 - Double(k) * 0.08), lineWidth: 1)
                    .background(Paleta.v2.tarjeta.opacity(0.6), in: RoundedRectangle(cornerRadius: 12))
                    .offset(x: CGFloat(k + 1) * 4, y: -CGFloat(k + 1) * 4)
            }
        }
        .contentShape(.dragPreview, RoundedRectangle(cornerRadius: 12))
        .draggable(t.id) {
            Text(t.tarea.texto).padding(8)
                .background(Paleta.v2.tarjetaEncima, in: RoundedRectangle(cornerRadius: 8))
        }
    }
}

/// La foto de fondo de una tarjeta, leida fuera del hilo principal.
struct FotoDeTarjeta: View {
    let ruta: String
    @State private var imagen: UIImage?

    var body: some View {
        GeometryReader { geo in
            if let imagen {
                Image(uiImage: imagen).resizable().scaledToFill()
                    .frame(width: geo.size.width, height: geo.size.height).clipped()
            } else {
                Paleta.v2.tarjeta
            }
        }
        .task(id: ruta) {
            let ruta = ruta
            // Reducida al tamano de la tarjeta: no hace falta la foto entera.
            let img = await Task.detached(priority: .utility) { () -> UIImage? in
                guard let datos = FileManager.default.contents(atPath: ruta), let u = UIImage(data: datos) else {
                    return nil
                }
                return u.preparingThumbnail(of: CGSize(width: 520, height: 520)) ?? u
            }.value
            imagen = img
        }
    }
}

// MARK: - Kanban

/// **El tablero Kanban** (Windows, 17-oct): cada lista una columna con lo
/// pendiente arriba y lo hecho plegado al pie. Arrastrar una tarjeta a otra
/// columna la pasa a esa lista. Lo que no cabe a lo ancho baja a otra
/// banda: nunca hay que desplazarse de lado.
struct TableroKanban: View {
    @ObservedObject var modelo: ModeloTareas
    let acciones: (TareaConLista) -> AccionesTarea
    /// El «+» del encabezado de una columna: lo apuntado va a esa lista.
    var alApuntarEn: (ListaTareas) -> Void = { _ in }

    var body: some View {
        ScrollView {
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 260, maximum: 380), spacing: 12, alignment: .top)],
                      alignment: .leading, spacing: 12) {
                ForEach(modelo.grupos, id: \.clave) { g in
                    if let l = modelo.lista(de: g) {
                        ColumnaKanban(g: g, l: l, modelo: modelo, acciones: acciones, alApuntarEn: alApuntarEn)
                    }
                }
            }
            .padding(12)
        }
    }
}

/// **El Kanban en el movil** (como Android): las columnas de lado, cada una
/// del 85 % del ancho (se ve el borde de la siguiente), que se pasan con el
/// dedo y encajan; cada columna baja por su cuenta.
struct KanbanDeLado: View {
    @ObservedObject var modelo: ModeloTareas
    let acciones: (TareaConLista) -> AccionesTarea
    var alApuntarEn: (ListaTareas) -> Void = { _ in }

    /// El ancho de una columna con `ancho` de pantalla.
    static func anchoColumna(_ ancho: CGFloat) -> CGFloat {
        max(220, (ancho * 0.85).rounded())
    }

    var body: some View {
        GeometryReader { geo in
            let ancho = Self.anchoColumna(geo.size.width)
            ScrollView(.horizontal) {
                LazyHStack(alignment: .top, spacing: 10) {
                    ForEach(modelo.grupos, id: \.clave) { g in
                        if let l = modelo.lista(de: g) {
                            ScrollView(.vertical) {
                                ColumnaKanban(g: g, l: l, modelo: modelo, acciones: acciones, alApuntarEn: alApuntarEn)
                                    .padding(.bottom, 12)
                            }
                            .frame(width: ancho, height: max(0, geo.size.height - 12))
                        }
                    }
                }
                .scrollTargetLayout()
                .padding(.top, 12)
            }
            .contentMargins(.horizontal, 12, for: .scrollContent)
            .scrollTargetBehavior(.viewAligned)
            .scrollIndicators(.hidden)
        }
    }
}

struct ColumnaKanban: View {
    /// Su grupo (`TareasQuietas`): lo que sale y en que orden.
    let g: GrupoTareas
    let l: ListaTareas
    @ObservedObject var modelo: ModeloTareas
    let acciones: (TareaConLista) -> AccionesTarea
    var alApuntarEn: (ListaTareas) -> Void = { _ in }
    @State private var encima = false
    @State private var verHechas = false

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            CabeceraLista(l: l, color: Color(hex: g.desde), alApuntar: { alApuntarEn(l) }, modelo: modelo).font(.callout)
            // Las mismas tarjetas que la vista Tarjetas (con su foto).
            ForEach(modelo.tareas(g.arriba, de: l), id: \.indice) { t in
                let x = TareaConLista(lista: l, tarea: t)
                TarjetaTarea(t: x, modelo: modelo, acciones: acciones(x))
            }
            let hechas = modelo.tareas(g.hechas, de: l)
            if !hechas.isEmpty {
                DisclosureGroup(isExpanded: $verHechas) {
                    ForEach(hechas, id: \.indice) { t in tarjeta(t) }
                } label: {
                    Text("Hechas (\(hechas.count))").font(.caption).foregroundStyle(Paleta.v2.gris)
                }
            }
        }
        .padding(10)
        .frame(maxWidth: .infinity, minHeight: 120, alignment: .topLeading)
        .background(encima ? Paleta.v2.cajaElegida : Paleta.v2.tarjeta, in: RoundedRectangle(cornerRadius: 12))
        .overlay {
            if encima { RoundedRectangle(cornerRadius: 12).strokeBorder(Paleta.v2.acento, lineWidth: 2) }
        }
        .dropDestination(for: String.self) { ids, _ in
            var alguna = false
            for id in ids {
                if let t = modelo.tarea(id: id) {
                    alguna = true
                    Task { await modelo.mover(t, a: l) }
                }
            }
            return alguna
        } isTargeted: { encima = $0 }
    }

    private func tarjeta(_ t: Tarea) -> some View {
        let x = TareaConLista(lista: l, tarea: t)
        return FilaTarea(t: x, conLista: false, listas: modelo.listas, acciones: acciones(x))
            .padding(8)
            .background(Paleta.v2.tarjetaEncima, in: RoundedRectangle(cornerRadius: 8))
            .draggable(x.id) {
                Text(t.texto).padding(8).background(Paleta.v2.tarjetaEncima, in: RoundedRectangle(cornerRadius: 8))
            }
    }
}

// MARK: - Hojas

/// Una hoja con un campo de texto (corregir, poner una etiqueta).
struct HojaTexto: View {
    let titulo: String
    let pista: String
    let inicial: String
    let boton: String
    let hecho: (String) -> Void
    @State private var texto = ""
    @FocusState private var foco: Bool
    @Environment(\.dismiss) private var cerrar

    var body: some View {
        NavigationStack {
            Form {
                TextField(pista, text: $texto, axis: .vertical)
                    .lineLimit(1 ... 5)
                    .focused($foco)
                    .onSubmit(guardar)
            }
            .navigationTitle(titulo)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(Lengua.t("chat-cancelar-caja")) { cerrar() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(boton, action: guardar)
                        .disabled(texto.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                }
            }
        }
        .presentationDetents([.medium])
        .onAppear {
            texto = inicial
            foco = true
        }
    }

    private func guardar() {
        let t = texto.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !t.isEmpty else { return }
        hecho(t)
        cerrar()
    }
}

/// Elegir la fecha y la hora de recordar una tarea.
struct HojaFecha: View {
    let inicial: Date
    let hecho: (Date) -> Void
    @State private var cuando = Date()
    @Environment(\.dismiss) private var cerrar

    var body: some View {
        NavigationStack {
            Form {
                DatePicker("Cuándo", selection: $cuando, in: Date()..., displayedComponents: [.date, .hourAndMinute])
                    .datePickerStyle(.graphical)
            }
            .navigationTitle(Lengua.t("chat-recordar"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(Lengua.t("chat-cancelar-caja")) { cerrar() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Poner") {
                        hecho(cuando)
                        cerrar()
                    }
                }
            }
        }
        .onAppear { cuando = max(inicial, Date().addingTimeInterval(60)) }
    }
}

// MARK: - Como quedara

/// **Mientras se escribe una tarea, como quedara** («Urgente · #casa · ⏰
/// 18:00»): lo que guardaria el nucleo (`tareaEntendida`) leido con sus
/// marcas, como lo enseña Windows bajo la caja de apuntar.
enum ComoQuedaraTarea {
    /// `nil` si no hay nada que enseñar (vacio, o se queda tal cual).
    static func vista(_ escrito: String, ahora: Date = Date()) -> String? {
        let t = escrito.trimmingCharacters(in: .whitespaces)
        guard !t.isEmpty else { return nil }
        let d = desfaseLocalMs(ahora)
        let m = marcasDeTarea(texto: tareaEntendida(texto: t, desfaseMs: d), desfaseMs: d)
        return vista(titulo: m.titulo, urgencia: m.urgencia, etiquetas: m.etiquetas,
                     hora: m.horaMs.map { AtajosDeHora.legible(fechaDeLocales($0), ahora: ahora) },
                     escrito: t)
    }

    /// Lo mismo con las marcas ya leidas (lo puro, para las pruebas).
    static func vista(titulo: String, urgencia: String?, etiquetas: [String], hora: String?, escrito: String) -> String? {
        var partes: [String] = []
        if let u = urgencia { partes.append(u == "muy_urgente" ? "Muy urgente" : "Urgente") }
        partes.append(contentsOf: etiquetas.map { "#\($0)" })
        if let hora { partes.append("⏰ \(hora)") }
        // Sin marcas que entender no se dice nada: se ve en la caja.
        guard !partes.isEmpty else { return nil }
        let limpio = titulo.trimmingCharacters(in: .whitespaces)
        return ([limpio.isEmpty ? escrito : limpio] + partes).joined(separator: " · ")
    }
}

extension ModeloTareas {
    /// El color de una lista: el `desde` de su grupo (`tarjetas::agrupar`
    /// de Windows, en el nucleo); sin grupo (lo buscado no la deja ver),
    /// ninguno.
    func colorDe(_ l: ListaTareas) -> Color? {
        let clave = "\(l.chat)/\(l.mensaje)"
        return grupos.first { $0.clave == clave }.map { Color(hex: $0.desde) }
    }
}

extension VistaTareas {
    /// La lista que se pidio antes de que la seccion existiera: su clave
    /// (`chat/mensaje`, `Lista::clave` de Windows).
    @MainActor static var listaPedida: String?

    /// **Abre Tareas en una lista** (tocada en el chat): pasa a la seccion y
    /// va hasta ella, con lo apuntado a ella (Mac b897291).
    @MainActor
    static func abrir(lista clave: String) {
        listaPedida = clave
        Navegacion.compartida.cerrarVisor()
        Navegacion.compartida.abrirFuncion(.tareas)
        NotificationCenter.default.post(name: .pixpinAbrirListaTareas, object: clave)
    }
}

extension Notification.Name {
    /// Abrir Tareas en una lista (su clave `chat/mensaje` en `object`).
    static let pixpinAbrirListaTareas = Notification.Name("PixPinAbrirListaTareas")
}
