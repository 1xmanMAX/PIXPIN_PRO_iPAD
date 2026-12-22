// PixPin para iPad y iPhone: una ventana con la barra lateral de secciones
// (lo que en Windows abre la bandeja) sobre el mismo nucleo y la misma
// sincronizacion que Windows, Mac y Android. Con Stage Manager se pueden
// abrir varias. En ancho compacto (el iPhone, Slide Over) la raiz cambia
// sola a pestanas abajo, como un movil (`Raiz/RaizIPhone.swift`).
//
// `-PixPinSeccion <seccion>` al arrancar abre esa seccion (las capturas de
// `herramientas/app.sh capturas`; lo lee `Navegacion.compartida`).

import AppIntents
import PixPinKit
import SwiftUI

@main
struct PixPinApp: App {
    /// Las acciones rapidas del icono (mantener pulsado PixPin en la pantalla de inicio).
    @UIApplicationDelegateAdaptor(DelegadoAppIPad.self) private var delegado
    @StateObject private var entorno = EntornoApp()
    /// La fase de TODA la app (todas las ventanas juntas): con Stage Manager
    /// una ventana puede irse al fondo mientras otra sigue delante, y la
    /// sincronizacion solo se para cuando se va la app entera.
    @Environment(\.scenePhase) private var fase

    init() {
        // Antes de crear el entorno: lo que cada zona pone en marcha al abrir.
        ArranqueOrganizar.apuntar()
        Tema.aplicarAlArrancar()
        SincroDeFondo.activar()
        LienzoDelIPad.activar()
        AsistenteDelIPad.activar()
        CompartirDelIPad.activar()
        DocumentosDelIPad.activar()
        // El buzon de la extension de Compartir y los datos de los widgets.
        SistemaDelIPad.activar()
    }

    var body: some Scene {
        WindowGroup {
            RaizIPad(entorno: entorno)
                .conVentanasDeVisor()
                // El idioma de la app (`Lengua`, los catorce de Windows): el
                // arabe de derecha a izquierda y las fechas en su lengua.
                .idiomaDeLaApp()
        }
        .onChange(of: fase, initial: true) { _, nueva in
            switch nueva {
            case .active:
                entorno.alActivarse()
                // Los nombres de los proyectos, para decirselos a Siri.
                AtajosDeLaApp.updateAppShortcutParameters()
            case .background: entorno.alIrseAlFondo()
            default: break
            }
        }
        .backgroundTask(.appRefresh(SincroDeFondo.identificador)) {
            await SincroDeFondo.alDespertar()
        }
        // Un visor en su propia ventana (Stage Manager).
        WindowGroup(id: VentanasDeVisor.grupo, for: PeticionVentana.self) { $peticion in
            VentanaDeVisor(peticion: peticion, entorno: entorno)
                .idiomaDeLaApp()
        }
    }
}

/// Las intenciones de PixPinKit: sin esto Siri, Atajos y Spotlight no las ven.
struct PaqueteDeLaApp: AppIntentsPackage {
    static var includedPackages: [any AppIntentsPackage.Type] { [IntencionesPixPin.self] }
}

/// Las frases de Siri y Spotlight (una sola por app, y en la app).
struct AtajosDeLaApp: AppShortcutsProvider {
    // Diez, el tope de Apple. «Sincronizar ahora» y «Nuevo lienzo» siguen en
    // la app Atajos, sin frase propia.
    static var appShortcuts: [AppShortcut] {
        AppShortcut(intent: NuevaTarea(),
                    phrases: ["Nueva tarea en \(.applicationName)", "Apuntar una tarea en \(.applicationName)",
                              "Añade una tarea a \(.applicationName)", "Crea una tarea en \(.applicationName)",
                              "Nueva tarea en \(\.$proyecto) de \(.applicationName)",
                              "Añade una tarea a \(\.$proyecto) en \(.applicationName)"],
                    shortTitle: "Nueva tarea", systemImageName: "checklist")
        AppShortcut(intent: MisTareas(),
                    phrases: ["Mis tareas de \(.applicationName)", "Qué tareas tengo en \(.applicationName)",
                              "Léeme las tareas de \(.applicationName)"],
                    shortTitle: "Mis tareas", systemImageName: "list.bullet.clipboard")
        AppShortcut(intent: CompletarTarea(),
                    phrases: ["Completar una tarea de \(.applicationName)", "Ya hice una tarea de \(.applicationName)"],
                    shortTitle: "Completar tarea", systemImageName: "checkmark.circle")
        AppShortcut(intent: NuevaNotaEnProyecto(),
                    phrases: ["Nueva nota en \(.applicationName)", "Apuntar una nota en \(.applicationName)",
                              "Nueva nota en \(\.$proyecto) de \(.applicationName)",
                              "Escribe una nota en \(\.$proyecto) de \(.applicationName)"],
                    shortTitle: "Nueva nota", systemImageName: "square.and.pencil")
        AppShortcut(intent: NuevoProyecto(),
                    phrases: ["Nuevo proyecto en \(.applicationName)", "Crea un proyecto en \(.applicationName)"],
                    shortTitle: "Nuevo proyecto", systemImageName: "folder.badge.plus")
        AppShortcut(intent: AbrirProyecto(),
                    phrases: ["Abrir un proyecto de \(.applicationName)", "Abre \(\.$proyecto) en \(.applicationName)"],
                    shortTitle: "Abrir proyecto", systemImageName: "folder")
        AppShortcut(intent: BuscarEnPixPin(), phrases: ["Buscar en \(.applicationName)", "Busca algo en \(.applicationName)"],
                    shortTitle: "Buscar", systemImageName: "magnifyingglass")
        AppShortcut(intent: PreguntarAlAsistente(),
                    phrases: ["Preguntar al asistente de \(.applicationName)", "Pregunta a \(.applicationName)"],
                    shortTitle: "Preguntar al asistente", systemImageName: "sparkles")
        AppShortcut(intent: GrabarNotaDeVoz(),
                    phrases: ["Grabar una nota de voz en \(.applicationName)", "Graba con \(.applicationName)"],
                    shortTitle: "Nota de voz", systemImageName: "mic")
        AppShortcut(intent: CapturarConPixPin(),
                    phrases: ["Capturar con \(.applicationName)", "Hacer una captura con \(.applicationName)",
                              "Escanear con \(.applicationName)"],
                    shortTitle: "Capturar", systemImageName: "camera.viewfinder")
    }
}
