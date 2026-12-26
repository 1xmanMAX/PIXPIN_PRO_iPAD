// El aviso de un recordatorio (`notificaciones::de_recordatorio` de
// Windows): titulo «Recordatorio», lo que se apunto y los botones de su
// categoria (`CentroAvisos`): «Hecha» si es de una tarea, «+10 min» y
// «Abrir». Y las horas que se ofrecen al ponerlo (`recordatorios::atajos`).

import Foundation
import PixPinCore
import SwiftUI

enum AvisosRecordatorio {
    /// Lo que viaja en los datos del aviso (el `userInfo`).
    static let claveChat = "chat"
    static let claveId = "id"
    static let claveCuando = "cuando"
    static let claveLista = "lista"
    static let claveIndice = "indice"
    /// De una llamada: el chat de la tarea y si suena su grabacion.
    static let claveNombreChat = "nombreChat"
    static let claveConVoz = "conVoz"
    /// La fuerza con que pide atencion la tarjeta (1 a 4; sin ella, quieta).
    static let claveIntensidad = "intensidad"

    /// **Lo que falta** de un aviso previo (`tarea-aviso:<min>:<paso>:<total>:<id>`):
    /// «15 min», «2 h», «1 d». `nil` si no es un previo.
    static func falta(deId id: String) -> String? {
        guard id.hasPrefix("tarea-aviso:") else { return nil }
        let partes = id.dropFirst("tarea-aviso:".count).split(separator: ":", maxSplits: 3)
        guard let m = partes.first.flatMap({ Int($0) }) else { return nil }
        if m >= 1440, m % 1440 == 0 { return "\(m / 1440) \(Lengua.t("aviso-unidad-d"))" }
        if m >= 60, m % 60 == 0 { return "\(m / 60) \(Lengua.t("aviso-unidad-h"))" }
        return "\(m) \(Lengua.t("aviso-unidad-min"))"
    }

    /// El id de la notificacion de un recordatorio: unico entre chats. Es
    /// el mismo que usa el menu del mensaje al ponerlo, asi que el vigia
    /// cambia esa notificacion en vez de duplicarla.
    static func identificador(chat: String, id: String) -> String { "recuerdaEn:\(chat):\(id)" }

    /// El aviso de un recordatorio puesto (a su hora).
    static func aviso(de r: RecordatorioPuesto) -> Aviso {
        var datos = [claveChat: r.chat, claveId: r.id, claveCuando: String(milisegundos(r.cuando))]
        if let t = r.tarea {
            datos[claveLista] = t.lista
            datos[claveIndice] = String(t.indice)
        }
        // Las tarjetas de las tareas piden atencion (Windows ad70080e): los
        // previos con su fuerza, la de la hora con la del medio.
        if r.tarea != nil {
            datos[claveIntensidad] = String(r.intensidad > 0 ? r.intensidad : 2)
        }
        let titulo: String
        if let falta = falta(deId: r.id) {
            titulo = Lengua.t("aviso-en", ["cuanto": falta])
        } else if r.tarea != nil {
            titulo = Lengua.t("aviso-ahora")
        } else {
            titulo = "Recordatorio"
        }
        let texto = r.texto.trimmingCharacters(in: .whitespacesAndNewlines)
        if r.llamada {
            // Una llamada: con su timbre, y tocarla la abre contestada.
            datos[Llamada.claveNombre] = r.texto
            if r.tarea != nil {
                datos[claveNombreChat] = r.nombreChat
                if r.nivel == 4 { datos[claveConVoz] = "1" }
            }
            var a = Aviso(id: r.clave, categoria: .llamada, titulo: "Llamada entrante",
                          texto: Llamada.titulo(texto), cuando: r.cuando, datos: datos)
            a.sonido = TonoLlamada.nombre
            return a
        }
        return Aviso(id: r.clave, categoria: r.tarea == nil ? .recordatorio : .recordatorioTarea,
                     titulo: titulo, texto: texto.isEmpty ? "Recordatorio" : texto,
                     cuando: r.cuando, datos: datos)
    }

    /// La tarea de los datos de un aviso, si es de una.
    static func tarea(de datos: [String: String]) -> TareaRecordada? {
        guard let lista = datos[claveLista], let i = datos[claveIndice].flatMap(UInt32.init) else { return nil }
        return TareaRecordada(lista: lista, indice: i)
    }
}

/// Las horas que se ofrecen al poner un recordatorio (`recordatorios::atajos`
/// de Windows: las cuatro del movil y «dentro de 10 minutos»), en hora local.
enum AtajosDeHora {
    struct Atajo: Equatable {
        var titulo: String
        var cuando: Date
    }

    static func atajos(ahora: Date, calendario: Calendar = .current) -> [Atajo] {
        [
            Atajo(titulo: "Dentro de 10 minutos", cuando: ahora.addingTimeInterval(10 * 60)),
            Atajo(titulo: "Dentro de 1 hora", cuando: ahora.addingTimeInterval(60 * 60)),
            Atajo(titulo: "Dentro de 3 horas", cuando: ahora.addingTimeInterval(3 * 60 * 60)),
            Atajo(titulo: "Esta tarde (18:00)", cuando: aLas(18, dias: 0, ahora: ahora, calendario: calendario)),
            Atajo(titulo: "Mañana (9:00)", cuando: aLas(9, dias: 1, ahora: ahora, calendario: calendario)),
        ]
    }

    /// La proxima vez que el reloj marque `hora` en punto, `dias` despues de
    /// hoy. Si ya paso, la de manana: «esta tarde» pulsado a las ocho de la
    /// noche no puede ser una hora que ya fue (saltaria en el acto).
    static func aLas(_ hora: Int, dias: Int, ahora: Date, calendario: Calendar = .current) -> Date {
        let hoy = calendario.startOfDay(for: ahora)
        var cuando = calendario.date(byAdding: DateComponents(day: dias, hour: hora), to: hoy) ?? ahora
        if cuando <= ahora {
            cuando = calendario.date(byAdding: .day, value: 1, to: cuando) ?? cuando
        }
        return cuando
    }

