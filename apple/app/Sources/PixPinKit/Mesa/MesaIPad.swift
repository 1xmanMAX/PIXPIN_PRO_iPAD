// **Mesa** en el iPad y el iPhone (Windows e2cdd250 y 657a2164, Android PT5,
// Mac 1caa7852): las colecciones. En ancho, la lista a la izquierda y la
// coleccion elegida a la derecha; en estrecho (iPhone, Split View), primero
// la lista y, al tocar una, su pantalla con el «‹» de siempre.
//
// La logica es la del nucleo (`mesa_mac.rs`): se guarda en el almacen de la
// raiz de datos, un chat de coleccion por coleccion (`Nucleo.mesa(locale)`). Lo
// poco frecuente (ordenar, agrupar, propiedades, filtro, rehacer) va en el
// unico menu «Ver», para no llenar la barra.

import PixPinCore
import SwiftUI
import UIKit
import UniformTypeIdentifiers

@MainActor
final class ModeloMesa: ObservableObject {
    let mesa: MesaMac
    @Published var buscarColeccion = ""
    @Published var buscarFila = "" { didSet { cargarTabla() } }
    @Published private(set) var colecciones: [ColeccionMac] = []
    @Published private(set) var elegida: String?
    @Published private(set) var tabla: TablaMac?
    /// La fila cuyo historial se ve.
    @Published var historialDe: FilaElegida?
    /// La plantilla de fila que se edita.
    @Published var plantillaAbierta: PlantillaAbierta?

    /// La coleccion con la que abrir la Mesa (lo convertido desde el chat).
    static var alAbrir: String?

    /// Para «A una tabla del chat».
    let nucleo: Nucleo?

    init(mesa: MesaMac, nucleo: Nucleo? = nil) {
        self.mesa = mesa
        self.nucleo = nucleo
        colecciones = Self.ordenadas(mesa.colecciones())
        papelera = mesa.papelera()
        propias = mesa.plantillasPropias()
        if let id = Self.alAbrir {
            Self.alAbrir = nil
            elegir(id)
        }
    }

    /// Las propias primero; detras, las del sistema (chats, tareas...).
    private static func ordenadas(_ c: [ColeccionMac]) -> [ColeccionMac] {
        c.filter { !$0.sistema } + c.filter(\.sistema)
    }

    /// Las que dicen el buscador de la lista (sin tildes ni mayusculas).
    var vistas: [ColeccionMac] {
        let q = buscarColeccion.trimmingCharacters(in: .whitespaces)
        guard !q.isEmpty else { return colecciones }
        return colecciones.filter { $0.nombre.range(of: q, options: [.caseInsensitive, .diacriticInsensitive]) != nil }
    }

    func elegir(_ id: String?) {
        enInbox = false
        vuelta = nil
        elegida = id
        buscarFila = ""
    }

    // MARK: «Ver todas» de una vista enlazada (Windows 58b4a3ea, Mac bf2dcf2c)

    private static let prestada = "~prestada~"
    /// El documento de donde se vino: ahi vuelve la flecha de la cabecera.
    @Published private(set) var vuelta: (base: String, fila: String)?
    /// La fila que la coleccion abre al volver.
    private var abrirFila: String?
    /// La vista abierta es la de un documento: cambiarla no toca la base.
    var enPrestada: Bool { elegida?.hasPrefix(Self.prestada) == true }

    func verTodas(base: String, fila: String, bloque: String, vuelve: Bool) {
        guard let destino = mesa.verTodas(id: base, fila: fila, bloque: bloque) else {
            UINotificationFeedbackGenerator().notificationOccurred(.error)
            return
        }
        elegir(destino)
        guard vuelve else { return }
        // Solo hay una vista prestada a la vez: desde otra se vuelve a su base.
        let deVerdad = base.hasPrefix(Self.prestada) ? String(base.dropFirst(Self.prestada.count)) : base
        vuelta = (base: deVerdad, fila: fila)
    }

    /// La flecha: al documento de donde se vino, o a la lista.
    func volver() {
        let v = vuelta
        abrirFila = v?.fila
        elegir(v?.base)
    }

    /// La fila que hay que abrir al entrar, una vez y si sigue ahi.
    func filaDeVuelta() -> String? {
        guard let id = elegida, let f = abrirFila else { return nil }
        abrirFila = nil
        return mesa.documento(id: id, fila: f) == nil ? nil : f
    }

    /// El Inbox, abierto (`InboxIPad.swift`). En ancho, tambien cuando no hay
    /// ninguna base elegida.
    @Published private(set) var enInbox = false
    /// Sube con cada cambio, para que el Inbox se relea.
    @Published private(set) var version = 0

    func abrirInbox() {
        elegir(nil)
        enInbox = true
    }

    /// «Colección nueva» (Windows `crear_coleccion`): nombrada y abierta.
    func crearColeccion() {
        let id = mesa.crearColeccion(nombre: Lengua.t("col-coleccion-nueva-nombre"),
                                     titulo: Lengua.t("col-prop-nombre"),
                                     vista: Lengua.t("col-vista-todos"))
        buscarColeccion = ""
        colecciones = Self.ordenadas(mesa.colecciones())
        elegir(id)
    }

    /// «Nueva colección» desde una plantilla de serie (obra, estudios).
    func crearDeSerie(_ id: String) {
        guard let nueva = mesa.crearDeSerie(id: id, locale: Lengua.catalogo.etiqueta(),
                                            titulo: Lengua.t("col-prop-nombre"),
                                            vista: Lengua.t("col-vista-todos")) else { return }
        buscarColeccion = ""
        colecciones = Self.ordenadas(mesa.colecciones())
        elegir(nueva)
    }

    /// Las plantillas de serie y los nombres de sus grupos, en su orden.
    let plantillas = plantillasDeSerie(locale: Lengua.catalogo.etiqueta())
    var gruposDePlantillas: [String] {
        plantillas.map(\.grupo).reduce(into: [String]()) { if !$0.contains($1) { $0.append($1) } }
    }

    /// «Mis plantillas»: las guardadas aqui o en otro aparato.
    @Published private(set) var propias: [PlantillaPropiaMac] = []
    /// Lo que dice abajo un momento («Plantilla guardada: …»).
    @Published private(set) var aviso: String?

    func crearDePropia(_ id: String) {
        guard let nueva = mesa.crearDePropia(id: id, titulo: Lengua.t("col-prop-nombre"),
                                             vista: Lengua.t("col-vista-todos")) else { return }
        buscarColeccion = ""
        colecciones = Self.ordenadas(mesa.colecciones())
        elegir(nueva)
    }

    func borrarPlantilla(_ id: String) {
        _ = mesa.borrarPlantilla(id: id)
        propias = mesa.plantillasPropias()
    }

    /// «Guardar como plantilla» la coleccion abierta, con o sin sus filas.
    func guardarComoPlantilla(conFilas: Bool) {
        guard let id = elegida else { return }
        let nombre = mesa.guardarComoPlantilla(id: id, conFilas: conFilas)
        UINotificationFeedbackGenerator().notificationOccurred(nombre == nil ? .error : .success)
        propias = mesa.plantillasPropias()
        avisar(nombre.map { Lengua.t("col-plc-guardada", ["d1": $0]) } ?? Lengua.t("col-exp-error"))
    }

