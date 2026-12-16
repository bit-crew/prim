# Exit node — el VPS enruta el tráfico del tailnet

Un exit node es un nodo de la tailnet al que los demás dispositivos mandan
su tráfico de internet. El VPS sirve: sale a internet con su IP pública
(149.56.110.211) en vez de la del celular.

## Qué aplica el rig

`rig/vps/harden-vps.sh` (lo corre `prim install rig` como root) deja dos
piezas:

| Pieza | Dónde | Qué hace |
|---|---|---|
| IP forwarding | `/etc/sysctl.d/99-tailscale.conf` | `net.ipv4.ip_forward = 1` y `net.ipv6.conf.all.forwarding = 1` |
| Anuncio | preferencia de tailscale | `tailscale set --advertise-exit-node` (rutas `0.0.0.0/0` y `::/0`) |

El archivo de sysctl sobrevive los reboots (lo lee `systemd-sysctl` al
arrancar). Ojo: en este host **no está el binario `sysctl`** (no hay procps),
así que el script escribe `/proc/sys/...` directamente, que es exactamente lo
que hace `sysctl -p`.

A mano:

```bash
sudo ./rig/vps/harden-vps.sh --exit-node   # solo el exit node
sudo ./rig/vps/harden-vps.sh --status      # estado: forwarding + anuncio
```

## Los dos pasos manuales (consola de tailscale)

1. **Aprobar el exit node**: en la consola, Machines → `vps-5b97e949` → Edit
   route settings → *Use as exit node*. Sin ese paso el nodo anuncia las
   rutas pero la consola no lo aprueba.
2. **Permitir el uso en la ACL**: por defecto cualquier usuario del tailnet
   puede usar un exit node, pero **esta tailnet tiene una ACL custom
   (deny-by-default)**, así que hay que agregar el destino `autogroup:internet`:

```json
{
  "grants": [
    { "src": ["autogroup:member"], "dst": ["autogroup:internet"], "ip": ["*"] }
  ]
}
```

(o con `acls`: `{"action": "accept", "src": ["autogroup:member"], "dst": ["autogroup:internet:*"]}`).

Sin ese grant, los dispositivos que elijan el exit node no salen a internet.

## Notas

- El tráfico sale con la IP pública del VPS: consume su ancho de banda y su
  cuota. Para un uso pesado, un exit node en un equipo de escritorio es mejor.
- El firewall del rig no interfiere: la tabla `vps_hardening` filtra **input**;
  el reenvío lo maneja la cadena `ts-forward` de tailscale, que acepta el
  tráfico marcado del exit node.
- El auto-revert de 120s de `harden-vps.sh` no toca esta pieza: un exit node
  no puede dejarte afuera del host.

## Revertir

```bash
sudo tailscale set --advertise-exit-node=false
sudo rm /etc/sysctl.d/99-tailscale.conf
printf '0' | sudo tee /proc/sys/net/ipv4/ip_forward
printf '0' | sudo tee /proc/sys/net/ipv6/conf/all/forwarding
```
