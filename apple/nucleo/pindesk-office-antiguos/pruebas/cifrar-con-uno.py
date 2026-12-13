#!/usr/bin/env python3
"""Guarda documentos con contraseña («cometa») por UNO, con LibreOffice como conversor (fixtures de las pruebas).

Uso (con el Python que trae UNO): python3 cifrar-con-uno.py <carpeta de perfil> (<entrada> <salida> <filtro>)...
"""
import sys, time, subprocess, os, uno
from com.sun.star.beans import PropertyValue
def pv(n,v):
    p=PropertyValue(); p.Name=n; p.Value=v; return p
home=sys.argv[1]
proc=subprocess.Popen(["soffice","--headless","--invisible","--norestore","-env:UserInstallation=file://"+home,"--accept=socket,host=127.0.0.1,port=2083;urp;"])
ctx=None
for i in range(60):
    try:
        local=uno.getComponentContext()
        res=local.ServiceManager.createInstanceWithContext("com.sun.star.bridge.UnoUrlResolver",local)
        ctx=res.resolve("uno:socket,host=127.0.0.1,port=2083;urp;StarOffice.ComponentContext"); break
    except Exception: time.sleep(1)
desk=ctx.ServiceManager.createInstanceWithContext("com.sun.star.frame.Desktop",ctx)
for entrada,salida,filtro in zip(sys.argv[2::3],sys.argv[3::3],sys.argv[4::3]):
    d=desk.loadComponentFromURL(uno.systemPathToFileUrl(os.path.abspath(entrada)),"_blank",0,(pv("Hidden",True),))
    d.storeToURL(uno.systemPathToFileUrl(os.path.abspath(salida)),(pv("FilterName",filtro),pv("Password","cometa")))
    d.close(True)
try: desk.terminate()
except Exception: pass
proc.wait(timeout=30)