    /// El aviso de abajo, unos segundos.
    func avisar(_ texto: String) {
        aviso = texto
        Task { [weak self] in
            try? await Task.sleep(for: .seconds(3))
            if self?.aviso == texto { self?.aviso = nil }
        }
    }

    /// **Pegar filas** (Windows eee90671, Mac 0f1d9257): lo copiado de Excel,
    /// una web o Markdown entra como filas nuevas, y se deshace de un toque.
    /// Con muchas celdas pregunta antes.
    func pegarFilas(seguro: Bool = false) {
        guard let id = elegida else { return }
        let pb = UIPasteboard.general
        let html = pb.data(forPasteboardType: UTType.html.identifier).flatMap { String(data: $0, encoding: .utf8) }
        let p = mesa.pegarFilas(id: id, texto: pb.string, html: html, decimal: Locale.current.decimalSeparator ?? ".",
                                seguro: seguro)
        if p.confirmar {
            CuadrosIPad.confirmar(Lengua.t("col-pegar-confirmar", ["d1": Int(p.celdas)]),
                                  si: Lengua.t("col-pegar-seguir")) { [weak self] si in
                if si { self?.pegarFilas(seguro: true) }
            }
        } else if p.hecho {
            releer()
            avisar(Lengua.t("col-pegar-hecho", ["d1": Int(p.creadas), "d2": Int(p.cambiadas)]))
        } else {
            avisar(Lengua.t("col-pegar-vacio"))
        }
    }

    /// **Exportar** la vista o la coleccion entera (Mac 3c7a6af5): el fichero
    /// va a la hoja de compartir (Archivos, Correo, otra app).
    func exportar(_ formato: String, entera: Bool) {
        guard let id = elegida else { return }
        guard let x = mesa.exportar(id: id, formato: formato, entera: entera, decimal: Locale.current.decimalSeparator ?? ".")
        else { return avisar(Lengua.t("col-exp-error")) }
        let nombre = x.nombre.isEmpty ? Lengua.t("col-sin-nombre") + "." + x.extension : x.nombre
        let carpeta = FileManager.default.temporaryDirectory.appendingPathComponent("mesa-\(UUID().uuidString)")
        do {
            try FileManager.default.createDirectory(at: carpeta, withIntermediateDirectories: true)
            let url = carpeta.appendingPathComponent(nombre.replacingOccurrences(of: "/", with: "-"))
            try Data(x.bytes).write(to: url)
            ExportarPlanoIPad.compartir([url], carpeta: carpeta, desde: nil)
        } catch {
            avisar(Lengua.t("col-exp-error"))
        }
    }

    /// **Exportar › A una tabla del chat** (Mac 9de23062): una tabla nueva
    /// con las celdas, en el chat de la coleccion o en «Guardados».
    func aTablaDelChat(entera: Bool) {
        guard let id = elegida, let nucleo, let tb = mesa.aTabla(id: id, entera: entera) else {
            return avisar(Lengua.t("col-exp-error"))
        }
        let nombre = tb.nombre.isEmpty ? Lengua.t("col-sin-nombre") : tb.nombre
        let hecha = (try? nucleo.crearTablaConFilas(chat: tb.chat, nombre: nombre, filas: tb.filas, cabecera: true)) != nil
        avisar(Lengua.t(hecha ? "col-exp-tabla-hecha" : "col-exp-error"))
    }

    /// Eligiendo el archivo que se importa, y si va a la abierta o a una
    /// coleccion nueva.
    @Published var importando = false
    private var aLaAbierta = false

    func elegirQueImportar(aLaAbierta: Bool) {
        self.aLaAbierta = aLaAbierta
        importando = true
    }

    /// **Importar** un CSV, Excel, Markdown o JSON (Windows eee90671, Mac
    /// 9539bbf2): a la coleccion abierta, en un paso de deshacer, o a una
    /// nueva con el nombre del archivo.
    func importar(_ url: URL) {
        let dentro = url.startAccessingSecurityScopedResource()
        defer { if dentro { url.stopAccessingSecurityScopedResource() } }
        guard let datos = try? Data(contentsOf: url) else {
            CuadrosIPad.avisar(Lengua.t("col-imp-no-se-lee"))
            return
        }
        let r = mesa.importar(bytes: datos, archivo: url.lastPathComponent, destino: aLaAbierta ? elegida : nil,
                              locale: Lengua.catalogo.etiqueta())
        guard r.ok else {
            CuadrosIPad.avisar(Lengua.t(r.error ?? "col-imp-no-se-lee"))
            return
        }
        releer()
        if let b = r.base, b != elegida {
            buscarColeccion = ""
            elegir(b)
        }
        var partes = [Lengua.t("col-imp-hecho", ["d1": Lengua.t("col-n-filas", ["d1": Int(r.creadas)])])]
        if r.actualizadas > 0 { partes.append(Lengua.t("col-imp-actualizadas", ["d1": Int(r.actualizadas)])) }
        if r.sinConvertir > 0 { partes.append(Lengua.t("col-imp-sin-convertir", ["d1": Int(r.sinConvertir)])) }
        avisar(partes.joined(separator: " · "))
    }

    #if targetEnvironment(simulator)
    /// `-PixPinModo tabla|lista|tablero|mes|semana|galeria|cronograma|grafico` al arrancar: las fotos de
    /// `herramientas/app.sh capturas`, con una coleccion de ejemplo.
    func ponerModoDeCapturas() {
        guard let modo = UserDefaults.standard.string(forKey: "PixPinModo"),
              ["tabla", "lista", "tablero", "mes", "semana", "galeria", "cronograma", "grafico", "documento", "inbox"].contains(modo), tabla == nil else { return }
        if modo == "inbox" { return abrirInbox() }
        if modo == "documento" { return crearDeSerie("actas") }
        let calendario = modo == "mes" || modo == "semana"
        crearDeSerie(calendario || modo == "cronograma" ? "actas" : "incidencias")
        let tipo = calendario ? "calendario" : modo
        vistaNueva(Lengua.t("col-vista-\(tipo)"), tipo: tipo)
        if calendario { ponerCalendario(modo: modo) }
        if modo == "lista" || modo == "tablero", let p = tabla?.propiedades.first(where: { $0.agrupable && !$0.opciones.isEmpty }) {
            agrupar(p.id)
        }
    }
    #endif

    static let importables = ["csv", "tsv", "txt", "xlsx", "md", "json"].compactMap { UTType(filenameExtension: $0) }

    /// Lo llegado al sincronizar.
    func releer() {
        // Lo cambiado sin pasar por la abierta (otra base, la sincro): los
        // rollups y relaciones que lo leen (Windows 5f723fa8, Mac cf0ceb50).
        _ = mesa.atenderCambios()
        propias = mesa.plantillasPropias()
        colecciones = Self.ordenadas(mesa.colecciones())
        papelera = mesa.papelera()
        cargarTabla()
        version += 1
    }

    private var retomado = false

    /// **Lo que quedo a medio copiar** a una base (Mac 08f873a8, Windows
    /// eb5e36ec), una vez al abrir la Mesa.
    func retomarLoApuntado() async {
        guard !retomado else { return }
        retomado = true
        let mesa = mesa
        let locale = Lengua.catalogo.etiqueta()
        let avisos = await Task.detached(priority: .utility) { mesa.retomarPorEnlazar(locale: locale) }.value
        guard !avisos.isEmpty else { return }
        avisar(avisos.joined(separator: " · "))
        cargarTabla()
    }

