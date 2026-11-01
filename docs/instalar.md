# Cómo instalar PinDesk en un iPhone o iPad para probarlo

PinDesk (antes PixPin) es una sola app para iPhone y iPad (iOS/iPadOS 18 o más nuevo).
Hay cuatro formas de probarla, de la más fácil a la más completa.

| Forma | Necesitas | Cuenta de Apple de pago | Dura |
|---|---|---|---|
| 1. Simulador en un Mac | Mac con Apple Silicon (M1 o más nuevo) y Xcode | No | Siempre |
| 2. En tu iPhone/iPad, desde Windows o Mac, con Sideloadly | Cable USB y un Apple ID normal | No | 7 días (luego se vuelve a instalar) |
| 3. En tu iPhone/iPad con Xcode | Mac, Xcode, cable y un Apple ID normal | No | 7 días |
| 4. TestFlight | Apple Developer Program | Sí (99 USD/año) | 90 días, sin cable |

## Dónde están los ficheros de la app

Cada vez que se sube código, GitHub compila la app sola:

1. Entra en el repositorio **PIXPIN_PRO_iPAD** en GitHub → pestaña **Actions**.
2. Pulsa el flujo **iPad** y abre la ejecución más reciente con ✅ verde de la
   rama `claude/vibrant-gates-0lx4dc`.
3. Abajo, en **Artifacts**, descarga:
   - **PinDesk-sin-firmar** → el `.ipa` para un iPhone o iPad de verdad (formas 2 y 3).
   - **PinDesk-simulador** → la app para el simulador del Mac (forma 1).
   - **PinDesk-capturas** → fotos de cada pantalla en un iPhone y en un iPad,
     para ver cómo queda sin instalar nada.

GitHub los da dentro de un `.zip`: descomprímelo primero.

## 1. En el simulador de un Mac (sin cuenta de Apple)

1. Instala **Xcode** desde la App Store del Mac y ábrelo una vez (acepta
   instalar los componentes, incluido el simulador de iOS).
2. Descarga **PinDesk-simulador** y descomprímelo: sale `PixPin.app` (por dentro se sigue llamando así; en la pantalla de inicio pone PinDesk).
3. En Xcode: menú **Xcode → Open Developer Tool → Simulator**. En el
   simulador: **File → Open Simulator** → elige un iPhone (p. ej. iPhone 16)
   o un iPad.
4. Arrastra `PixPin.app` encima de la ventana del simulador. Aparece el
   icono de PinDesk: tócalo.

   (O en el Terminal: `xcrun simctl install booted ~/Downloads/PixPin.app`.)

El simulador solo funciona en Macs con Apple Silicon: el núcleo de la app se
compila para arm64.

## 2. En tu iPhone o iPad con Sideloadly (sirve desde Windows)

No hace falta Mac ni cuenta de pago; vale un Apple ID normal y gratuito.

1. En el iPhone/iPad: **Ajustes → Privacidad y seguridad → Modo de
   desarrollador** → actívalo y reinicia. (Si no aparece, aparecerá después
   del primer intento de instalar.)
2. En el ordenador:
   - **Windows:** instala **iTunes** y **iCloud** descargados de la web de
     Apple (no los de la Microsoft Store), y luego **Sideloadly**
     (sideloadly.io).
   - **Mac:** instala **Sideloadly** (sideloadly.io).
3. Conecta el iPhone/iPad con el cable y, en el aparato, pulsa **Confiar**.
4. Descarga **PinDesk-sin-firmar** y descomprímelo: sale `PinDesk-sin-firmar.ipa`.
5. Abre Sideloadly, arrastra el `.ipa` a la ventana, escribe tu Apple ID y
   pulsa **Start**. Te pedirá la contraseña y, si la tienes, el código de
   verificación en dos pasos.
6. En el aparato: **Ajustes → General → VPN y gestión de dispositivos** →
   toca tu Apple ID → **Confiar**.
7. Abre PinDesk.

Con un Apple ID gratuito la app caduca a los **7 días**: vuelve a hacer el
paso 5 (los datos se conservan). Puede que las extensiones (Compartir,
widgets, Safari) no funcionen así; la app sí.

## 3. En tu iPhone o iPad con Xcode (Mac)

Además de Xcode necesitas Rust y XcodeGen para compilar la app tú mismo:

```sh
# Una sola vez
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh   # Rust
brew install xcodegen                                             # XcodeGen (Homebrew)

# Descargar el código
git clone https://github.com/1xmanMAX/PIXPIN_PRO_iPAD.git
cd PIXPIN_PRO_iPAD
git checkout claude/vibrant-gates-0lx4dc

# Compilar el núcleo (tarda unos minutos la primera vez) y crear el proyecto
apple/herramientas/xcframework.sh
cd apple/xcode && xcodegen generate && open PixPin.xcodeproj
```

En Xcode:

1. **Xcode → Settings → Accounts** → **+** → añade tu Apple ID.
2. En la lista de la izquierda, pulsa el proyecto **PixPin** → objetivo
   **AppPixPin** → pestaña **Signing & Capabilities** → **Team**: elige tu
   nombre **(Personal Team)**. Haz lo mismo en **CompartirPixPin**,
   **WidgetsPixPin** y **NavegadorPixPin**.
3. Si sale un error de que el identificador ya existe, cambia el **Bundle
   Identifier** añadiendo algo tuyo al final (p. ej.
   `io.github.1xmanmax.pixpin.max`). Las extensiones deben empezar igual
   (`…pixpin.max.compartir`, etc.).
4. Si Xcode no puede firmar alguna extensión con la cuenta gratuita, quítala
   para probar: objetivo **AppPixPin** → **Build Phases** → **Embed
   Foundation Extensions** → selecciónala → **−**.
5. Conecta el iPhone/iPad por cable, elígelo arriba en la barra de Xcode (al
   lado de «AppPixPin») y pulsa **▶**.
6. La primera vez, en el aparato: activa el **Modo de desarrollador**
   (Ajustes → Privacidad y seguridad) y confía en tu Apple ID (Ajustes →
   General → VPN y gestión de dispositivos).

Cada vez que ejecutes `xcodegen generate` hay que volver a elegir el
**Team** del paso 2.

## 4. TestFlight (cuando tengas la cuenta de pago)

Con el Apple Developer Program (99 USD/año) se sube la app a App Store
Connect y se instala con la app **TestFlight**, sin cable, en tus aparatos y
en los de quien invites. Cada versión dura 90 días. Cuando tengas la cuenta,
se puede preparar la CI para que suba cada versión sola.

## Vincular con Windows, Mac y Android

Una vez instalada: en PinDesk ve a **Aparatos** y vincúlalo como los demás
aparatos. iOS solo sincroniza mientras la app está abierta (o un rato en
segundo plano): tenla abierta mientras sincroniza.
