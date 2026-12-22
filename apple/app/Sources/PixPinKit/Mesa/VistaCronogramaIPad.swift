// **La vista Cronograma de la Mesa** (Windows 213187e4, a441f701, Mac
// 3f6de13f): a la izquierda las tareas (con sus grupos), a la derecha la
// linea de tiempo con sus marcas, la linea de hoy, una barra por tarea (un
// rombo si es un hito; en rojo si empieza antes de que acabe aquello de lo
// que depende) y las flechas de las dependencias. La escala se elige en la
// esquina de la cabecera; el «Fin» y el «Depende de», en el menu «Ver»
// (`OpcionesDeCronograma`). Tocar el nombre corrige el titulo; tocar la
// barra, sus fechas (`HojaDeFechas`, Windows 038643c0, Mac 7463b7c0). Todo lo calcula `MesaMac.cronograma`.

import PixPinCore
import SwiftUI

struct VistaCronogramaIPad: View {
    let c: CronogramaMac
    let t: TablaMac
    @ObservedObject var m: ModeloMesa
    let corregir: (_ fila: String) -> Void
    @Environment(\.horizontalSizeClass) private var clase
    /// La tarea cuyas fechas se estan cambiando.
    @State private var elegida: TareaElegida?

    private let alto: CGFloat = 38
    private let altoCabecera: CGFloat = 40
    private var anchoNombres: CGFloat { clase == .compact ? 122 : 210 }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if c.incumplidas > 0 {
                Label(Lengua.t("col-crono-incumplidas", ["d1": Int(c.incumplidas)]), systemImage: "exclamationmark.triangle")
                    .font(.system(size: 13))
                    .foregroundStyle(.red)
                    .padding(.horizontal, 16)
                    .padding(.vertical, 6)
            }
            ScrollView(.vertical) {
                HStack(alignment: .top, spacing: 0) {
                    nombres.frame(width: anchoNombres)
                    Paleta.v2.linea.frame(width: 1)
                    ScrollViewReader { lector in
                        ScrollView(.horizontal) { linea }
                            .onAppear { lector.scrollTo("hoy", anchor: .center) }
                            .onChange(of: c.escala) { _, _ in lector.scrollTo("hoy", anchor: .center) }
                    }
                }
            }
        }
        .frame(maxHeight: .infinity, alignment: .top)
        .sheet(item: $elegida) { x in HojaDeFechas(tarea: x, m: m) }
    }

    private func fechar(_ r: RenglonMac) {
        guard !t.soloLectura, let f = m.fechasDeTarea(r.fila) else { return }
        elegida = TareaElegida(id: r.fila, titulo: r.texto, inicio: .delOrdinal(f.inicio), fin: f.fin.map { .delOrdinal($0) })
    }

    /// La escala, en la esquina que queda sobre los nombres.
    private var escala: some View {
        Menu {
            ForEach(["dia", "semana", "mes", "trimestre"], id: \.self) { e in
                Button { m.ponerCronograma(escala: e) } label: {
                    if c.escala == e {
                        Label(Lengua.t("col-crono-" + e), systemImage: "checkmark")
                    } else {
                        Text(Lengua.t("col-crono-" + e))
                    }
                }
            }
        } label: {
            HStack(spacing: 4) {
                Text(Lengua.t("col-crono-" + c.escala))
                Image(systemName: "chevron.up.chevron.down").font(.system(size: 10))
            }
            .font(.system(size: 13, weight: .medium))
            .foregroundStyle(Paleta.v2.texto)
            .padding(.leading, 16)
            .frame(maxWidth: .infinity, minHeight: altoCabecera, alignment: .leading)
            .contentShape(Rectangle())
        }
        .disabled(t.soloLectura)
    }

    private var nombres: some View {
        VStack(alignment: .leading, spacing: 0) {
            escala.frame(height: altoCabecera)
            ForEach(Array(c.renglones.enumerated()), id: \.offset) { _, r in
                HStack(spacing: 6) {
                    if r.carril {
                        Text(r.texto).font(.system(size: 13, weight: .semibold)).foregroundStyle(Paleta.v2.texto).lineLimit(1)
                        Text("\(r.n)").font(.system(size: 12)).foregroundStyle(Paleta.v2.gris)
                    } else {
                        Text(r.texto.isEmpty ? Lengua.t("col-fmt-sin-titulo") : r.texto)
                            .font(.system(size: 13))
                            .foregroundStyle(r.texto.isEmpty ? Paleta.v2.gris : Paleta.v2.texto)
                            .lineLimit(2)
                            .minimumScaleFactor(0.85)
                    }
                    Spacer(minLength: 0)
                }
                .padding(.leading, 16)
                .padding(.trailing, 4)
                .frame(height: alto)
                .background(r.carril ? Paleta.v2.caja : Color.clear)
                .contentShape(Rectangle())
                .onTapGesture { tocar(r) }
                .accessibilityAddTraits(r.carril ? .isHeader : .isButton)
            }
        }
    }

    private func tocar(_ r: RenglonMac) {
        if !r.carril, !t.soloLectura { corregir(r.fila) }
    }

    private func x(_ dias: Double) -> CGFloat { CGFloat(dias - Double(c.desde)) * CGFloat(c.pxPorDia) }

    private func y(_ i: Int) -> CGFloat { altoCabecera + CGFloat(i) * alto }

    private var linea: some View {
        let ancho = max(CGFloat(c.hasta - c.desde + 1) * CGFloat(c.pxPorDia), 1)
        let total = y(c.renglones.count)
        let hoy = x(Double(c.hoy) + 0.5)
        return ZStack(alignment: .topLeading) {
            ForEach(c.marcas, id: \.ordinal) { d in
                let mx = x(Double(d.ordinal))
                Paleta.v2.linea.frame(width: 1, height: total).offset(x: mx)
                Text(etiqueta(d)).font(.system(size: 11)).foregroundStyle(Paleta.v2.gris).fixedSize().offset(x: mx + 4, y: 13)
            }
            ForEach(Array(c.renglones.enumerated()), id: \.offset) { i, r in
                if r.carril { Paleta.v2.caja.frame(width: ancho, height: alto).offset(y: y(i)) }
            }
            if hoy >= 0, hoy <= ancho {
                Color.red.opacity(0.7).frame(width: 2, height: total).offset(x: hoy - 1)
            }
            // `offset` no mueve el sitio al que se desplaza: este hueco si.
            HStack(spacing: 0) {
                Color.clear.frame(width: min(max(hoy, 0), ancho - 1), height: 1)
                Color.clear.frame(width: 1, height: 1).id("hoy")
            }
            flechas.stroke(Paleta.v2.gris.opacity(0.7), lineWidth: 1)
            ForEach(Array(c.renglones.enumerated()), id: \.offset) { i, r in
                if !r.carril, let ini = r.inicio { tarea(r, ini, y: y(i)) }
            }
        }
        .frame(width: ancho, height: total, alignment: .topLeading)
    }

    /// Del final de cada predecesora al principio de la que depende de ella.
    private var flechas: Path {
        var sitio: [String: Int] = [:]
        for (i, r) in c.renglones.enumerated() where !r.carril { sitio[r.fila] = i }
        var p = Path()
        for (i, r) in c.renglones.enumerated() where !r.carril {
            guard let ini = r.inicio else { continue }
            for pre in r.predecesoras {
                guard let j = sitio[pre] else { continue }
                let otra = c.renglones[j]
                guard let fin = otra.hito ? otra.inicio : otra.fin else { continue }
                let a = CGPoint(x: x(fin), y: y(j) + alto / 2)
                let b = CGPoint(x: x(ini), y: y(i) + alto / 2)
                p.move(to: a)
                p.addLine(to: CGPoint(x: a.x + 6, y: a.y))
                p.addLine(to: CGPoint(x: a.x + 6, y: b.y))
                p.addLine(to: b)
                p.move(to: CGPoint(x: b.x - 4, y: b.y - 3))
                p.addLine(to: b)
                p.addLine(to: CGPoint(x: b.x - 4, y: b.y + 3))
            }
        }
        return p
    }

    /// Su barra o su rombo; el nombre ya esta a la izquierda.
    @ViewBuilder
    private func tarea(_ r: RenglonMac, _ ini: Double, y: CGFloat) -> some View {
        let tinta = r.incumplida ? Color.red : (r.color.map { ModeloMesa.color($0) } ?? Paleta.v2.acento)
        if r.hito {
            Rectangle().fill(tinta)
                .frame(width: 12, height: 12)
                .rotationEffect(.degrees(45))
                .contentShape(Rectangle())
                .onTapGesture { fechar(r) }
                .offset(x: x(ini) - 6, y: y + alto / 2 - 6)
                .accessibilityHidden(true)
        } else {
            RoundedRectangle(cornerRadius: 5).fill(tinta.opacity(0.4))
                .overlay { RoundedRectangle(cornerRadius: 5).strokeBorder(tinta, lineWidth: 1) }
                .frame(width: max(x(r.fin ?? ini + 1) - x(ini), 5), height: alto - 16)
                .contentShape(Rectangle())
                .onTapGesture { fechar(r) }
                .offset(x: x(ini), y: y + 8)
                .accessibilityHidden(true)
        }
    }

    private func etiqueta(_ d: DiaMac) -> String {
        guard let f = d.enCalendario else { return "\(d.numero)" }
        switch c.escala {
        case "dia", "semana": return f.formatted(.dateTime.day().month(.abbreviated))
        case "mes": return f.formatted(.dateTime.month(.abbreviated).year(.twoDigits))
        default: return f.formatted(.dateTime.quarter().year())
        }
    }
}