    private func cargarTabla() {
        tabla = elegida.flatMap { mesa.tabla(id: $0, busqueda: buscarFila) }
    }

    // MARK: La papelera de bases (Windows 9e4bba38 y c3e600e5, Mac 4de7686c)

    /// Las tiradas, la mas reciente primero.
    @Published private(set) var papelera: [ColeccionMac] = []

    /// La descripcion de la abierta.
    var descripcion: String? { colecciones.first { $0.id == elegida }?.descripcion }

    /// Pregunta y la manda a la papelera; se restaura desde la lista.
    func tirar(_ c: ColeccionMac) {
        CuadrosIPad.confirmar(Lengua.t("mesa-b-borrar-texto"), titulo: Lengua.t("mesa-b-borrar-titulo", ["d1": c.nombre]),
                              si: Lengua.t("mesa-b-a-la-papelera"), peligro: true) { [weak self] si in
            guard let self, si else { return }
            self.papeleraHecha(self.mesa.aLaPapelera(id: c.id, tirar: true))
            if self.elegida == c.id { self.elegir(nil) }
        }
    }

    /// «Duplicar la base de datos» (Windows 2b66eb1e, Mac 9c1695e0): se abre
    /// la copia, que abajo dice como fue.
    func duplicar(_ c: ColeccionMac) {
        let copia = mesa.duplicarBase(id: c.id, locale: Lengua.catalogo.etiqueta())
        papeleraHecha(copia != nil)
        if let copia {
            elegir(copia.id)
            avisar(copia.aviso)
        }
    }

    func restaurar(_ c: ColeccionMac) { papeleraHecha(mesa.aLaPapelera(id: c.id, tirar: false)) }

    /// Se va de todos los aparatos: se pregunta.
    func borrarParaSiempre(_ c: ColeccionMac) {
        CuadrosIPad.confirmar(Lengua.t("mesa-b-para-siempre-texto"),
                              titulo: Lengua.t("mesa-b-para-siempre-titulo", ["d1": c.nombre]),
                              si: Lengua.t("borr-para-siempre"), peligro: true) { [weak self] si in
            guard let self, si else { return }
            let hecho = self.mesa.borrarParaSiempre(id: c.id)
            self.papeleraHecha(hecho)
            if !hecho { CuadrosIPad.avisar(Lengua.t("mesa-b-no-borrada", ["d1": c.nombre])) }
        }
    }

    func ponerDescripcion(_ id: String, _ texto: String) { papeleraHecha(mesa.ponerDescripcion(id: id, texto: texto)) }

    private func papeleraHecha(_ hecho: Bool) {
        UINotificationFeedbackGenerator().notificationOccurred(hecho ? .success : .error)
        releer()
    }

    /// Un cambio en la coleccion abierta: la tabla y el recuento de la lista.
    func cambiar(_ hacer: (String) -> Bool) {
        guard let id = elegida else { return }
        if !hacer(id) { UINotificationFeedbackGenerator().notificationOccurred(.error) }
        releer()
    }

    func nuevaFila(_ titulo: String) { cambiar { mesa.nuevaFila(id: $0, titulo: titulo) } }
    func borrar(_ fila: String) { cambiar { mesa.borrarFilas(id: $0, filas: [fila]) } }
    func ponerTitulo(_ fila: String, _ titulo: String) { cambiar { mesa.ponerTitulo(id: $0, fila: fila, titulo: titulo) } }
    func ordenar(_ prop: String?, asc: Bool) { cambiar { mesa.ordenar(id: $0, prop: prop, asc: asc) } }
    func agrupar(_ prop: String?) { cambiar { mesa.agrupar(id: $0, prop: prop) } }
    func alternarVisible(_ prop: String) { cambiar { mesa.alternarVisible(id: $0, prop: prop) } }
    func moverColumna(_ prop: String, _ delta: Int32) { cambiar { mesa.moverColumna(id: $0, prop: prop, delta: delta) } }
    /// «Ver» > «Diseno» (Windows e2cdd250, Mac 56bd4e34).
    func cambiarTipoDeVista(_ tipo: String) { cambiar { mesa.cambiarTipoDeVista(id: $0, tipo: tipo) } }
    func alternarAjustarTexto() { cambiar { mesa.alternarAjustarTexto(id: $0) } }
    /// El editor de propiedad: si se pudo.
    func guardarPropiedad(_ p: PropiedadMac?, nombre: String, tipo: String, nuevas: [String], quitar: [String],
                          enlace: EnlaceDePropiedadMac? = nil) -> Bool {
        var hecho = false
        cambiar { id in
            hecho = mesa.guardarPropiedadCon(id: id, prop: p?.id, nombre: nombre, tipo: tipo, opcionesNuevas: nuevas,
                                             quitarOpciones: quitar, enlace: enlace, locale: Lengua.catalogo.etiqueta())
            return hecho
        }
        return hecho
    }
    func duplicarPropiedad(_ p: PropiedadMac) {
        cambiar { mesa.duplicarPropiedad(id: $0, prop: p.id, locale: Lengua.catalogo.etiqueta()) }
    }
    func borrarPropiedad(_ p: PropiedadMac) { cambiar { mesa.borrarPropiedad(id: $0, prop: p.id) } }
    func elegirVista(_ v: String) { cambiar { mesa.elegirVista(id: $0, vista: v) } }
    func vistaNueva(_ nombre: String, tipo: String) { cambiar { mesa.vistaNueva(id: $0, nombre: nombre, tipo: tipo) } }
    func renombrarVista(_ v: String, _ nombre: String) { cambiar { mesa.renombrarVista(id: $0, vista: v, nombre: nombre) } }
    func ponerCalculo(_ prop: String, _ funcion: String) { cambiar { mesa.ponerCalculo(id: $0, prop: prop, funcion: funcion) } }
    func deshacer() { cambiar { mesa.deshacer(id: $0) } }
    func rehacer() { cambiar { mesa.rehacer(id: $0) } }
    func ponerFiltro(todas: Bool, grupos: [Bool], _ condiciones: [CondicionMac]) {
        cambiar { mesa.ponerFiltroConGrupos(id: $0, todas: todas, grupos: grupos, condiciones: condiciones) }
    }
}

/// La seccion Mesa.
struct VistaMesaIPad: View {
    @StateObject private var m: ModeloMesa

    init(almacen: Almacen) {
        let nucleo = almacen.nucleo
        _m = StateObject(wrappedValue: ModeloMesa(mesa: nucleo.mesa(locale: Lengua.catalogo.etiqueta()), nucleo: nucleo))
    }

    /// Desde este ancho, la lista y la coleccion a la vez.
    static let anchoDeDos: CGFloat = 760

