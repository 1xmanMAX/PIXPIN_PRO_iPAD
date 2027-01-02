#!/usr/bin/env bash
# Compila PixPin para iPad con el proyecto de Xcode (XcodeGen, `xcode/project.yml`).
#
#     herramientas/app.sh simulador   # la app para el simulador -> dist/PinDesk-simulador.zip
#     herramientas/app.sh pruebas     # las pruebas en el simulador de un iPad
#     herramientas/app.sh capturas    # fotos de cada seccion en iPhone y iPad, y de cada
#                                     # formato abierto en el iPhone -> dist/capturas
#     FOTOS="terreno.xyz:nube" herramientas/app.sh fotos   # solo esas, en iPhone y iPad
#     herramientas/app.sh arranque    # la version final (Release) se abre en el simulador
#                                     # sin nada de la carpeta de compilar, como en un iPhone
#     PINDESK_VERSION=tienda herramientas/app.sh archivo   # tras `ipa`: dist/PinDesk.xcarchive
#     herramientas/app.sh subir       # lo firma con tu cuenta y lo sube a App Store Connect
#     herramientas/app.sh ipa         # la app para el iPad, sin firmar -> dist/PinDesk-sin-firmar.ipa
#
# Antes: `herramientas/xcframework.sh` (el nucleo de Rust) y `xcodegen generate`
# en `xcode/` (lo hace este script si falta el proyecto).
set -euo pipefail

APPLE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$APPLE"
DIST="$APPLE/dist"
DERIVADOS="$APPLE/target/xcode"
mkdir -p "$DIST"

# **La general o la de la App Store** (docs/ramas.md): el mismo codigo con
# otro identificador, su numero de version y el cobro encendido. Lo que sale
# lleva «AppStore» en el nombre, para no confundirlas.
version=()
if [[ "${PINDESK_VERSION:-general}" == tienda ]]; then
    ID="io.github.1xmanmax.pindesk"
    DE="-AppStore"
    version=(PINDESK_COBRO=YES "MARKETING_VERSION=${PINDESK_NUMERO:-1.0.0}")
    # Cada subida lleva un numero que Apple no haya visto (`90.7`).
    [[ -z "${PINDESK_COMPILACION:-}" ]] || version+=("CURRENT_PROJECT_VERSION=$PINDESK_COMPILACION")
    echo "==> Version de la App Store ($ID)"
else
    ID="io.github.1xmanmax.pixpin"
    DE=""
fi
version+=("PINDESK_ID=$ID")
[[ -z "${PINDESK_CLAVE_ESRI:-}" ]] || version+=("PINDESK_CLAVE_ESRI=$PINDESK_CLAVE_ESRI")
[[ "${PINDESK_NUBE_APPLE:-}" != YES || -z "$DE" ]] || version+=("PINDESK_NUBE_APPLE=YES")
[[ "${PINDESK_ICLOUD:-}" != YES || -z "$DE" ]] || version+=("PINDESK_ICLOUD=YES")

if [[ ! -d xcode/PixPin.xcodeproj ]]; then
    (cd xcode && xcodegen generate)
fi

# Un simulador que exista en esta maquina (el primero que haya) cuyo nombre
# empiece por $1 ("iPad" por defecto, o "iPhone").
simulador() {
    xcrun simctl list devices available -j | python3 -c '
import json, sys
tipo = sys.argv[1]
d = json.load(sys.stdin)["devices"]
for runtime, lista in sorted(d.items(), reverse=True):
    if "iOS" not in runtime:
        continue
    for x in lista:
        if x["name"].startswith(tipo):
            print(x["udid"]); sys.exit(0)
sys.exit(1)' "${1:-iPad}"
}

# Corre xcodebuild con todo al registro y, si falla, ensena los errores.
correr() {
    local registro="$1"; shift
    if ! xcodebuild "$@" > "$registro" 2>&1; then
        grep -E "error:|Test Case.*failed|XCTAssert|fatal" "$registro" | sort -u | head -1500 || true
        tail -40 "$registro"
        echo "==> Fallo (registro entero: $registro)" >&2
        return 1
    fi
    grep -E "Executed|\*\* (BUILD|TEST)" "$registro" | tail -5 || true
}