/// El «Fin» y el «Depende de» del cronograma, dentro del menu «Ver».
struct OpcionesDeCronograma: View {
    let c: CronogramaMac
    @ObservedObject var m: ModeloMesa

    var body: some View {
        menu("col-crono-fin-de", "arrow.right.to.line", c.fechas, c.fin) {
            m.ponerCronograma(fin: $0, quitarFin: $0 == nil)
        }
        if !c.relaciones.isEmpty {
            menu("col-crono-depende-de", "arrow.triangle.branch", c.relaciones, c.dependencias) {
                m.ponerCronograma(dependencias: $0, quitarDependencias: $0 == nil)
            }
        }
    }

    private func menu(_ clave: String, _ simbolo: String, _ hay: [OpcionMac], _ puesta: String?,
                      _ poner: @escaping (String?) -> Void) -> some View {
        Menu {
            opcion(Lengua.t("col-crono-ninguna"), puesta == nil) { poner(nil) }
            ForEach(hay, id: \.id) { p in
                opcion(p.nombre, puesta == p.id) { poner(p.id) }
            }
        } label: {
            Label(Lengua.t(clave, ["d1": hay.first { $0.id == puesta }?.nombre ?? Lengua.t("col-crono-ninguna")]),
                  systemImage: simbolo)
        }
    }

