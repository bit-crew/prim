# Salida por IPv4 — Google rechaza el prefijo IPv6 de este VPS

Google contesta `400 FAILED_PRECONDITION "User location is not supported for the
API use"` a las llamadas de Gemini y Antigravity que salen por **IPv6** desde
este host. Las que salen por **IPv4** responden 200 siempre.

Medido el 2026-12-17 con la misma clave y el mismo cuerpo:

| Salida | Resultado |
|---|---|
| IPv4 (`149.56.110.211`, OVH Montreal) | 200 en el 100% de las llamadas |
| IPv6 (`2607:5300:205:200::a039`, mismo ASN y mismo geo) | 400 en la mayoría, 200 en algunas |

No es la región ni la clave: las dos salidas geo/localizan igual (CA, Montreal,
AS16276) y el prefijo IPv6 del host no lo acepta Google. Con IPv4 forzado, ocho
direcciones de Google contestaron 200 (24 de 24) y las IPv6 fallaron tres de cada
cuatro.

## Qué se aplicó en el host

El host queda sin salida por IPv6, con un servicio que lo sostiene:

| Pieza | Dónde |
|---|---|
| servicio | `/etc/systemd/system/ipv4-egress.service` (en el host) |
| fuente | `rig/vps/ipv4-egress.service` (en el repo, se aplica a mano) |

```
sudo systemctl enable --now ipv4-egress.service
```

El servicio borra la ruta IPv6 por defecto cada 30 segundos:

```
/bin/sh -c 'while true; do /usr/sbin/ip -6 route del default 2>/dev/null; sleep 30; done'
```

**Por qué un vigilante y no un oneshot**: la ruta IPv6 no la crea el servicio,
la crea netplan (`/etc/netplan/50-cloud-init.yaml`, bloque `routes:` con
`to: "::/0"`) y systemd-networkd la reaplica cada vez que se reinicia o recarga
la interfaz, si corre `netplan apply` o si `ens3` hace flap. Un oneshot con
`RemainAfterExit` queda en `active (exited)` y no vuelve a disparar. Un timer
que relance el oneshot tampoco sirve: mientras la unidad quede activa el timer
no la ejecuta, y al terminar la ejecución se desarma (`NextElapse` vacío). El
vigilante no depende de ninguno de los dos estados.

Efectos colaterales: el host deja de salir por IPv6 (nada del rig lo usa). La
dirección IPv6 sigue en `ens3`, así que las conexiones entrantes por IPv6 no
cambian. El tailnet no se ve afectado: su IPv6 es una ULA en `tailscale0`.

Alternativa más limpia pero más riesgosa: sacar el bloque de rutas IPv6 de
`/etc/netplan/50-cloud-init.yaml`. Ese archivo lo genera cloud-init y un error
de netplan deja el host sin red al reiniciar, así que solo con `netplan try` y
confirmación.

Revertir:

```
sudo systemctl disable --now ipv4-egress.service
sudo rm /etc/systemd/system/ipv4-egress.service
sudo ip -6 route add default via 2607:5300:205:200::1 dev ens3 metric 1024 pref medium
```

## Verificar

Cada llamada dice con qué IP respondió y qué código devolvió. Todas por
`172.217.x.4` y todas 200. La clave va en un archivo de configuración con modo
600 (en la línea de comandos quedaría visible en el `ps` de todo el host):

```
cfg=$(mktemp); body=$(mktemp); chmod 600 "$cfg"
printf '{"contents":[{"parts":[{"text":"ping"}]}],"generationConfig":{"maxOutputTokens":8}}' > "$body"
printf 'header = "x-goog-api-key: %s"\nheader = "Content-Type: application/json"\ndata = @%s\nurl = "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash:generateContent"\n' "$GEMINI_API_KEY" "$body" > "$cfg"
for i in 1 2 3 4; do curl -s -o /dev/null -w '%{http_code}@%{remote_ip}\n' --max-time 20 -K "$cfg"; done
rm -f "$cfg" "$body"
```

Un 400 con `@2001:4860:...` significa que volvió a salir por IPv6: mirá la
ruta por defecto (`ip -6 route show default`) y que el servicio esté vivo
(`systemctl is-active ipv4-egress.service`).

## Riesgos que quedan

| Riesgo | Qué pasa | Cómo se maneja |
|---|---|---|
| Ventana de hasta 30 s | Si systemd-networkd reaplica la ruta IPv6 (flap de `ens3`, `netplan apply`, renovación de lease), hay una ventana de hasta 30 s en la que una llamada sale por IPv6 y vuelve a fallar con 400 | El servicio borra la ruta en el ciclo siguiente. Para cerrar la ventana del todo hay que sacar las rutas IPv6 de `/etc/netplan/50-cloud-init.yaml`, que es el cambio más limpio y el más riesgoso (ver arriba) |
| Borra cualquier ruta IPv6 por defecto | `ip -6 route del default` borra todas las rutas IPv6 por defecto, no solo la de `ens3`: si aparece otra interfaz o un túnel con su propia salida IPv6, también se cae | Hoy no hay otra interfaz con salida IPv6. Si se agrega una, el comando tiene que apuntar a la gateway de `ens3` |
| Desactivar el servicio no alcanza | Con `systemctl disable --now ipv4-egress.service` la ruta IPv6 vuelve en el próximo evento de red, porque netplan sigue definiéndola | La reversión completa es la de arriba: borrar la unidad y restaurar la ruta a mano |
| Dependencias en runtime | El bucle usa `/bin/sh`, `/usr/sbin/ip` y `sleep`. Si `sleep` falla, el bucle puede quedar girando al 100% de CPU; `Restart=always` cubre la caída del proceso, no un bucle vivo | `sleep` es parte de coreutils y está en el host |

## Lo que NO era

- **No era la clave**: `GET /v1beta/models` responde 200.
- **No era Pi ni el modelo**: con MiniMax (`api.minimax.io`) nunca hubo
  problema, y MiniMax sigue siendo el default del VPS.
- **No era la ACL ni el DNS**: el DNS resuelve igual (127.0.0.53) y el 400 lo
  devuelve la API de Google, no el tailnet.
- **No era Mullvad**: este VPS no usa Mullvad (decisión del usuario).
- **No era `gai.conf`**: `GAI_CONF` con `precedence ::ffff:0:0/96 100` deja las
  conexiones en IPv6 igual. La palanca que funciona es de red.

## El VPS dejó de ser exit node

El 16 de diciembre el VPS quedó anunciado como exit node de la tailnet
(forwarding 1/1 + `AdvertiseRoutes: 0.0.0.0/0` y `::/0`), a mano y fuera del
rig. El usuario decidió que el VPS no sea exit node, así que se revirtió:

```
sudo tailscale set --advertise-exit-node=false
sudo rm /etc/sysctl.d/99-tailscale.conf
printf '0' | sudo tee /proc/sys/net/ipv4/ip_forward
printf '0' | sudo tee /proc/sys/net/ipv6/conf/all/forwarding
```

En la consola de Tailscale el nodo puede quedar aprobado como exit node: sin
las rutas anunciadas no enruta nada. Si hay que sacarlo del todo, es
Machines → `vps-5b97e949` → Edit route settings → *Use as exit node*
desmarcado.