    var body: some View {
        GeometryReader { geo in
            if geo.size.width >= Self.anchoDeDos {
                HStack(spacing: 0) {
                    ListaDeMesa(m: m)
                        .environment(\.horizontalSizeClass, .compact)
                        .frame(width: 290)
                    Paleta.v2.linea.frame(width: 1)
                    if let t = m.tabla {
                        // Al lado de la lista, flecha solo para volver al documento.
                        VistaColeccionIPad(t: t, m: m)
                            .environment(\.volverDeLaPila, m.vuelta == nil ? nil : { m.volver() })
                            .id(m.elegida)
                    } else {
                        VistaInboxIPad(m: m).environment(\.volverDeLaPila, nil)
                    }
                }
            } else if let t = m.tabla {
                VistaColeccionIPad(t: t, m: m)
                    .environment(\.volverDeLaPila, { m.volver() })
                    .id(m.elegida)
            } else if m.enInbox {
                VistaInboxIPad(m: m).environment(\.volverDeLaPila, { m.elegir(nil) })
            } else {
                ListaDeMesa(m: m)
            }
        }
        .ventanaConCabecera()
        .onReceive(NotificationCenter.default.publisher(for: .pixpinTrajoCambios)) { _ in m.releer() }
        #if targetEnvironment(simulator)
        .onAppear { m.ponerModoDeCapturas() }
        // Lo que quedo a medio copiar a una base al cerrarse la app.
        .task { await m.retomarLoApuntado() }
        #endif
        .fileImporter(isPresented: $m.importando, allowedContentTypes: ModeloMesa.importables) { r in
            if case let .success(url) = r { m.importar(url) }
        }
    }
}

/// La Mesa: el Inbox, tus bases, las vistas de tus datos y la papelera, con
/// su buscador y «Colección nueva».
private struct ListaDeMesa: View {
    @ObservedObject var m: ModeloMesa
    @State private var describiendo: DescripcionDeBase?

    var body: some View {
        VStack(spacing: 0) {
            Cabecera(Lengua.t("col-mesa"),
                     buscador: BuscadorCabecera($m.buscarColeccion, pista: Lengua.t("col-mesa-buscar"))) {
                menuNueva
            }
            if !m.mesa.guarda() {
                Label(Lengua.t("col-win-aviso-prueba"), systemImage: "info.circle")
                    .font(.caption).foregroundStyle(Paleta.v2.gris)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, 16).padding(.vertical, 8)
            }
            if m.vistas.isEmpty, !m.buscarColeccion.isEmpty {
                Text(Lengua.t("col-mesa-nada"))
                    .foregroundStyle(Paleta.v2.gris)
                    .multilineTextAlignment(.center)
                    .padding(32)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                List {
                    if m.buscarColeccion.isEmpty, m.mesa.guarda() {
                        Section { TarjetaDelInbox(m: m).listRowBackground(Paleta.v2.tarjeta) }
                    }
                    let mias = m.vistas.filter { !$0.sistema }
                    // El Inbox ya va arriba, en su tarjeta: no dos veces.
                    let conTarjeta = m.buscarColeccion.isEmpty && m.mesa.guarda()
                    let solas = m.vistas.filter { $0.sistema && !(conTarjeta && $0.icono == "inbox") }
                    if !mias.isEmpty || m.buscarColeccion.isEmpty {
                        Section(Lengua.t("mesa-tus-bases")) {
                            if mias.isEmpty {
                                Text(Lengua.t("mesa-sin-bases-texto")).font(.system(size: 14)).foregroundStyle(Paleta.v2.gris)
                                    .listRowBackground(Paleta.v2.tarjeta)
                            }
                            ForEach(mias, id: \.id) { c in fila(c) }
                        }
                    }
                    if !solas.isEmpty {
                        Section(Lengua.t("mesa-mas-vistas")) { ForEach(solas, id: \.id) { c in fila(c) } }
                    }
                    if !m.papelera.isEmpty, m.buscarColeccion.isEmpty { Section { papelera } }
                }
                .scrollContentBackground(.hidden)
            }
        }
        .background(Paleta.v2.fondo)
        .sheet(item: $describiendo) { d in HojaDeDescripcion(d: d) { m.ponerDescripcion(d.id, $0) } }
    }

    private func fila(_ c: ColeccionMac) -> some View {
        Button { m.elegir(c.id) } label: {
            HStack(spacing: 10) {
                IconoDeColeccion(icono: c.icono)
                Text(c.nombre).foregroundStyle(Paleta.v2.texto).lineLimit(1)
                Spacer(minLength: 8)
                Text("\(c.filas)").foregroundStyle(Paleta.v2.gris).monospacedDigit()
            }
            .frame(minHeight: 36)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .listRowBackground(c.id == m.elegida ? Paleta.v2.acento.opacity(0.18) : Paleta.v2.tarjeta)
        .contextMenu {
            if !c.sistema {
                Button { describiendo = DescripcionDeBase(id: c.id, nombre: c.nombre, texto: c.descripcion ?? "") } label: {
                    Label(Lengua.t(c.descripcion == nil ? "mesa-b-anadir-descripcion" : "mesa-b-editar-descripcion"),
                          systemImage: "text.alignleft")
                }
                Button { m.duplicar(c) } label: { Label(Lengua.t("mesa-b-duplicar"), systemImage: "plus.square.on.square") }
                Button(role: .destructive) { m.tirar(c) } label: {
                    Label(Lengua.t("mesa-b-a-la-papelera"), systemImage: "trash")
                }
            }
        }
        .swipeActions(edge: .trailing) {
            if !c.sistema {
                // Sin `role`: la fila no se va hasta que se confirma.
                Button { m.tirar(c) } label: { Label(Lengua.t("mesa-b-a-la-papelera"), systemImage: "trash") }
                    .tint(.red)
            }
        }
    }

    /// Una sola linea al final, solo si hay algo tirado.
    private var papelera: some View {
        Menu {
            ForEach(m.papelera, id: \.id) { c in
                Menu {
                    Button { m.restaurar(c) } label: { Label(Lengua.t("mesa-b-restaurar"), systemImage: "arrow.uturn.backward") }
                    Button(role: .destructive) { m.borrarParaSiempre(c) } label: {
                        Label(Lengua.t("borr-para-siempre"), systemImage: "trash.slash")
                    }
                } label: { Text(verbatim: c.nombre) }
            }
        } label: {
            HStack(spacing: 10) {
                Image(systemName: "trash").frame(width: 28)
                Text(Lengua.t("mesa-b-papelera-n", ["d1": m.papelera.count])).lineLimit(1)
                Spacer(minLength: 8)
                Image(systemName: "chevron.up.chevron.down").font(.system(size: 12))
            }
            .foregroundStyle(Paleta.v2.gris)
            .frame(minHeight: 36)
            .contentShape(Rectangle())
        }
        .listRowBackground(Paleta.v2.tarjeta)
    }

    /// **«Nueva colección»** (Windows `NuevaColeccion`): en blanco o desde
    /// una plantilla de serie, por grupos.
    private var menuNueva: some View {
        Menu {
            Button { m.crearColeccion() } label: { Label(Lengua.t("col-plc-en-blanco"), systemImage: "plus") }
            Button { m.elegirQueImportar(aLaAbierta: false) } label: {
                Label(Lengua.t("col-imp-titulo") + "…", systemImage: "square.and.arrow.down")
            }
            if !m.propias.isEmpty {
                Section(Lengua.t("col-plc-mias")) {
                    ForEach(m.propias, id: \.id) { p in
                        Button { m.crearDePropia(p.id) } label: { Text(verbatim: "\(p.icono ?? "🗂") \(p.nombre)") }
                    }
                    Menu {
                        ForEach(m.propias, id: \.id) { p in
                            Button(role: .destructive) {
                                // Se borra en todos los aparatos: se pregunta.
                                CuadrosIPad.confirmar(p.nombre, titulo: Lengua.t("col-plc-borrar"),
                                                      si: Lengua.t("chat-borrar"), peligro: true) { si in
                                    if si { m.borrarPlantilla(p.id) }
                                }
                            } label: { Text(verbatim: p.nombre) }
                        }
                    } label: { Label(Lengua.t("col-plc-borrar"), systemImage: "trash") }
                }
            }
            ForEach(m.gruposDePlantillas, id: \.self) { g in
                Section(g) {
                    ForEach(m.plantillas.filter { $0.grupo == g }, id: \.id) { p in
                        Button("\(p.icono) \(p.nombre)") { m.crearDeSerie(p.id) }
                    }
                }
            }
        } label: {
            Image(systemName: "plus")
                .font(.system(size: 15))
                .foregroundStyle(Paleta.v2.texto)
                .frame(width: 40, height: 40)
                .contentShape(Circle())
        }
        .cristal(Circle(), interactivo: true)
        .accessibilityLabel(Lengua.t("col-plc-titulo"))
    }
}