    /// Para leerla: «18:00» si es de hoy y «21/09 09:00» si no
    /// (`cuando_legible`): la hora sola mentiria para manana.
    static func legible(_ cuando: Date, ahora: Date, calendario: Calendar = .current) -> String {
        let f = DateFormatter()
        f.calendar = calendario
        f.timeZone = calendario.timeZone
        f.locale = Locale(identifier: "es_ES")
        f.dateFormat = calendario.isDate(cuando, inSameDayAs: ahora) ? "HH:mm" : "dd/MM HH:mm"
        return f.string(from: cuando)
    }
}

/// **La campana de Tareas** (Windows a0d35a83, Android 46c5bec7): todo lo
/// que va a sonar junto (llamadas, mensajes y tareas con hora), del mas
/// proximo al mas lejano, con «Quitar el recordatorio». Lo lee de la agenda
/// del vigia al abrirse.
struct CampanaRecordatorios: View {
    @State private var todas: [RecordatorioPuesto] = Recordatorios.compartido.programadas()

    /// Las tareas con hora, en secciones (Windows 0.25.13, Programadas):
    /// Vencidas, Hoy, Mañana y cada dia.
    private var secciones: [(titulo: String, vencidas: Bool, filas: [RecordatorioPuesto])] {
        let tareas = todas.filter { $0.tarea != nil }
        let filas = tareas.map {
            FilaProgramada(horaLocal: CampanaRecordatorios.local($0.cuando), texto: $0.texto)
        }
        let ahora = CampanaRecordatorios.local(Date())
        return programadasEnSecciones(filas: filas, ahoraLocal: ahora).map { s in
            (CampanaRecordatorios.rotulo(s), s.grupo == "vencidas", s.filas.map { tareas[Int($0)] })
        }
    }

    /// Las notas de voz y los mensajes con aviso: lo que no es tarea.
    private var otros: [RecordatorioPuesto] {
        todas.filter { $0.tarea == nil && $0.cuando > Date() }.sorted { $0.cuando < $1.cuando }
    }

    /// Milisegundos locales, como los cuenta el nucleo.
    static func local(_ d: Date) -> Int64 {
        Int64((d.timeIntervalSince1970 + Double(TimeZone.current.secondsFromGMT(for: d))) * 1000)
    }

    /// «Vencidas», «Hoy», «Mañana» o «Martes 15 dic».
    static func rotulo(_ s: SeccionProgramada) -> String {
        switch s.grupo {
        case "vencidas": return Lengua.t("prog-vencidas")
        case "hoy": return Lengua.t("fecha-hoy")
        case "manana": return Lengua.t("fecha-manana")
        default:
            let t = Lengua.t("fecha-dia-mes", [
                "semana": Lengua.t("galeria-dia-\(s.semana)"),
                "numero": "\(s.diaDelMes)",
                "mes": Lengua.t("fecha-mes-\(s.mes)"),
            ])
            return t.prefix(1).uppercased() + t.dropFirst()
        }
    }

    var body: some View {
        let secciones = self.secciones
        let cuantas = secciones.reduce(0) { $0 + $1.filas.count }
        VStack(alignment: .leading, spacing: 8) {
            Text(Lengua.t("prog-titulo", ["n": cuantas])).font(.headline)
            if secciones.isEmpty && otros.isEmpty {
                Text(Lengua.t("prog-ninguna")).foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
            } else {
                ScrollView {
                    VStack(alignment: .leading, spacing: 6) {
                        ForEach(Array(secciones.enumerated()), id: \.offset) { _, s in
                            Text(s.titulo).font(.subheadline.bold())
                                .foregroundStyle(s.vencidas ? Color.red : Color.secondary)
                                .padding(.top, 4)
                            ForEach(s.filas, id: \.clave) { r in fila(r, vencida: s.vencidas) }
                        }
                        if !otros.isEmpty {
                            Text(Lengua.t("prog-otros")).font(.subheadline.bold())
                                .foregroundStyle(.secondary).padding(.top, 4)
                            ForEach(otros, id: \.clave) { r in fila(r, vencida: false) }
                        }
                    }
                }
            }
        }
        .padding(16)
        .frame(maxWidth: .infinity, alignment: .topLeading)
        .frame(minWidth: 320, idealWidth: 360)
    }

    private func fila(_ r: RecordatorioPuesto, vencida: Bool) -> some View {
        HStack(alignment: .top, spacing: 8) {
            let forma = r.tarea != nil ? ComoAvisa(nivel: r.nivel) : r.llamada ? .llamada : .notificacion
            Image(systemName: forma.icono).font(.system(size: 14, weight: .semibold)).foregroundStyle(.white)
                .frame(width: 32, height: 32)
                .background((vencida ? Color.red : forma.color).gradient, in: Circle())
            VStack(alignment: .leading, spacing: 2) {
                Text(r.texto).lineLimit(2)
                Text(vencida ? "Era " + AvisoElegido.momento(r.cuando) : AvisoElegido(cuando: r.cuando, forma: forma).frase())
                    .font(.caption).foregroundStyle(vencida ? Color.red : Color.secondary)
            }
            Spacer(minLength: 0)
            Button {
                Recordatorios.compartido.quitar(r)
                todas.removeAll { $0.clave == r.clave }
            } label: { Image(systemName: "bell.slash") }
                .buttonStyle(.borderless)
                .help(Lengua.t("prog-quitar-aviso"))
        }
    }
}