# **La app lleva dentro todo lo que carga**: cada biblioteca `@rpath` de la
# app, sus extensiones y sus frameworks tiene que estar en `Frameworks/`. Si
# falta una, iOS cierra la app nada mas abrirla (paso con `PixPinCore`).
# $1: la app; $2: los productos de donde salio (de ahi se copia si Xcode no
# la metio).
completa() {
    local app="$1" productos="$2" falta=0 binario marco origen
    if [[ ! -d "$app/Frameworks/PixPinCore.framework" ]]; then
        origen="$(find "$productos" -maxdepth 2 -type d -name PixPinCore.framework -not -path "$app/*" | head -1)"
        [[ -n "$origen" ]] || { echo "No encuentro PixPinCore.framework en $productos" >&2; return 1; }
        echo "==> Xcode no metio PixPinCore.framework: se copia de $origen"
        mkdir -p "$app/Frameworks"
        cp -R "$origen" "$app/Frameworks/"
    fi
    while IFS= read -r binario; do
        file -b "$binario" | grep -q "Mach-O" || continue
        while IFS= read -r marco; do
            if [[ ! -e "$app/Frameworks/${marco#@rpath/}" && ! -e "$app/${marco#@rpath/}" ]]; then
                echo "FALTA DENTRO DE LA APP: $marco (lo carga ${binario#"$app/"})" >&2
                falta=1
            fi
        done < <(otool -L "$binario" | awk '/^[[:space:]]*@rpath/ && !/weak/ {print $1}')
    done < <(find "$app" -type f -perm -u+x)
    [[ "$falta" == 0 ]] || return 1
    echo "==> La app lleva dentro todo lo que carga:"; ls "$app/Frameworks"
}

# **Pide sus permisos**: compilada sin firmar, la app no lleva dentro que
# necesita el App Group, y Sideloadly/AltStore no se lo ponen (Compartir y los
# widgets no hablan con la app). Se firma «de nadie» (ad hoc) solo para que
# los lleve escritos; quien la instala la firma encima con su Apple ID.
pide_permisos() {
    local app="$1" p nombre limpio
    limpio="$(mktemp -d)"
    for p in "$app/Frameworks/"*; do codesign --force --sign - "$p"; done
    for p in "$app/PlugIns/"*.appex "$app"; do
        nombre="$(basename "$p")"
        case "$nombre" in
            PixPin.app) nombre=App ;;
            *) nombre="${nombre%PixPin.appex}" ;;
        esac
        # Sin los comentarios del XML, que codesign no siempre acepta.
        plutil -convert xml1 -o "$limpio/$nombre.plist" "xcode/Soporte/$nombre.entitlements"
        # Aqui no hay un Xcode que ponga los valores del proyecto.
        sed -i '' "s/\$(PINDESK_ID)/$ID/g" "$limpio/$nombre.plist"
        # **Lo que solo da la cuenta de pago** (no se puede firmar con un Apple
        # ID gratis, asi que la general no lo lleva): avisos urgentes aunque
        # haya un modo de concentracion, mas memoria para planos y modelos
        # grandes y, cuando Apple lo de, su IA en servidor.
        if [[ -n "$DE" && "$nombre" == App ]]; then
            extra=(com.apple.developer.usernotifications.time-sensitive
                   com.apple.developer.group-session
                   com.apple.developer.kernel.increased-memory-limit
                   com.apple.developer.kernel.extended-virtual-addressing)
            [[ "${PINDESK_NUBE_APPLE:-}" != YES ]] || extra+=(com.apple.developer.private-cloud-compute)
            for e in "${extra[@]}"; do
                /usr/libexec/PlistBuddy -c "Add :$e bool true" "$limpio/$nombre.plist"
            done
            # iCloud (y sus avisos silenciosos) necesita su contenedor creado.
            if [[ "${PINDESK_ICLOUD:-}" == YES ]]; then
                i=com.apple.developer.icloud
                /usr/libexec/PlistBuddy \
                    -c "Add :$i-container-identifiers array" -c "Add :$i-container-identifiers:0 string iCloud.$ID" \
                    -c "Add :$i-services array" -c "Add :$i-services:0 string CloudKit" \
                    -c "Add :$i-container-environment string Production" \
                    -c "Add :aps-environment string production" "$limpio/$nombre.plist"
                # Y las invitaciones a un chat compartido abren la app.
                /usr/libexec/PlistBuddy -c "Add :UIBackgroundModes:0 string remote-notification" \
                    -c "Add :CKSharingSupported bool true" "$app/Info.plist"
            fi
        fi
        codesign --force --sign - --entitlements "$limpio/$nombre.plist" --generate-entitlement-der "$p"
        codesign -d --entitlements - --xml "$p" 2>/dev/null | grep -q "group.$ID" \
            || { echo "$p no pide el App Group" >&2; return 1; }
    done
    codesign --verify --deep --strict "$app"
    rm -rf "$limpio"
    echo "==> La app y sus extensiones piden el App Group"
}

# Que Xcode siga compilando los demas ficheros tras un error.
defaults write com.apple.dt.Xcode IDEBuildingContinueBuildingAfterErrors -bool YES 2>/dev/null || true

comun=(-project xcode/PixPin.xcodeproj -scheme AppPixPin -derivedDataPath "$DERIVADOS"
       CODE_SIGNING_ALLOWED=NO COMPILER_INDEX_STORE_ENABLE=NO "${version[@]}")

case "${1:-simulador}" in
simulador)
    # Fichero a fichero y sin pararse al primer error: asi una pasada de la
    # CI ensena todos los errores, no solo los primeros.
    correr "$DIST/simulador.log" build "${comun[@]}" -configuration Debug -sdk iphonesimulator \
        -destination "generic/platform=iOS Simulator" \
        SWIFT_COMPILATION_MODE=singlefile ARCHS=arm64 ONLY_ACTIVE_ARCH=YES
    app="$DERIVADOS/Build/Products/Debug-iphonesimulator/PixPin.app"
    (cd "$(dirname "$app")" && rm -f "$DIST/PinDesk$DE-simulador.zip" && zip -qry "$DIST/PinDesk$DE-simulador.zip" PixPin.app)
    echo "==> $DIST/PinDesk$DE-simulador.zip"
    ;;
pruebas)
    udid="$(simulador)"
    echo "==> Simulador: $udid"
    # Sin quitar codigo muerto: las pruebas usan del nucleo cosas que la app no.
    correr "$DIST/pruebas.log" test "${comun[@]}" -configuration Debug -destination "id=$udid" \
        ARCHS=arm64 ONLY_ACTIVE_ARCH=YES DEAD_CODE_STRIPPING=NO
    ;;
guia)
    # Lo que solo sale con un gesto o con datos, para la guia de las funciones
    # (`-PixPinGuia`, `Raiz/ParaLaGuia.swift`) -> dist/guia
    app="$DERIVADOS/Build/Products/Debug-iphonesimulator/PixPin.app"
    mkdir -p "$DIST/guia"
    udid="$(simulador iPhone)"
    xcrun simctl boot "$udid" 2>/dev/null || true
    xcrun simctl bootstatus "$udid" -b >/dev/null
    xcrun simctl install "$udid" "$app"
    xcrun simctl ui "$udid" appearance light || true
    datos="$(xcrun simctl get_app_container "$udid" $ID data)"
    mkdir -p "$datos/Documents"
    cp "$APPLE/app/Tests/PixPinKitTests/Muestras/"* "$datos/Documents/"
    foto() { # nombre, segundos y los argumentos
        local nombre="$1" espera="$2"; shift 2
        xcrun simctl terminate "$udid" $ID 2>/dev/null || true
        xcrun simctl launch "$udid" $ID "$@" -AppleLanguages "(es)" -AppleLocale es_ES >/dev/null || true
        sleep "$espera"
        xcrun simctl io "$udid" screenshot "$DIST/guia/$nombre.png" >/dev/null 2>&1 || true
    }
    foto vacia 14 -PixPinSeccion proyectos
    rm -f "$DIST/guia/vacia.png"
    foto envivo 5 -PixPinSeccion envivo
    for que in avisos proximos hora hora-llamada arco arco-llamada pendientes video-corto video-corto-2 stickers stickers-panel karaoke ventanita-letra llamada-texto llamada-video grabar-video; do
        foto "$que" 10 -PixPinSeccion proyectos -PixPinGuia "$que"
        # Otra vez, un poco despues: si cambia, algo se repinta tarde.
        if [[ "$que" == avisos ]]; then
            sleep 6
            xcrun simctl io "$udid" screenshot "$DIST/guia/avisos-despues.png" >/dev/null 2>&1 || true
            sample "$(pgrep -f 'PixPin.app/PixPin' | head -1)" 2 -file "$DIST/guia-muestra.txt" >/dev/null 2>&1 || true
            grep -m1 -A70 "com.apple.main-thread" "$DIST/guia-muestra.txt" | cut -c1-190 || true
        fi
    done
    foto abiertos 16 -PixPinSeccion proyectos -PixPinGuia abiertos
    # Y de noche.
    xcrun simctl ui "$udid" appearance dark || true
    for que in avisos video-corto pendientes proximos; do
        foto "$que-noche" 10 -PixPinSeccion proyectos -PixPinGuia "$que"
    done
    xcrun simctl ui "$udid" appearance light || true
    # La isla de verdad: con avisos puestos y otra app delante.
    foto isla 12 -PixPinSeccion proyectos -PixPinGuia avisos
    xcrun simctl launch "$udid" com.apple.Preferences >/dev/null || true
    sleep 4
    xcrun simctl io "$udid" screenshot "$DIST/guia/isla.png" >/dev/null 2>&1 || true
    xcrun simctl shutdown "$udid" || true
    ls "$DIST/guia"
    ;;
fotos)
    # Solo lo pedido en FOTOS (fichero:modo …), para mirar una cosa sin
    # esperar a todas -> dist/capturas/visor-[iPad-]<fichero-modo>.png
    app="$DERIVADOS/Build/Products/Debug-iphonesimulator/PixPin.app"
    mkdir -p "$DIST/capturas"
    for tipo in iPhone iPad; do
        udid="$(simulador "$tipo")"
        de=""; [[ "$tipo" == iPad ]] && de="iPad-"
        xcrun simctl boot "$udid" 2>/dev/null || true
        xcrun simctl bootstatus "$udid" -b >/dev/null
        xcrun simctl install "$udid" "$app"
        datos="$(xcrun simctl get_app_container "$udid" $ID data)"
        mkdir -p "$datos/Documents"
        cp "$APPLE/app/Tests/PixPinKitTests/Muestras/"* "$APPLE/librerias/lector-nubes/tests/muestras/"* "$datos/Documents/"
        cp "$APPLE/librerias/lector-nubes/tests/muestras/BoxTextured.glb" "$datos/Documents/caja.glb"
        python3 "$APPLE/herramientas/terreno-de-muestra.py" > "$datos/Documents/terreno.xyz"
        # En vacio: tras encender el simulador la primera tarda mas.
        xcrun simctl launch "$udid" $ID -PixPinSeccion proyectos -AppleLanguages "(es)" -AppleLocale es_ES >/dev/null || true
        sleep 15
        for foto in $FOTOS; do
            xcrun simctl terminate "$udid" $ID 2>/dev/null || true
            que=(-PixPinAbrir "${foto%%:*}" -PixPinModo "${foto##*:}")
            # «guia:karaoke»: lo que ensena la guia de funciones.
            [[ "$foto" == guia:* ]] && que=(-PixPinSeccion proyectos -PixPinGuia "${foto##*:}")
            xcrun simctl launch "$udid" $ID "${que[@]}" \
                -AppleLanguages "(es)" -AppleLocale es_ES >/dev/null || true
            sleep 16
            xcrun simctl io "$udid" screenshot "$DIST/capturas/visor-$de$(tr -c 'A-Za-z0-9\n' - <<< "$foto").png" >/dev/null 2>&1 || true
        done
        xcrun simctl shutdown "$udid" || true
    done
    ls "$DIST/capturas"
    ;;
capturas)
    # Fotos de cada seccion en un iPhone y en un iPad del simulador, para ver
    # la interfaz sin tener el aparato (la app ya compilada con `simulador`).
    # La app abre la seccion que le digan con `-PixPinSeccion <seccion>`.
    app="$DERIVADOS/Build/Products/Debug-iphonesimulator/PixPin.app"
    mkdir -p "$DIST/capturas"
    for tipo in iPhone iPad; do
        udid="$(simulador "$tipo")" || { echo "No hay simulador de $tipo"; continue; }
        xcrun simctl boot "$udid" 2>/dev/null || true
        xcrun simctl bootstatus "$udid" -b >/dev/null
        xcrun simctl install "$udid" "$app"
        # El iPhone tambien en modo oscuro (`-oscuro` en el nombre).
        aspectos="light"; [[ "$tipo" == iPhone ]] && aspectos="light dark"
        for aspecto in $aspectos; do
            xcrun simctl ui "$udid" appearance "$aspecto" || true
            sufijo=""; [[ "$aspecto" == dark ]] && sufijo="-oscuro"
            for seccion in proyectos chat buscar-abierto funciones tareas galeria timeline lecciones mesa buscar asistente aparatos ajustes bandeja; do
                xcrun simctl terminate "$udid" $ID 2>/dev/null || true
                xcrun simctl launch "$udid" $ID -PixPinSeccion "$seccion" \
                    -AppleLanguages "(es)" -AppleLocale es_ES >/dev/null || true
                sleep 6
                xcrun simctl io "$udid" screenshot "$DIST/capturas/$tipo$sufijo-$seccion.png" >/dev/null 2>&1 || true
            done
        done
        xcrun simctl shutdown "$udid" || true
    done
    # Cada formato abierto en el iPhone (`formato-<ext>.png`): la app mete el
    # fichero en el chat «Pruebas de formatos» y lo abre con su visor
    # (`-PixPinAbrir <ruta>`, `Raiz/AbrirAlArrancar.swift`). Las muestras son
    # las de las pruebas (`app/Tests/PixPinKitTests/Muestras`); el script de
    # las muestras anade lo que solo sabe hacer un Mac (el HEIC con `sips`).
    # En el iPad, los de cada visor (`formato-iPad-<ext>.png`).
    muestras="$(mktemp -d)"
    cp "$APPLE/app/Tests/PixPinKitTests/Muestras/"* "$muestras/"
    python3 "$APPLE/herramientas/muestras-formatos.py" "$muestras" >/dev/null || true
    for tipo in iPhone iPad; do
        udid="$(simulador "$tipo")" || { echo "No hay simulador de $tipo para los formatos"; continue; }
        xcrun simctl boot "$udid" 2>/dev/null || true
        xcrun simctl bootstatus "$udid" -b >/dev/null
        xcrun simctl install "$udid" "$app"
        xcrun simctl ui "$udid" appearance light || true
        datos="$(xcrun simctl get_app_container "$udid" $ID data)"
        mkdir -p "$datos/Documents"
        cp "$muestras/"* "$datos/Documents/"
        de=""; [[ "$tipo" == iPad ]] && de="iPad-"
        # Una vuelta en vacio (con seccion: sin pedir los avisos, que taparian
        # todas las fotos): tras encender el simulador la primera tarda mas.
        xcrun simctl launch "$udid" $ID -PixPinSeccion proyectos -AppleLanguages "(es)" -AppleLocale es_ES >/dev/null || true
        sleep 12
        # Y otra abriendo: el primer documento tarda en salir.
        xcrun simctl terminate "$udid" $ID 2>/dev/null || true
        xcrun simctl launch "$udid" $ID -PixPinAbrir muestra.docx \
            -AppleLanguages "(es)" -AppleLocale es_ES >/dev/null || true
        sleep 15
        for fichero in "$muestras/"*; do
            nombre="$(basename "$fichero")"
            ext="${nombre##*.}"
            if [[ "$tipo" == iPad ]]; then
                case "$ext" in pdf|html|xlsx|docx|epub|dxf|dwg|ifc|png) ;; *) continue ;; esac
            fi
            xcrun simctl terminate "$udid" $ID 2>/dev/null || true
            xcrun simctl launch "$udid" $ID -PixPinAbrir "$nombre" \
                -AppleLanguages "(es)" -AppleLocale es_ES >/dev/null || true
            # Abrir tarda: crear el chat, copiar y maquetar (un Word, un plano).
            sleep 9
            xcrun simctl io "$udid" screenshot "$DIST/capturas/formato-$de$ext.png" >/dev/null 2>&1 || true
        done
        # El plano con cada modo puesto (`-PixPinModo`): la medida, los
        # marcos, los marcadores y anotar, con sus listas y su barra.
        for modo in medir marcos marcadores anotar; do
            xcrun simctl terminate "$udid" $ID 2>/dev/null || true
            xcrun simctl launch "$udid" $ID -PixPinAbrir muestra.dxf -PixPinModo "$modo" \
                -AppleLanguages "(es)" -AppleLocale es_ES >/dev/null || true
            sleep 9
            xcrun simctl io "$udid" screenshot "$DIST/capturas/plano-$de$modo.png" >/dev/null 2>&1 || true
        done
        # Textos girados: uno en un plano (buscarlo) y dos en un lienzo.
        # Un terreno con una casa, como nube con su color; y un GLB con su foto.
        python3 "$APPLE/herramientas/terreno-de-muestra.py" > "$datos/Documents/terreno.xyz"
        cp "$APPLE/librerias/lector-nubes/tests/muestras/BoxTextured.glb" "$datos/Documents/caja.glb"
        cp "$APPLE/herramientas/lienzo-web-de-muestra.html" "$datos/Documents/lienzo-web.html"
        printf '0\nSECTION\n2\nENTITIES\n0\nTEXT\n8\n0\n10\n5\n20\n7\n30\n0\n40\n2.5\n1\nJIRON HUASCAR\n50\n20\n0\nTEXT\n8\n0\n10\n25\n20\n-12\n30\n0\n40\n2.5\n1\nJIRON MAMA OCLLO\n50\n48\n0\nLINE\n8\n0\n10\n0\n20\n-15\n30\n0\n11\n50\n21\n25\n31\n0\n0\nENDSEC\n0\nEOF\n' > "$datos/Documents/girado.dxf"
        python3 - "$datos/Documents/girado.excalidraw" <<'FIN'
import json, sys
def t(i, x, y, texto, giro):
    return dict(id=i, type="text", x=x, y=y, width=150, height=35, angle=giro, strokeColor="#1e1e1e", backgroundColor="transparent",
                fillStyle="solid", strokeWidth=1, strokeStyle="solid", roughness=1, opacity=100, isDeleted=False, text=texto,
                originalText=texto, fontSize=28, fontFamily=5, textAlign="left", verticalAlign="top", autoResize=True, lineHeight=1.25)
v = [t("a", 0, 0, "Sin girar", 0), t("b", 0, 110, "Girado 30", 0.5236), t("c", 0, 260, "Girado 90", 1.5708)]
json.dump(dict(type="excalidraw", version=2, source="muestra", elements=v, appState=dict(viewBackgroundColor="#ffffff"), files={}), open(sys.argv[1], "w"))
FIN
        # Un PDF a media lectura (sin barras), anotando, y un levantamiento con sus simbolos.
        python3 "$APPLE/herramientas/levantamiento-de-muestra.py" > "$datos/Documents/levantamiento.csv"
        for foto in "muestra.pdf leyendo" "muestra.pdf tintas" "muestra.pdf estilo" "muestra.ifc paseo" "muestra.xlsx leyendo-xlsx" "muestra.md elegido" "muestra.pdf hojas" "muestra.pdf limpio" "muestra.pdf dejado" "muestra.pdf limpio-cerrado" "letras-cad.dxf limpio-dwg" "muestra.pdf compartir" "muestra.pdf buscar" "girado.dxf buscar-dwg" "girado.excalidraw girado" "terreno.xyz nube" "terreno.xyz nube-altura" "caja.glb glb" "lienzo-web.html web" "lienzo-web.html limpio-web" "muestra.html limpio-html" "muestra.docx espacios" "muestra.epub leyendo-epub" "levantamiento.csv puntos" "levantamiento.csv puntos-lista" "levantamiento.csv puntos-limpio" "letras-cad.dxf letras" "muestra.xer cronograma" "muestra.xer solo-barras" "muestra.pdf marcadores" "muestra.pdf vinculo" "muestra.pdf puntero" "muestra.dxf puntero-dwg"; do
            read -r nombre modo <<< "$foto"
            # Un cronograma con sus partes escondidas.
            mas=(); [[ "$modo" == solo-barras ]] && mas=(-pinDesk.cronograma.escondido '("sin-actividades","sin-fechas","sin-resumen")')
            xcrun simctl terminate "$udid" $ID 2>/dev/null || true
            xcrun simctl launch "$udid" $ID -PixPinAbrir "$nombre" -PixPinModo "$(sed "s/-xlsx$//;s/-dwg$//;s/^limpio-.*tml$/limpio/;s/^limpio-web$/limpio/" <<< "$modo")" \
                ${mas[@]+"${mas[@]}"} \
                -AppleLanguages "(es)" -AppleLocale es_ES >/dev/null || true
            sleep 9
            xcrun simctl io "$udid" screenshot "$DIST/capturas/visor-$de$modo.png" >/dev/null 2>&1 || true
        done
        # La barra de una cancion con su letra, y lo que va en vivo.
        xcrun simctl terminate "$udid" $ID 2>/dev/null || true
        xcrun simctl launch "$udid" $ID -PixPinSeccion proyectos -PixPinGuia barra-letra -AppleLanguages "(es)" -AppleLocale es_ES >/dev/null || true
        sleep 12
        xcrun simctl io "$udid" screenshot "$DIST/capturas/${de}barra-letra.png" >/dev/null 2>&1 || true
        xcrun simctl terminate "$udid" $ID 2>/dev/null || true
        xcrun simctl launch "$udid" $ID -PixPinSeccion envivo -AppleLanguages "(es)" -AppleLocale es_ES >/dev/null || true
        sleep 6
        xcrun simctl io "$udid" screenshot "$DIST/capturas/${de}envivo.png" >/dev/null 2>&1 || true
        # El lienzo ya editando (se abre limpio: `formato-excalidraw`), de dia y
        # de noche.
        for noche in NO YES; do
            xcrun simctl terminate "$udid" $ID 2>/dev/null || true
            xcrun simctl launch "$udid" $ID -PixPinAbrir muestra.excalidraw -PixPinEditar YES \
                -pixpin.modoNoche "$noche" -AppleLanguages "(es)" -AppleLocale es_ES >/dev/null || true
            sleep 9
            xcrun simctl io "$udid" screenshot "$DIST/capturas/visor-${de}lienzo-noche-$noche.png" >/dev/null 2>&1 || true
        done
        # El punto del estilo con cada herramienta, los numeros y las piezas.
        for modo in letra grosor numeros piezas estilo rueda; do
            xcrun simctl terminate "$udid" $ID 2>/dev/null || true
            xcrun simctl launch "$udid" $ID -PixPinAbrir muestra.excalidraw -PixPinEditar YES \
                -PixPinModo "$modo" -AppleLanguages "(es)" -AppleLocale es_ES >/dev/null || true
            sleep 9
            xcrun simctl io "$udid" screenshot "$DIST/capturas/visor-${de}lienzo-$modo.png" >/dev/null 2>&1 || true
        done
        # Los widgets, a su tamano.
        for modo in llamada tarjetas lista; do
            xcrun simctl terminate "$udid" $ID 2>/dev/null || true
            xcrun simctl launch "$udid" $ID -PixPinSeccion widgets -PixPinModo "$modo" \
                -AppleLanguages "(es)" -AppleLocale es_ES >/dev/null || true
            sleep 4
            xcrun simctl io "$udid" screenshot "$DIST/capturas/widgets-$de$modo.png" >/dev/null 2>&1 || true
        done
        # Apuntar una tarea con hora (mantener pulsado enviar).
        xcrun simctl terminate "$udid" $ID 2>/dev/null || true
        xcrun simctl launch "$udid" $ID -PixPinSeccion tareas -PixPinModo aviso \
            -AppleLanguages "(es)" -AppleLocale es_ES >/dev/null || true
        sleep 7
        xcrun simctl io "$udid" screenshot "$DIST/capturas/tareas-${de}aviso.png" >/dev/null 2>&1 || true
        # La llamada: sonando y contestada.
        for modo in llamada en-llamada; do
            xcrun simctl terminate "$udid" $ID 2>/dev/null || true
            xcrun simctl launch "$udid" $ID -PixPinSeccion tareas -PixPinModo "$modo" \
                -AppleLanguages "(es)" -AppleLocale es_ES >/dev/null || true
            sleep 6
            xcrun simctl io "$udid" screenshot "$DIST/capturas/tareas-$de$modo.png" >/dev/null 2>&1 || true
        done
        # Cada pantalla de Ajustes.
        for modo in aparato apariencia funciones recordatorios voz asistente documentos lienzo sincro privacidad avanzado; do
            [[ "$tipo" == iPad && "$modo" != apariencia ]] && continue
            xcrun simctl terminate "$udid" $ID 2>/dev/null || true
            xcrun simctl launch "$udid" $ID -PixPinSeccion ajustes -PixPinModo "$modo" \
                -AppleLanguages "(es)" -AppleLocale es_ES >/dev/null || true
            sleep 6
            xcrun simctl io "$udid" screenshot "$DIST/capturas/ajustes-$de$modo.png" >/dev/null 2>&1 || true
        done
        # Las apariencias nuevas: la lista, Funciones y los cuatro lados de un
        # chat; de noche, la lista y el chat.
        for piel in limpia sencilla; do
            for toma in lista funciones chat ia tareas-chat funciones-chat charla charla-escribir charla-plegada charla-noche lista-noche chat-noche; do
                case "$toma" in
                    lista*) que=(-PixPinSeccion proyectos) ;;
                    funciones) que=(-PixPinSeccion funciones) ;;
                    chat*) que=(-PixPinSeccion chat -PixPinModo fotos) ;;
                    *) que=(-PixPinSeccion chat -PixPinModo fotos -PixPinLado "${toma%-chat}") ;;
                esac
                [[ "$toma" == charla* ]] && que=(-PixPinSeccion chat -PixPinModo fotos -PixPinCharla barra)
                [[ "$toma" == charla-escribir ]] && que=(-PixPinSeccion chat -PixPinModo fotos -PixPinCharla escribir)
                [[ "$toma" == charla-plegada ]] && que=(-PixPinSeccion chat -PixPinModo fotos -PixPinCharla plegada)
                aspecto=light; [[ "$toma" == *-noche ]] && aspecto=dark
                xcrun simctl ui "$udid" appearance $aspecto || true
                xcrun simctl terminate "$udid" $ID 2>/dev/null || true
                xcrun simctl launch "$udid" $ID "${que[@]}" -pindesk.apariencia "$piel" \
                    -AppleLanguages "(es)" -AppleLocale es_ES >/dev/null || true
                sleep 7
                xcrun simctl io "$udid" screenshot "$DIST/capturas/piel-$de$piel-$toma.png" >/dev/null 2>&1 || true
            done
        done
        xcrun simctl ui "$udid" appearance light || true
        # Buscar dentro del chat: la barra del nombre es la de buscar.
        xcrun simctl terminate "$udid" $ID 2>/dev/null || true
        xcrun simctl launch "$udid" $ID -PixPinSeccion chat -PixPinModo buscar \
            -AppleLanguages "(es)" -AppleLocale es_ES >/dev/null || true
        sleep 7
        xcrun simctl io "$udid" screenshot "$DIST/capturas/visor-${de}chat-buscar.png" >/dev/null 2>&1 || true
        # Las fotos en su burbuja (el chat de las muestras de formatos).
        xcrun simctl terminate "$udid" $ID 2>/dev/null || true
        xcrun simctl launch "$udid" $ID -PixPinSeccion chat -PixPinModo fotos \
            -AppleLanguages "(es)" -AppleLocale es_ES >/dev/null || true
        sleep 9
        xcrun simctl io "$udid" screenshot "$DIST/capturas/visor-${de}chat-fotos.png" >/dev/null 2>&1 || true
        # La ficha del chat (al tocar su nombre).
        xcrun simctl terminate "$udid" $ID 2>/dev/null || true
        xcrun simctl launch "$udid" $ID -PixPinSeccion chat -PixPinModo fotos -PixPinFicha YES \
            -AppleLanguages "(es)" -AppleLocale es_ES >/dev/null || true
        sleep 9
        xcrun simctl io "$udid" screenshot "$DIST/capturas/visor-${de}chat-ficha.png" >/dev/null 2>&1 || true
        # Un recordatorio y una llamada en el chat.
        xcrun simctl terminate "$udid" $ID 2>/dev/null || true
        xcrun simctl launch "$udid" $ID -PixPinSeccion chat -PixPinModo fotos -PixPinAvisos YES \
            -AppleLanguages "(es)" -AppleLocale es_ES >/dev/null || true
        sleep 9
        xcrun simctl io "$udid" screenshot "$DIST/capturas/visor-${de}chat-avisos.png" >/dev/null 2>&1 || true
        # Lo mismo con mensajes elegidos: la barra de arriba es otra.
        xcrun simctl terminate "$udid" $ID 2>/dev/null || true
        xcrun simctl launch "$udid" $ID -PixPinSeccion chat -PixPinModo fotos -PixPinElegidos YES \
            -AppleLanguages "(es)" -AppleLocale es_ES >/dev/null || true
        sleep 9
        xcrun simctl io "$udid" screenshot "$DIST/capturas/visor-${de}chat-elegidos.png" >/dev/null 2>&1 || true
        # La pantalla de compra (el precio lo pone la App Store: aqui no sale).
        xcrun simctl terminate "$udid" $ID 2>/dev/null || true
        xcrun simctl launch "$udid" $ID -PixPinSeccion proyectos -PixPinModo comprar -PinDeskCobro YES \
            -AppleLanguages "(es)" -AppleLocale es_ES >/dev/null || true
        sleep 8
        xcrun simctl io "$udid" screenshot "$DIST/capturas/ajustes-${de}comprar.png" >/dev/null 2>&1 || true
        # El modo noche de los visores (la luna del «⋯»).
        for ext in pdf docx xlsx html pptx md epub dxf csv mpx; do
            [[ "$tipo" == iPad && "$ext" != pdf && "$ext" != xlsx ]] && continue
            xcrun simctl terminate "$udid" $ID 2>/dev/null || true
            xcrun simctl launch "$udid" $ID -PixPinAbrir "muestra.$ext" -pixpin.modoNoche YES \
                -AppleLanguages "(es)" -AppleLocale es_ES >/dev/null || true
            sleep 9
            xcrun simctl io "$udid" screenshot "$DIST/capturas/noche-$de$ext.png" >/dev/null 2>&1 || true
        done
        # El mismo con «Negro puro».
        for ext in pdf docx dxf; do
            [[ "$tipo" == iPad ]] && continue
            xcrun simctl terminate "$udid" $ID 2>/dev/null || true
            xcrun simctl launch "$udid" $ID -PixPinAbrir "muestra.$ext" -pixpin.modoNoche YES \
                -pindesk.negroPuro YES -AppleLanguages "(es)" -AppleLocale es_ES >/dev/null || true
            sleep 9
            xcrun simctl io "$udid" screenshot "$DIST/capturas/negro-$ext.png" >/dev/null 2>&1 || true
        done
        # Las vistas de la Mesa, con una coleccion de ejemplo.
        for modo in tabla lista tablero mes semana galeria cronograma grafico documento inbox; do
            xcrun simctl terminate "$udid" $ID 2>/dev/null || true
            xcrun simctl launch "$udid" $ID -PixPinSeccion mesa -PixPinModo "$modo" \
                -AppleLanguages "(es)" -AppleLocale es_ES >/dev/null || true
            sleep 6
            xcrun simctl io "$udid" screenshot "$DIST/capturas/mesa-$de$modo.png" >/dev/null 2>&1 || true
        done
        xcrun simctl shutdown "$udid" || true
    done
    rm -rf "$muestras"
    ls "$DIST/capturas"
    ;;
ipa)
    correr "$DIST/ipa.log" build "${comun[@]}" -configuration Release -sdk iphoneos \
        -destination "generic/platform=iOS"
    app="$DERIVADOS/Build/Products/Release-iphoneos/PixPin.app"
    completa "$app" "$DERIVADOS/Build/Products/Release-iphoneos"
    # Que no se mezclen: la general no cobra, la de la App Store si.
    cobra="$(plutil -extract PinDeskCobro raw "$app/Info.plist")"
    quien="$(plutil -extract PinDeskId raw "$app/Info.plist")"
    esperado=NO; [[ -n "$DE" ]] && esperado=YES
    [[ "$cobra" == "$esperado" && "$quien" == "$ID" ]] \
        || { echo "La version no es la que toca: cobra=$cobra, id=$quien" >&2; exit 1; }
    pide_permisos "$app"
    tmp="$(mktemp -d)"
    mkdir -p "$tmp/Payload"
    cp -R "$app" "$tmp/Payload/"
    (cd "$tmp" && rm -f "$DIST/PinDesk$DE-sin-firmar.ipa" && zip -qry "$DIST/PinDesk$DE-sin-firmar.ipa" Payload)
    rm -rf "$tmp"
    echo "==> $DIST/PinDesk$DE-sin-firmar.ipa"
    ;;
archivo)
    # **Lo que pide la App Store**, hecho a mano con la app que dejo `ipa` (ya
    # con sus permisos escritos): asi no hace falta registrar ningun iPhone ni
    # un certificado de desarrollo, que Xcode pide para archivar. La firma de
    # verdad la pone `subir`.
    [[ -n "$DE" ]] || { echo "Solo la version de la App Store: PINDESK_VERSION=tienda" >&2; exit 1; }
    productos="$DERIVADOS/Build/Products/Release-iphoneos"
    app="$productos/PixPin.app"
    archivo="$DIST/PinDesk.xcarchive"
    rm -rf "$archivo"
    mkdir -p "$archivo/Products/Applications" "$archivo/dSYMs"
    cp -R "$app" "$archivo/Products/Applications/"
    find "$productos" -maxdepth 1 -name "*.dSYM" -exec cp -R {} "$archivo/dSYMs/" \;
    # Que cada pieza diga la misma version: Apple rechaza las mezcladas.
    numero="$(plutil -extract CFBundleShortVersionString raw "$app/Info.plist")"
    compila="$(plutil -extract CFBundleVersion raw "$app/Info.plist")"
    for p in "$app/PlugIns/"*.appex; do
        [[ "$(plutil -extract CFBundleShortVersionString raw "$p/Info.plist")" == "$numero" \
            && "$(plutil -extract CFBundleVersion raw "$p/Info.plist")" == "$compila" ]] \
            || { echo "$p lleva otra version" >&2; exit 1; }
    done
    info="$archivo/Info.plist"
    plutil -create xml1 "$info"
    plutil -insert ArchiveVersion -integer 2 "$info"
    plutil -insert CreationDate -date "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$info"
    plutil -insert Name -string PinDesk "$info"
    plutil -insert SchemeName -string AppPixPin "$info"
    plutil -insert ApplicationProperties -dictionary "$info"
    plutil -insert ApplicationProperties.ApplicationPath -string Applications/PixPin.app "$info"
    plutil -insert ApplicationProperties.Architectures -json '["arm64"]' "$info"
    plutil -insert ApplicationProperties.CFBundleIdentifier -string "$ID" "$info"
    plutil -insert ApplicationProperties.CFBundleShortVersionString -string "$numero" "$info"
    plutil -insert ApplicationProperties.CFBundleVersion -string "$compila" "$info"
    plutil -insert ApplicationProperties.SigningIdentity -string "" "$info"
    plutil -lint "$info"
    echo "==> $archivo: PinDesk $numero ($compila), $ID"
    ;;
subir)
    # Firma con el certificado que Apple guarda en la nube y sube. La clave
    # (.p8) la pone quien llama en CLAVE; nunca se escribe en el registro.
    : "${CLAVE:?falta el fichero .p8}" "${CLAVE_ID:?}" "${EMISOR:?}" "${EQUIPO:?}"
    opciones="$(mktemp -d)/opciones.plist"
    plutil -create xml1 "$opciones"
    plutil -insert method -string app-store-connect "$opciones"
    plutil -insert destination -string upload "$opciones"
    plutil -insert signingStyle -string automatic "$opciones"
    plutil -insert teamID -string "$EQUIPO" "$opciones"
    plutil -insert uploadSymbols -bool YES "$opciones"
    plutil -insert manageAppVersionAndBuildNumber -bool NO "$opciones"
    xcodebuild -exportArchive -archivePath "$DIST/PinDesk.xcarchive" -exportOptionsPlist "$opciones" \
        -exportPath "$DIST/subida" -allowProvisioningUpdates \
        -authenticationKeyPath "$CLAVE" -authenticationKeyID "$CLAVE_ID" -authenticationKeyIssuerID "$EMISOR"
    echo "==> Subida. En unos minutos sale en App Store Connect > TestFlight"
    ;;
arranque)
    # La misma version que se instala (Release, optimizada), abierta en un
    # iPhone del simulador recien puesta. La carpeta de compilar se aparta
    # antes: si a la app le falta algo dentro, se cierra aqui tambien.
    correr "$DIST/arranque.log" build "${comun[@]}" -configuration Release -sdk iphonesimulator \
        -destination "generic/platform=iOS Simulator" ARCHS=arm64 ONLY_ACTIVE_ARCH=YES
    productos="$DERIVADOS/Build/Products/Release-iphonesimulator"
    completa "$productos/PixPin.app" "$productos"
    aparte="$(mktemp -d)"
    cp -R "$productos/PixPin.app" "$aparte/"
    mv "$productos" "$aparte/productos"
    udid="$(simulador iPhone)"
    xcrun simctl boot "$udid" 2>/dev/null || true
    xcrun simctl bootstatus "$udid" -b >/dev/null
    xcrun simctl uninstall "$udid" $ID 2>/dev/null || true
    xcrun simctl install "$udid" "$aparte/PixPin.app"
    mal=0
    # Recien instalada (crea sus datos) y otra vez con ellos ya hechos.
    for vez in primera segunda; do
        pid="$(xcrun simctl launch "$udid" $ID | awk '{print $NF}')" || pid=""
        sleep 25
        if [[ -n "$pid" ]] && kill -0 "$pid" 2>/dev/null; then
            echo "==> La $vez vez sigue abierta (proceso $pid)"
        else
            echo "SE CERRO SOLA al abrirla la $vez vez" >&2
            mal=1
        fi
        mkdir -p "$DIST/capturas"
        xcrun simctl io "$udid" screenshot "$DIST/capturas/arranque-$vez.png" >/dev/null 2>&1 || true
        xcrun simctl terminate "$udid" $ID 2>/dev/null || true
        sleep 2
    done
    if [[ "$mal" == 1 ]]; then
        # El informe del fallo, para saber donde.
        sleep 10
        for i in $(find ~/Library/Logs/DiagnosticReports -name "PixPin*.ips" -mmin -10 | head -2); do
            echo "==> $i"; head -c 12000 "$i"; echo
        done
    fi
    xcrun simctl uninstall "$udid" $ID 2>/dev/null || true
    xcrun simctl shutdown "$udid" || true
    mv "$aparte/productos" "$productos"
    rm -rf "$aparte"
    exit "$mal"
    ;;
*)
    echo "uso: $0 simulador|pruebas|ipa|archivo|subir" >&2
    exit 2
    ;;
esac