private struct DescripcionDeBase: Identifiable {
    let id: String
    let nombre: String
    let texto: String
}

/// La descripcion de una base; en blanco se quita.
private struct HojaDeDescripcion: View {
    let d: DescripcionDeBase
    let guardar: (String) -> Void
    @State private var texto: String
    @FocusState private var escribiendo: Bool
    @Environment(\.dismiss) private var cerrar

    init(d: DescripcionDeBase, guardar: @escaping (String) -> Void) {
        self.d = d
        self.guardar = guardar
        _texto = State(initialValue: d.texto)
    }

    var body: some View {
        NavigationStack {
            Form {
                TextField(Lengua.t("mesa-b-descripcion-opcional"), text: $texto, axis: .vertical)
                    .lineLimit(4...10)
                    .focused($escribiendo)
            }
            .navigationTitle(d.nombre)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(Lengua.t("col-win-cancelar")) { cerrar() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(Lengua.t("col-win-guardar")) { guardar(texto); cerrar() }
                }
            }
        }
        .presentationDetents([.medium])
        .onAppear { escribiendo = true }
    }
}

/// El icono de una coleccion: su emoji, o el dibujo de las del sistema (el
/// nucleo dice «chat», «folder»… y no hay que escribirlo tal cual).
struct IconoDeColeccion: View {
    let icono: String?

    static func simbolo(_ nombre: String?) -> String? {
        switch nombre {
        case "chat": "bubble.left.and.bubble.right"
        case "message": "text.bubble"
        case "task": "checklist"
        case "folder": "folder"
        case "photo": "photo"
        case "draw": "scribble.variable"
        case "mic": "mic"
        case "inbox": "tray"
        default: nil
        }
    }

    var body: some View {
        Group {
            if let s = Self.simbolo(icono) {
                Image(systemName: s).foregroundStyle(Paleta.v2.acento)
            } else {
                Text(verbatim: icono ?? "🗂")
            }
        }
        .font(.system(size: 17))
        .frame(width: 28)
        .accessibilityHidden(true)
    }
}

/// **La pantalla de una coleccion**: la cabecera con el buscador, las
/// pestanas de sus vistas, las filas, la caja de «Nueva fila» y los calculos.
private struct VistaColeccionIPad: View {
    let t: TablaMac
    @ObservedObject var m: ModeloMesa
    @State private var nueva = ""
    /// La fila abierta como documento.
    @State private var abierta: FilaElegida?
    @State private var filtrando = false
    /// La propiedad que se edita (o una nueva).
    @State private var propiedad: PropiedadEnEdicion?
    /// La IA de las bases abierta (crear o rellenar).
    @State private var pedirIa: PeticionDeFilas?
    @Environment(\.horizontalSizeClass) private var clase

    /// La tabla sin agrupar, por columnas: donde caben (el iPad).
    private var rejilla: Bool {
        clase != .compact && !t.columnasIds.isEmpty && t.filas.allSatisfy { $0.grupo.isEmpty }
    }

