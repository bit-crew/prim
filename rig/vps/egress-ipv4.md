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

El host queda sin salida por IPv6:

```
ip -6 route del default via 2607:5300:205:200::1 dev ens3
```

Y una unidad systemd para que no vuelva en el reboot:

| Pieza | Dónde |
|---|---|
| unidad | `/etc/systemd/system/ipv4-egress.service` (en el host) |
| fuente | `rig/vps/ipv4-egress.service` (en el repo, se aplica a mano) |

```
sudo systemctl enable --now ipv4-egress.service
```

El servicio corre `ip -6 route del default` con el prefijo `-`, para que no
importe que la ruta no exista.

Efectos colaterales: el host deja de salir por IPv6 (nada del rig lo usa). La
dirección IPv6 sigue en `ens3`, así que las conexiones entrantes por IPv6 no
cambian. El tailnet no se ve afectado: su IPv6 es una ULA en `tailscale0`.

Revertir:

```
sudo systemctl disable --now ipv4-egress.service
sudo rm /etc/systemd/system/ipv4-egress.service
sudo ip -6 route add default via 2607:5300:205:200::1 dev ens3 metric 1024 pref medium
```

## Verificar

Cada llamada dice con qué IP respondió y qué código devolvió. Todas por
`172.217.x.4` y todas 200:

```
curl -s -o /dev/null -w '%{http_code}@%{remote_ip}\n' \
  -H "x-goog-api-key: $GEMINI_API_KEY" \
  -H 'Content-Type: application/json' \
  -d '{"contents":[{"parts":[{"text":"ping"}]}],"generationConfig":{"maxOutputTokens":8}}' \
  https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash:generateContent
```

Un 400 con `@2001:4860:...` significa que volvió a salir por IPv6: mirá la
ruta por defecto (`ip -6 route show default`) y que la unidad esté activa.

## Lo que NO era

- **No era la clave**: `GET /v1beta/models` responde 200.
- **No era Pi ni el modelo**: con MiniMax (`api.minimax.io`) nunca hubo
  problema, y MiniMax sigue siendo el default del VPS.
- **No era la ACL ni el DNS**: el DNS resuelve igual (127.0.0.53) y el 400 lo
  devuelve la API de Google, no el tailnet.
- **No era Mullvad**: este VPS no usa Mullvad (decisión del usuario).

## El VPS dejó de ser exit node

El 16 de diciembre el VPS quedó anunciado como exit node de la tailnet
(forwarding 1/1 + `AdvertiseRoutes: 0.0.0.0/0`), a mano y fuera del rig. El
usuario decidió que el VPS no sea exit node, así que se revirtió:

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
