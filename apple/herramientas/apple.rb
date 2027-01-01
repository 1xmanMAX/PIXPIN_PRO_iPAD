# Pregunta a App Store Connect con la clave .p8 (CLAVE, CLAVE_ID, EMISOR, EQUIPO).
#   comprobar        la clave vale, el equipo es el suyo y estan la ficha y los identificadores
#   esperar 1.0.0 92.5   espera a que Apple procese esa compilacion
#   estado           las ultimas subidas, con lo que Apple diga de ellas
# Nunca escribe las claves. Solo lee.
require "openssl"
require "json"
require "net/http"
require "base64"

ID = "io.github.1xmanmax.pindesk"

def mal(texto)
  puts "::error::#{texto}"
  exit 1
end

def b64(t) = Base64.urlsafe_encode64(t, padding: false)

def pase
  clave = OpenSSL::PKey.read(File.read(ENV.fetch("CLAVE")))
  ahora = Time.now.to_i
  cuerpo = b64({ alg: "ES256", kid: ENV.fetch("CLAVE_ID"), typ: "JWT" }.to_json) + "." +
           b64({ iss: ENV.fetch("EMISOR"), iat: ahora - 10, exp: ahora + 600, aud: "appstoreconnect-v1" }.to_json)
  # Apple quiere r y s seguidos, 32 bytes cada uno; OpenSSL los da en ASN.1.
  firma = OpenSSL::ASN1.decode(clave.dsa_sign_asn1(OpenSSL::Digest::SHA256.digest(cuerpo))).value
  cuerpo + "." + b64(firma.map { |n| [n.value.to_s(16).rjust(64, "0")].pack("H*") }.join)
rescue OpenSSL::PKey::PKeyError
  mal "APPSTORE_CLAVE_P8 no se puede leer: pega el texto entero del fichero .p8"
end

def pide(ruta, **filtros)
  uri = URI("https://api.appstoreconnect.apple.com/v1/#{ruta}")
  uri.query = URI.encode_www_form(filtros) unless filtros.empty?
  r = Net::HTTP.get_response(uri, { "Authorization" => "Bearer #{pase}" })
  case r.code.to_i
  when 200 then JSON.parse(r.body)["data"]
  when 401 then mal "Apple no acepta la clave: revisa APPSTORE_CLAVE_ID, APPSTORE_EMISOR y APPSTORE_CLAVE_P8"
  when 403
    detalle = (JSON.parse(r.body)["errors"][0]["detail"] rescue "")
    mal "Apple no deja usar la clave (tiene que ser Admin, y los contratos estar aceptados). #{detalle}"
  else raise "Apple respondio #{r.code} a #{ruta}"
  end
end

def ficha
  pide("apps", "filter[bundleId]" => ID).find { |a| a["attributes"]["bundleId"] == ID } or
    mal "En App Store Connect no hay ninguna app con el identificador #{ID}"
end

# Una subida que Apple rechaza al procesarla no llega a "builds": el motivo
# solo esta en "buildUploads".
def subidas(app, **filtros)
  pide("apps/#{app}/buildUploads", "sort" => "-uploadedDate", "limit" => 10, **filtros).map { |s| s["attributes"] }
end

def motivos(subida)
  estado = subida["state"] || {}
  %w[errors warnings infos].flat_map do |tipo|
    (estado[tipo] || []).map { |m| "#{tipo}: #{m["code"]} #{m["description"]}" }
  end
end

case ARGV[0]
when "estado"
  app = ficha["id"]
  subidas(app).each do |s|
    puts "Subida #{s["cfBundleShortVersionString"]} (#{s["cfBundleVersion"]}) #{s["uploadedDate"]}: #{(s["state"] || {})["state"]}"
    motivos(s).each { |m| puts "  #{m}" }
  end
  pide("builds", "filter[app]" => app, "limit" => 10).each do |b|
    a = b["attributes"]
    cifrado = { nil => "SIN DECLARAR (no sale en TestFlight)", true => "no exento", false => "exento" }[a["usesNonExemptEncryption"]]
    puts "Compilacion #{a["version"]}: #{a["processingState"]}, cifrado: #{cifrado}"
  end
when "comprobar"
  ids = pide("bundleIds", "filter[identifier]" => ID, "limit" => 200)
  ["", ".compartir", ".widgets", ".navegador", ".vistaprevia"].each do |fin|
    b = ids.find { |x| x["attributes"]["identifier"] == ID + fin } or mal "Falta el identificador #{ID}#{fin}"
    mal "APPLE_EQUIPO no es el equipo de esta cuenta" if b["attributes"]["seedId"] != ENV.fetch("EQUIPO")
    puntos = pide("bundleIds/#{b["id"]}/bundleIdCapabilities").map { |c| c["attributes"]["capabilityType"] }
    puts "==> #{ID}#{fin}: #{puntos.sort.join(", ")}"
  end
  puts "==> Ficha en App Store Connect: #{ficha["attributes"]["name"]}"
when "esperar"
  app = ficha["id"]
  estado = sin_declarar = nil
  60.times do
    begin
      b = pide("builds", "filter[app]" => app, "filter[version]" => ARGV[2],
               "filter[preReleaseVersion.version]" => ARGV[1]).first
      estado = b && b["attributes"]["processingState"]
      sin_declarar = b && b["attributes"]["usesNonExemptEncryption"].nil?
      unless estado
        s = subidas(app, "filter[cfBundleVersion]" => ARGV[2]).first
        if s && (s["state"] || {})["state"] == "FAILED"
          motivos(s).each { |m| puts m }
          estado = "FAILED"
        end
      end
    rescue StandardError => e
      puts "(#{e.message}; lo intento otra vez)"
    end
    puts "#{Time.now.strftime("%H:%M:%S")} #{estado || "aun no aparece"}"
    break unless [nil, "PROCESSING"].include?(estado)
    sleep 30
  end
  case estado
  when "VALID"
    # Procesada no es repartida: sin la respuesta del cifrado, a nadie le llega.
    if sin_declarar
      puts "::warning::#{ARGV[1]} (#{ARGV[2]}) procesada, pero FALTA contestar al cifrado en App Store Connect > TestFlight"
    else
      puts "==> Lista en TestFlight: #{ARGV[1]} (#{ARGV[2]})"
    end
  when "FAILED", "INVALID" then mal "Apple no la da por buena (#{estado}): el motivo esta arriba o llega por correo"
  else puts "::warning::Subida, pero Apple aun la esta procesando"
  end
else
  abort "uso: apple.rb comprobar|estado|esperar <version> <compilacion>"
end