    @ViewBuilder
    private func opcion(_ rotulo: String, _ puesta: Bool, _ hacer: @escaping () -> Void) -> some View {
        Button(action: hacer) {
            if puesta { Label(rotulo, systemImage: "checkmark") } else { Text(rotulo) }
        }
    }
}

private struct TareaElegida: Identifiable {
    let id: String
    let titulo: String
    let inicio: Date
    let fin: Date?
}

private extension Date {
    private static var civil: Calendar {
        var c = Calendar(identifier: .gregorian)
        c.timeZone = .gmt
        return c
    }

    /// El ordinal es el dia civil: a mediodia de aqui, para que el selector
    /// ensene ese mismo dia.
    static func delOrdinal(_ o: Int64) -> Date {
        let d = Date(timeIntervalSince1970: TimeInterval(o) * 86_400)
        var k = civil.dateComponents([.year, .month, .day], from: d)
        k.hour = 12
        return Calendar(identifier: .gregorian).date(from: k) ?? d
    }

    var ordinal: Int64 {
        let k = Calendar(identifier: .gregorian).dateComponents([.year, .month, .day], from: self)
        return Int64(((Self.civil.date(from: k) ?? self).timeIntervalSince1970 / 86_400).rounded(.down))
    }
}

/// **Las fechas de una tarea**: el inicio y el fin, o «Hito (sin fin)». Se
/// escriben en un solo paso de deshacer.
private struct HojaDeFechas: View {
    let tarea: TareaElegida
    let m: ModeloMesa
    @State private var inicio: Date
    @State private var fin: Date?
    /// Un fin en una fecha que no lo admite, sin la propiedad «Fin» puesta.
    @State private var fallo = false
    @Environment(\.dismiss) private var cerrar