    var body: some View {
        VStack(spacing: 0) {
            Cabecera(t.nombre, subtitulo: Int(t.total) == t.filas.count ? "\(t.total)" : "\(t.filas.count) / \(t.total)",
                     buscador: BuscadorCabecera($m.buscarFila, pista: Lengua.t("col-buscar"))) {
                BotonCabecera(icono: "arrow.uturn.backward", ayuda: Lengua.t("bandeja2-deshacer")) { m.deshacer() }
                    .disabled(!t.puedeDeshacer)
                    .keyboardShortcut("z", modifiers: .command)
                menuVer
            }
            if let d = m.descripcion {
                Text(verbatim: d)
                    .font(.system(size: 13)).foregroundStyle(Paleta.v2.gris).lineLimit(2)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, 16).padding(.top, 6)
            }
            if m.enPrestada {
                Text(Lengua.t("col-enl-aviso-prestada"))
                    .font(.system(size: 13)).foregroundStyle(Paleta.v2.gris).lineLimit(2)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, 16).padding(.top, 6)
            }
            pestanas
            let tipo = t.vistas.first { $0.id == t.vistaPuesta }?.tipo
            if tipo == "grafico", let id = m.elegida {
                // La vista Grafico (Windows 12be1010, Mac 8932462c).
                VistaGraficoIPad(id: id, t: t, m: m)
            } else if tipo == "calendario" {
                VistaCalendarioIPad(t: t, m: m, abrir: abrir)
            } else if tipo == "galeria", let g = m.galeria {
                VistaGaleriaIPad(g: g, t: t, m: m, abrir: abrir)
                if !t.soloLectura, !g.agrupada { cajaNueva }
            } else if tipo == "cronograma", let c = m.cronograma {
                VistaCronogramaIPad(c: c, t: t, m: m, abrir: abrir)
                if !t.soloLectura { cajaNueva }
            } else if tipo == "tablero", let b = m.tablero {
                VistaTableroIPad(b: b, t: t, m: m, abrir: abrir)
            } else if tipo == "lista", let l = m.lista {
                VistaListaIPad(lista: l, t: t, m: m, abrir: abrir)
                // Agrupada, cada grupo lleva su «+».
                if !t.soloLectura, !l.agrupada { cajaNueva }
                calculos
            } else if rejilla, let id = m.elegida {
                VistaRejillaIPad(id: id, t: t, m: m, abrir: abrir) { propiedad = PropiedadEnEdicion(p: $0) }
                if !t.soloLectura { cajaNueva }
                calculos
            } else {
                filas
                if !t.soloLectura { cajaNueva }
                calculos
            }
        }
        .background(Paleta.v2.fondo)
        .overlay(alignment: .bottom) {
            AvisoDeMesa(m: m).padding(.bottom, 72)
        }
        .sheet(isPresented: $filtrando) {
            FiltroDeMesa(t: t) { m.ponerFiltro(todas: $0, grupos: $1, $2) }.presentationDetents([.medium, .large])
        }
        .sheet(item: $propiedad) { e in HojaDePropiedad(p: e.p, m: m) }
        .sheet(item: $pedirIa) { p in HojaIaIPad(peticion: p, m: m) }
        .sheet(item: $m.historialDe) { f in HojaDeHistorial(fila: f, m: m) }
        .sheet(item: $abierta) { f in
            if let id = m.elegida { VistaDocumentoIPad(id: id, fila: f.id, m: m) }
        }
        .sheet(item: $m.plantillaAbierta) { p in
            VistaDocumentoIPad(id: p.id, fila: p.fila, m: m, plantilla: p)
        }
        .onAppear {
            // De vuelta de «Ver todas»: el documento de donde se vino.
            if let f = m.filaDeVuelta() { abrir(f) }
        }
        #if DEBUG
        .onAppear {
            // Las capturas: la primera fila, abierta.
            if UserDefaults.standard.string(forKey: "PixPinModo") == "documento", let f = t.filas.first { abrir(f.id) }
        }
        #endif
    }

    /// «Rehacer», sin el atajo de Windows que lleva detras el texto.
    private var rehacer: String {
        Lengua.t("col-win-rehacer").components(separatedBy: " (").first ?? ""
    }

    /// **«Ver»**: ordenar, agrupar, las propiedades, el filtro y rehacer.
    private var menuVer: some View {
        Menu {
            // Las del sistema (tareas, fotos…) solo se leen: exportarlas si.
            if !t.soloLectura {
                Menu {
                    marcado(Lengua.t("col-sin-orden"), t.ordenPor == nil) { m.ordenar(nil, asc: true) }
                    ForEach(t.propiedades, id: \.id) { p in
                        marcado(Lengua.t("col-orden-asc", ["d1": p.nombre]), t.ordenPor == p.id && t.ordenAsc) {
                            m.ordenar(p.id, asc: true)
                        }
                        marcado(Lengua.t("col-orden-desc", ["d1": p.nombre]), t.ordenPor == p.id && !t.ordenAsc) {
                            m.ordenar(p.id, asc: false)
                        }
                    }
                } label: { Label(Lengua.t("col-ver-ordenar"), systemImage: "arrow.up.arrow.down") }
                Menu {
                    marcado(Lengua.t("col-sin-agrupar"), t.agruparPor == nil) { m.agrupar(nil) }
                    ForEach(t.propiedades.filter(\.agrupable), id: \.id) { p in
                        marcado(p.nombre, t.agruparPor == p.id) { m.agrupar(p.id) }
                    }
                } label: { Label(Lengua.t("col-ver-agrupar"), systemImage: "rectangle.3.group") }
                // El tipo de la vista puesta y, en una tabla, «Ajustar texto».
                Menu {
                    let puesta = t.vistas.first { $0.id == t.vistaPuesta }?.tipo
                    ForEach(t.tiposNuevos, id: \.self) { tipo in
                        marcado(Lengua.t("col-vista-\(tipo)"), tipo == puesta) {
                            if tipo != puesta { m.cambiarTipoDeVista(tipo) }
                        }
                    }
                    if let a = t.ajustarTexto {
                        Divider()
                        marcado(Lengua.t("col-ajustar-texto"), a) { m.alternarAjustarTexto() }
                    }
                } label: { Label(Lengua.t("col-ver-diseno"), systemImage: "square.grid.2x2") }
                Menu {
                    ForEach(t.propiedades, id: \.id) { p in
                        marcado(p.nombre, p.visible) { m.alternarVisible(p.id) }
                    }
                    Divider()
                    // En la rejilla se mueven desde su cabecera.
                    if !rejilla, t.columnasIds.count > 1 {
                        ForEach(Array(t.columnasIds.enumerated()), id: \.element) { i, c in
                            Menu(i < t.columnas.count ? t.columnas[i] : "") {
                                MoverColumna(columna: c, primera: i == 0, ultima: i == t.columnasIds.count - 1, m: m)
                            }
                        }
                        Divider()
                    }
                    Menu(Lengua.t("col-editar-propiedad")) {
                        ForEach(t.propiedades, id: \.id) { p in
                            Button(p.nombre) { propiedad = PropiedadEnEdicion(p: p) }
                        }
                    }
                    Button { propiedad = PropiedadEnEdicion(p: nil) } label: {
                        Label(Lengua.t("col-propiedad-nueva"), systemImage: "plus")
                    }
                } label: { Label(Lengua.t("col-ver-propiedades"), systemImage: "eye") }
                switch t.vistas.first(where: { $0.id == t.vistaPuesta })?.tipo {
                case "galeria": if let g = m.galeria { OpcionesDeGaleria(g: g, m: m) }
                case "cronograma": if let c = m.cronograma { OpcionesDeCronograma(c: c, m: m) }
                default: EmptyView()
                }
                Button { filtrando = true } label: {
                    Label(t.filtro.condiciones.isEmpty ? Lengua.t("col-ver-filtro")
                        : "\(Lengua.t("col-ver-filtro")) (\(t.filtro.condiciones.count))",
                        systemImage: "line.3.horizontal.decrease.circle")
                }
                Divider()
                Button { m.elegirQueImportar(aLaAbierta: true) } label: {
                    Label(Lengua.t("col-imp-titulo") + "…", systemImage: "square.and.arrow.down")
                }
                Button { m.pegarFilas() } label: { Label(Lengua.t("col-menu-pegar"), systemImage: "doc.on.clipboard") }
                if let id = m.elegida, !m.enPrestada {
                    Menu {
                        Button(Lengua.t("col-ia-crear") + "…") { pedirIa = PeticionDeFilas(base: id, filas: []) }
                        Button(Lengua.t("col-ia-rellenar") + "…") {
                            let filas = m.mesa.iaFilasARellenar(id: id, elegidas: [])
                            if filas.isEmpty {
                                m.avisar(Lengua.t("col-ia-fallo-nada"))
                            } else {
                                pedirIa = PeticionDeFilas(base: id, filas: filas)
                            }
                        }
                    } label: { Label("IA", systemImage: "sparkles") }
                }
            }
            Menu {
                ForEach([false, true], id: \.self) { entera in
                    let filas = Int(entera ? t.total : UInt32(t.filas.count))
                    Section(Lengua.t(entera ? "col-exp-entera" : "col-exp-vista", ["d1": Lengua.t("col-n-filas", ["d1": filas])])) {
                        Button("CSV — " + Lengua.t("col-exp-csv-det")) { m.exportar("csv", entera: entera) }
                        Button("Excel — " + Lengua.t("col-exp-xlsx-det")) { m.exportar("xlsx", entera: entera) }
                        Button("Markdown — " + Lengua.t("col-exp-md-det")) { m.exportar("md", entera: entera) }
                        Button(Lengua.t("col-exp-json") + " — " + Lengua.t("col-exp-json-det")) { m.exportar("json", entera: entera) }
                        Button(Lengua.t("col-exp-tabla") + " — " + Lengua.t("col-exp-tabla-det")) { m.aTablaDelChat(entera: entera) }
                    }
                }
            } label: { Label(Lengua.t("col-exp-titulo"), systemImage: "square.and.arrow.up") }
            if !t.soloLectura {
                Divider()
                Button { m.rehacer() } label: { Label(rehacer, systemImage: "arrow.uturn.forward") }
                    .disabled(!t.puedeRehacer)
                Divider()
                GestionarPlantillas(pls: m.plantillasDeFila, t: t, m: m)
                if m.mesa.guarda() {
                    Menu {
                        Button(Lengua.t("col-plc-incluir-filas")) { m.guardarComoPlantilla(conFilas: true) }
                        Button(Lengua.t("col-plc-guardar-como")) { m.guardarComoPlantilla(conFilas: false) }
                    } label: { Label(Lengua.t("col-plc-guardar-como"), systemImage: "square.on.square") }
                }
            }
        } label: {
            Image(systemName: "slider.horizontal.3")
                .font(.system(size: 15))
                .foregroundStyle(t.filtro.condiciones.isEmpty ? Paleta.v2.texto : Paleta.v2.acento)
                .frame(width: 40, height: 40)
                .contentShape(Circle())
        }
        .cristal(Circle(), interactivo: true)
        .accessibilityLabel(Lengua.t("col-ver"))
    }

    @ViewBuilder
    private func marcado(_ rotulo: String, _ puesto: Bool, _ hacer: @escaping () -> Void) -> some View {
        Button(action: hacer) {
            if puesto { Label(rotulo, systemImage: "checkmark") } else { Text(rotulo) }
        }
    }

    /// Las vistas de la coleccion y «Vista nueva»; manteniendo una, su nombre.
    private var pestanas: some View {
        ScrollView(.horizontal) {
            HStack(spacing: 6) {
                ForEach(t.vistas, id: \.id) { v in
                    let puesta = v.id == t.vistaPuesta
                    Button { m.elegirVista(v.id) } label: {
                        Text(v.nombre)
                            .font(.system(size: 14, weight: puesta ? .semibold : .regular))
                            .foregroundStyle(puesta ? Color.white : Paleta.v2.texto)
                            .padding(.horizontal, 12)
                            .frame(height: 34)
                            .background(puesta ? Paleta.v2.azulLleno : Paleta.v2.caja, in: Capsule())
                    }
                    .buttonStyle(.plain)
                    .contextMenu {
                        Button {
                            CuadrosIPad.pedirTexto(Lengua.t("col-ver-renombrar"), pista: v.nombre) { nombre in
                                if let nombre, !nombre.isEmpty { m.renombrarVista(v.id, nombre) }
                            }
                        } label: { Label(Lengua.t("col-ver-renombrar"), systemImage: "pencil") }
                    }
                }
                if !t.soloLectura {
                    Menu {
                        ForEach(t.tiposNuevos, id: \.self) { tipo in
                            Button(Lengua.t("col-vista-\(tipo)") + " — " + Lengua.t("col-vista-\(tipo)-desc")) {
                                m.vistaNueva(Lengua.t("col-vista-\(tipo)"), tipo: tipo)
                            }
                        }
                    } label: {
                        Image(systemName: "plus")
                            .foregroundStyle(Paleta.v2.gris)
                            .frame(width: 34, height: 34)
                            .contentShape(Circle())
                    }
                    .accessibilityLabel(Lengua.t("col-vista-nueva"))
                }
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 8)
        }
        .scrollIndicators(.hidden)
    }

    /// Las filas seguidas del mismo grupo, juntas.
    private var secciones: [(grupo: String, filas: [FilaMac])] {
        var r: [(grupo: String, filas: [FilaMac])] = []
        for f in t.filas {
            if let u = r.indices.last, r[u].grupo == f.grupo { r[u].filas.append(f) } else { r.append((f.grupo, [f])) }
        }
        return r
    }

    private var filas: some View {
        List {
            ForEach(Array(secciones.enumerated()), id: \.offset) { _, s in
                Section {
                    ForEach(s.filas, id: \.id) { f in fila(f) }
                } header: {
                    if !s.grupo.isEmpty { Text("\(s.grupo) · \(s.filas.count)") }
                }
            }
        }
        .listStyle(.plain)
        .scrollContentBackground(.hidden)
        .scrollDismissesKeyboard(.interactively)
        .frame(maxHeight: .infinity)
    }

    private func fila(_ f: FilaMac) -> some View {
        Button { abrir(f.id) } label: {
            VStack(alignment: .leading, spacing: 5) {
                Text(f.titulo.isEmpty ? Lengua.t("col-fmt-sin-titulo") : f.titulo)
                    .font(.system(size: 16))
                    .foregroundStyle(f.titulo.isEmpty ? Paleta.v2.gris : Paleta.v2.texto)
                let valores = Array(zip(t.columnas, f.valores)).filter { !$0.1.isEmpty }
                if !valores.isEmpty, t.ajustarTexto == true {
                    // «Ajustar texto»: cada valor entero, en su renglon.
                    ForEach(Array(valores.enumerated()), id: \.offset) { _, par in
                        Text(par.1)
                            .font(.system(size: 13.5))
                            .foregroundStyle(Paleta.v2.cuerpo)
                            .fixedSize(horizontal: false, vertical: true)
                            .accessibilityLabel("\(par.0): \(par.1)")
                    }
                } else if !valores.isEmpty {
                    ScrollView(.horizontal) {
                        HStack(spacing: 6) {
                            ForEach(Array(valores.enumerated()), id: \.offset) { _, par in
                                Text(par.1)
                                    .font(.system(size: 12.5))
                                    .foregroundStyle(Paleta.v2.cuerpo)
                                    .lineLimit(1)
                                    .padding(.horizontal, 8).padding(.vertical, 3)
                                    .background(Paleta.v2.caja, in: Capsule())
                                    .accessibilityLabel("\(par.0): \(par.1)")
                            }
                        }
                    }
                    .scrollIndicators(.hidden)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(t.soloLectura)
        .listRowBackground(Color.clear)
        .contextMenu {
            if !t.soloLectura { AccionesDeFila(fila: f.id, titulo: f.titulo, m: m) }
        }
        .swipeActions(edge: .trailing) {
            if !t.soloLectura {
                Button(role: .destructive) { m.borrar(f.id) } label: { Label(Lengua.t("col-win-borrar"), systemImage: "trash") }
            }
        }
    }

    private func abrir(_ fila: String) {
        abierta = FilaElegida(id: fila, titulo: "")
    }

    /// «Nueva fila»: su titulo e Intro.
    private var cajaNueva: some View {
        let pls = m.plantillasDeFila
        return HStack(spacing: 10) {
            TextField("", text: $nueva, prompt: Text(Lengua.t("col-nueva-fila")).foregroundStyle(Paleta.v2.gris))
                .textFieldStyle(.plain)
                .foregroundStyle(Paleta.v2.texto)
                .submitLabel(.done)
                .onSubmit(anadir)
            BotonCabecera(icono: "plus", ayuda: Lengua.t("col-nueva-fila"), activo: true, accion: anadir)
                .contextMenu {
                    if !pls.plantillas.isEmpty { ElegirPlantilla(pls: pls) { anadir(plantilla: $0) } }
                }
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 8)
        .overlay(alignment: .top) { Paleta.v2.linea.frame(height: 1) }
    }

    /// Con la plantilla de por defecto, si hay.
    private func anadir() { anadir(plantilla: m.plantillasDeFila.defecto) }

    private func anadir(plantilla: String?) {
        m.nuevaFilaCon(nueva.trimmingCharacters(in: .whitespaces), plantilla: plantilla)
        nueva = ""
    }

    /// **Los calculos al pie**: uno por columna visible, con su menu.
    @ViewBuilder private var calculos: some View {
        let visibles = t.propiedades.filter(\.visible)
        if !visibles.isEmpty {
            ScrollView(.horizontal) {
                HStack(spacing: 14) {
                    ForEach(visibles, id: \.id) { p in
                        Menu {
                            ForEach(p.calculos, id: \.self) { f in
                                marcado(Lengua.t(claveDeCalculo(funcion: f)), f == p.calculo) { m.ponerCalculo(p.id, f) }
                            }
                        } label: {
                            Text(p.calculo == "ninguno" ? p.nombre
                                 : "\(p.nombre): \(Lengua.t(claveDeCalculo(funcion: p.calculo))) \(p.resultado)")
                                .font(.caption)
                                .foregroundStyle(p.calculo == "ninguno" ? Paleta.v2.gris : Paleta.v2.texto)
                                .frame(minHeight: 32)
                        }
                        .disabled(t.soloLectura)
                    }
                }
                .padding(.horizontal, 16)
            }
            .scrollIndicators(.hidden)
            .accessibilityLabel(Lengua.t("col-ver-calculos"))
        }
    }
}

/// **El filtro de la vista**: todas (Y) o alguna (O) de las condiciones. Uno
/// con grupos dentro, de otro aparato, solo se ve.
/// El de una vista o el de una vista enlazada de un documento.
struct FiltroDeMesa: View {
    let t: TablaMac
    typealias Poner = (_ todas: Bool, _ grupos: [Bool], _ condiciones: [CondicionMac]) -> Void
    let poner: Poner
    @State private var todas: Bool
    /// «Todas» de cada grupo (un nivel; Windows e2cdd250, Mac 6040c57b).
    @State private var grupos: [Bool]
    @State private var condiciones: [CondicionMac]
    @Environment(\.dismiss) private var cerrar

    init(t: TablaMac, poner: @escaping Poner) {
        self.t = t
        self.poner = poner
        _todas = State(initialValue: t.filtro.todas)
        _condiciones = State(initialValue: t.filtro.condiciones)
        _grupos = State(initialValue: t.filtro.grupos)
    }

    var body: some View {
        NavigationStack {
            Form {
                if !t.filtro.editable {
                    Text(Lengua.t("col-filtro-avanzado")).foregroundStyle(.secondary)
                } else {
                    todasOAlguna($todas)
                    ForEach(las(de: 0), id: \.self) { i in
                        Section { condicion(i) }
                    }
                    ForEach(grupos.indices, id: \.self) { k in grupo(k) }
                    Section {
                        Button { anadir() } label: { Label(Lengua.t("col-condicion"), systemImage: "plus") }
                        Button {
                            grupos.append(true)
                            anadir(a: UInt32(grupos.count))
                        } label: { Label(Lengua.t("col-grupo"), systemImage: "plus.rectangle.on.rectangle") }
                        if !t.filtro.condiciones.isEmpty {
                            Button(Lengua.t("col-quitar-filtros"), role: .destructive) {
                                poner(true, [], [])
                                cerrar()
                            }
                        }
                    }
                }
            }
            .navigationTitle(Lengua.t("col-ver-filtro"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(Lengua.t("col-win-cancelar")) { cerrar() }
                }
                if t.filtro.editable {
                    ToolbarItem(placement: .confirmationAction) {
                        Button(Lengua.t("col-aplicar")) {
                            poner(todas, grupos, condiciones)
                            cerrar()
                        }
                    }
                }
            }
        }
    }

    private func todasOAlguna(_ v: Binding<Bool>) -> some View {
        Picker("", selection: v) {
            Text(Lengua.t("col-todas")).tag(true)
            Text(Lengua.t("col-alguna")).tag(false)
        }
        .pickerStyle(.segmented)
        .labelsHidden()
    }

    /// Las condiciones del grupo `g` (0: las sueltas).
    private func las(de g: UInt32) -> [Int] { condiciones.indices.filter { condiciones[$0].grupo == g } }

    /// Un grupo: su «todas/alguna», sus condiciones y quitarlo entero.
    private func grupo(_ k: Int) -> some View {
        Section(Lengua.t("col-grupo")) {
            todasOAlguna(Binding(get: { grupos.indices.contains(k) ? grupos[k] : true },
                                 set: { if grupos.indices.contains(k) { grupos[k] = $0 } }))
            ForEach(las(de: UInt32(k + 1)), id: \.self) { i in condicion(i) }
            Button { anadir(a: UInt32(k + 1)) } label: { Label(Lengua.t("col-condicion"), systemImage: "plus") }
            Button("\(Lengua.t("col-quitar")): \(Lengua.t("col-grupo"))", role: .destructive) { quitarGrupo(k) }
        }
    }

    /// Los de detras bajan un puesto.
    private func quitarGrupo(_ k: Int) {
        guard grupos.indices.contains(k) else { return }
        let g = UInt32(k + 1)
        condiciones.removeAll { $0.grupo == g }
        for i in condiciones.indices where condiciones[i].grupo > g { condiciones[i].grupo -= 1 }
        grupos.remove(at: k)
    }

    private func anadir(a grupo: UInt32 = 0) {
        guard let p = t.propiedades.first(where: { !$0.operadores.isEmpty }) else { return }
        condiciones.append(primera(de: p, grupo: grupo))
    }

    /// La condicion con la que empieza una propiedad.
    private func primera(de p: PropiedadMac, grupo: UInt32) -> CondicionMac {
        CondicionMac(prop: p.id, op: p.operadores.first?.nombre ?? "", valor: p.opciones.first?.id ?? "", grupo: grupo)
    }

    /// Un campo de la condicion `i` (que puede haberse quitado ya).
    private func campo(_ i: Int, _ ruta: WritableKeyPath<CondicionMac, String>) -> Binding<String> {
        Binding(get: { condiciones.indices.contains(i) ? condiciones[i][keyPath: ruta] : "" },
                set: { if condiciones.indices.contains(i) { condiciones[i][keyPath: ruta] = $0 } })
    }

    @ViewBuilder
    private func condicion(_ i: Int) -> some View {
        if condiciones.indices.contains(i) {
            let p = t.propiedades.first { $0.id == condiciones[i].prop }
            let clase = p?.operadores.first { $0.nombre == condiciones[i].op }?.clase ?? "otro"
            Picker(Lengua.t("col-ver-propiedades"), selection: Binding(get: { condiciones[i].prop }, set: { nueva in
                if let q = t.propiedades.first(where: { $0.id == nueva }) { condiciones[i] = primera(de: q, grupo: condiciones[i].grupo) }
            })) {
                ForEach(t.propiedades, id: \.id) { q in Text(q.nombre).tag(q.id) }
            }
            Picker(Lengua.t("col-condicion"), selection: campo(i, \.op)) {
                ForEach(p?.operadores ?? [], id: \.nombre) { o in
                    Text(Lengua.t("col-op-" + o.nombre.replacingOccurrences(of: "_", with: "-"))).tag(o.nombre)
                }
            }
            if clase == "texto" || clase == "numero" {
                TextField("…", text: campo(i, \.valor))
                    .keyboardType(clase == "numero" ? .numbersAndPunctuation : .default)
            } else if clase == "opcion" {
                Picker("", selection: campo(i, \.valor)) {
                    ForEach(p?.opciones ?? [], id: \.id) { o in Text(o.nombre).tag(o.id) }
                }
            }
            Button(Lengua.t("col-quitar"), role: .destructive) { condiciones.remove(at: i) }
        }
    }
}
