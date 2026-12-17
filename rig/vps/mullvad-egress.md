# Mullvad en la tailnet — la salida que Google acepta

El error `400 FAILED_PRECONDITION "User location is not supported for the API use"`
de Gemini/Antigravity no es de la API key ni del request: es Google rechazando
la **IP de salida**. Con salida residencial o de edge responde 200; con salida
de datacenter responde 400, aunque el país esté soportado.

Medido en el VPS (2026-12-17) con `GEMINI_API_KEY`:

| Llamada | Respuesta |
|---|---|
| `GET https://generativelanguage.googleapis.com/v1beta/models` | 200 (la clave sirve) |
| `POST .../models/gemini-2.5-flash:generateContent` | 400 `User location is not supported for the API use` |

El bloqueo es **intermitente**: cuatro POST seguidos desde el mismo host, con
la misma clave y el mismo cuerpo, dieron 400, 400, 400, 200. La clave y el
request no son el problema; la salida sí, y queda poco confiable para un
agente: cada turno es una llamada, así que una sesión sobre Gemini desde acá
se cae a media tarea.

La salida del VPS es `149.56.110.211` (OVH, datacenter en CA). Por eso fallan
`agy` (Antigravity CLI, corre en el VPS) y cualquier sesión de Pi con el
provider `google`.

Upstream: CLIProxyAPI #3999 (con egress residencial/edge la misma llamada
responde 200) y gemini-cli #29140.

## La decisión: Mullvad como exit node de la tailnet

El VPS se anuncia como exit node (`0.0.0.0/0`), pero ese exit node es el de
OVH: sirve para que los dispositivos del tailnet salgan a internet, no para
que el VPS salga por una IP que Google acepte. La salida buena la aporta
Mullvad, y Tailscale la puede sumar al tailnet de forma nativa (add-on
"Mullvad VPN", beta).

Este doc NO lo aplica el rig: son pasos de consola y un comando a mano.

## Pasos (los hace el usuario, desde la consola de Tailscale)

1. **Comprar el add-on**: General → Mullvad VPN → Configure → checkout. El
   add-on base trae 5 licencias; cada dispositivo que use un exit node de
   Mullvad consume una.
2. **Dar acceso a los dispositivos**: Mullvad VPN → Add devices, o por
   policy file con `nodeAttrs` (`"attr": ["mullvad"]`).
3. **ACL**: esta tailnet es deny-by-default. Para usar un exit node hace falta
   el grant de `autogroup:internet`:

   ```json
   {"grants": [{"src": ["autogroup:member"], "dst": ["autogroup:internet"], "ip": ["*"]}]}
   ```

4. **App suelta de Mullvad**: si el mismo equipo la tiene, desconectala y apagá
   "Block connections without VPN", o bloquea la conexión.

## En el VPS (a mano, con sudo)

El VPS elige su exit node:

```
tailscale exit-node list                                     # nodos disponibles
sudo tailscale set --exit-node=<nombre-o-ip-del-nodo-mullvad>
```

Ojo: esto cambia la IP de salida de **todo** el tráfico del VPS, no solo el de
Google. Los logins por SSH pasan a entrar con la IP de Mullvad.

Revertir: `sudo tailscale set --exit-node=` (vuelve la IP de OVH).

## Verificar (este es el check que decide)

Un 200 significa que a Google le sirve esa salida; un 400, que no. Correrlo
varias veces: con el egress del VPS alterna 400 y 200, y un 200 aislado no
prueba que la salida sea estable:

```bash
curl -s -o /dev/null -w '%{http_code}\n' \
  -H "x-goog-api-key: $GEMINI_API_KEY" \
  -H 'Content-Type: application/json' \
  -d '{"contents":[{"parts":[{"text":"ping"}]}],"generationConfig":{"maxOutputTokens":8}}' \
  https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash:generateContent
```

Si el nodo de Mullvad también devuelve 400, el problema no es la región sino
el rango de IPs: Mullvad es hosting y Google puede rechazarlo igual. En ese
caso la salida que sirve es una residencial o WARP.

## Trampas

- **DNS**: Tailscale 1.48.3+ manda las consultas DNS al resolver de Mullvad
  dentro del túnel, no hay que configurar nada. Mullvad apagó su DNS público en
  noviembre de 2026: si el tailnet tiene `dns.mullvad.net` (194.242.2.2-9,
  2a07:e340::2-9) como nameserver global, hay que sacarlo o se pierde DNS.
- **Tailnet Lock**: si está activo, cada exit node de Mullvad hay que firmarlo
  (`tailscale lock sign <nodekey>`), o no aparece en el netmap.
- **Windows**: el cliente no muestra la lista completa de exit nodes de
  Mullvad; la lista completa se ve con `tailscale exit-node list`.
- **Sin WireGuard en el VPS**: la decisión de L17 sigue en pie. Mullvad entra
  por la cola de Tailscale, no por `wireguard-tools` en el host.