    init(tarea: TareaElegida, m: ModeloMesa) {
        self.tarea = tarea
        self.m = m
        _inicio = State(initialValue: tarea.inicio)
        _fin = State(initialValue: tarea.fin)
    }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    DatePicker(Lengua.t("col-crono-inicio"), selection: Binding(get: { inicio }, set: {
                        inicio = $0
                        if let f = fin, f < $0 { fin = $0 }
                    }), displayedComponents: .date)
                    if let f = fin {
                        DatePicker(Lengua.t("col-crono-fin"), selection: Binding(get: { f }, set: { fin = $0 }),
                                   in: inicio..., displayedComponents: .date)
                    }
                    Toggle(Lengua.t("col-crono-sin-fin"), isOn: Binding(
                        get: { fin == nil },
                        set: { fin = $0 ? nil : Calendar.current.date(byAdding: .day, value: 7, to: inicio) }))
                } footer: {
                    if fallo {
                        Text("Esta fecha no admite un final. Elige antes la propiedad «Fin» en el menú de la vista.")
                            .foregroundStyle(.red)
                    }
                }
            }
            .navigationTitle(tarea.titulo.isEmpty ? Lengua.t("col-fmt-sin-titulo") : tarea.titulo)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(Lengua.t("col-win-cancelar")) { cerrar() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(Lengua.t("col-aplicar")) {
                        if m.ponerFechasDeTarea(tarea.id, inicio: inicio.ordinal, fin: fin?.ordinal) {
                            cerrar()
                        } else {
                            fallo = true
                        }
                    }
                }
            }
        }
        .presentationDetents([.medium])
    }
}

extension ModeloMesa {
    func fechasDeTarea(_ fila: String) -> FechasDeTareaMac? {
        elegida.flatMap { mesa.fechasDeTarea(id: $0, fila: fila) }
    }

    func ponerFechasDeTarea(_ fila: String, inicio: Int64, fin: Int64?) -> Bool {
        var hecho = false
        cambiar {
            hecho = mesa.ponerFechasDeTarea(id: $0, fila: fila, inicio: inicio, fin: fin)
            return hecho
        }
        return hecho
    }

    /// El Cronograma de la coleccion abierta (con lo buscado).
    var cronograma: CronogramaMac? {
        elegida.flatMap { mesa.cronograma(id: $0, locale: Lengua.catalogo.etiqueta(), desfaseMin: Self.desfase) }
    }

    func ponerCronograma(escala: String? = nil, fin: String? = nil, quitarFin: Bool = false,
                         dependencias: String? = nil, quitarDependencias: Bool = false) {
        cambiar {
            mesa.ponerCronograma(id: $0, escala: escala, fin: fin, quitarFin: quitarFin,
                                 dependencias: dependencias, quitarDependencias: quitarDependencias)
        }
    }
}
