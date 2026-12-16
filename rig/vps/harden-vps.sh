#!/bin/sh
# harden-vps - general host hardening owned by prim (the VPS-wide config).
#
# Idempotent. Applies and owns four host-level baseline pieces:
#   1. A 2G emergency swapfile (/swapfile, vm.swappiness=10). The VPS has
#      3.7G RAM and ~1.3G free with agents running; without swap the OOM
#      killer shoots random processes during login peaks.
#   2. An nftables input filter that only allows lo, established/related,
#      ICMP/ICMPv6, TCP 22 (ssh) and the mosh UDP range 60000-60010 (only
#      from tailscale0, see rig/vps/mosh.md). Everything else inbound is
#      dropped. TCP 22 is the ONLY port this host exposes to the Internet:
#      it stays open because the VPS is reached from outside the tailnet,
#      and sshd itself is locked down to key-or-password (see 3). Every
#      other port (SMB 445, the mosh UDP range, whatever an app adds) is
#      reachable only through tailscale0, so a tailnet outage leaves SSH
#      working and takes the rest down with it.
#      Service-specific ports are owned by their stacks: e.g. gt's
#      WorkSpaces web client opens its own tcp 8443 allow inside this table
#      (its activate.sh + unit re-add it after every re-apply/reboot).
#      Application-owned ports live in /etc/nftables.d/prim-ext/*.nft (one
#      file per stack, e.g. files' SMB 445): plain nft statements applied
#      AFTER the baseline, so an app rule survives every re-apply.
#      Docker's own tables are NOT flushed.
#   3. An sshd drop-in (/etc/ssh/sshd_config.d/00-prim-hardening.conf,
#      from rig/vps/sshd-hardening.conf): port 22 accepts a public key OR
#      user + password, and nothing else (no keyboard-interactive, no root,
#      only the 'debian' account). The name sorts before 50-cloud-init.conf
#      on purpose: OpenSSH keeps the first value it obtains for a keyword
#      and the Include sits at the top of sshd_config, so cloud-init's
#      "PasswordAuthentication yes" would otherwise win.
#   4. The tailscale exit node: IP forwarding (/etc/sysctl.d/99-tailscale.conf)
#      plus the advertisement (`tailscale set --advertise-exit-node`), so the
#      tailnet can route its traffic through this host. The forwarding file
#      survives reboots (systemd-sysctl reads it at boot); the advertisement
#      is a preference tailscale keeps. The auto-revert does NOT touch this
#      piece: an exit node cannot lock the owner out of the host.
#
# Usage (root):
#   harden-vps              swap + firewall + exit node with a 120s auto-revert timer
#   harden-vps --confirm    verify passed: cancel the revert timer and keep
#                           the ruleset applied (re-applying is idempotent)
#   harden-vps --exit-node  only the exit node (no firewall, no sshd)
#   harden-vps --status     show current state
set -eu

# The rig installs this as part of `prim install rig` (prim runs it with
# sudo) and by hand as `sudo ./rig/vps/harden-vps.sh`. Root is required:
# it owns /etc, the nftables table and the sshd drop-in.
[ "$(id -u)" = "0" ] || {
    echo "[harden-vps] needs root (sudo)" >&2
    exit 1
}

SWAP_FILE=/swapfile
SWAP_SIZE_MB=2048
NFT_TABLE=vps_hardening
NFT_RULES_FILE=/etc/nftables.d/${NFT_TABLE}.nft
NFT_EXT_DIR=/etc/nftables.d/prim-ext
REVERT_UNIT=vps-hardening-revert.timer
ALLOW_TCP_PORTS="22"   # the only port open to the Internet; the rest is tailscale0-only
MOSH_IFACE="tailscale0"
MOSH_UDP_RANGE="60000-60010"
SSHD_DROPIN_SRC="$(dirname "$0")/sshd-hardening.conf"
SSHD_DROPIN_URL="https://raw.githubusercontent.com/bit-crew/prim/main/rig/vps/sshd-hardening.conf"
SSHD_DROPIN_DST="/etc/ssh/sshd_config.d/00-prim-hardening.conf"
SYSCTL_TAILSCALE_FILE=/etc/sysctl.d/99-tailscale.conf

# The drop-in content, from wherever this script can reach it: the repo
# copy when it runs from a checkout, the rig's own source of truth when it
# is piped in by `prim install rig` (there $0 is "sh" and there is no
# sibling file).
load_sshd_dropin() {
    if [ -f "${SSHD_DROPIN_SRC}" ]; then
        cat "${SSHD_DROPIN_SRC}"
        return 0
    fi
    curl -4 -fsSL "${SSHD_DROPIN_URL}" 2>/dev/null
}

say() { echo "[harden-vps] $*"; }

ruleset() {
    cat <<EOF
table inet ${NFT_TABLE} {
    chain input {
        type filter hook input priority filter; policy accept;
        iif "lo" accept
        ct state established,related accept
        meta l4proto icmp accept
        meta l4proto ipv6-icmp accept
        meta l4proto tcp th dport { ${ALLOW_TCP_PORTS} } accept
        iifname "${MOSH_IFACE}" udp dport ${MOSH_UDP_RANGE} accept
        drop
    }
}
EOF
}

ensure_swap() {
    if swapon --noheadings 2>/dev/null | grep -q "${SWAP_FILE}"; then
        say "swap: already active"
    else
        [ -e "${SWAP_FILE}" ] || {
            say "swap: creating ${SWAP_SIZE_MB}M ${SWAP_FILE}"
            fallocate -l "${SWAP_SIZE_MB}M" "${SWAP_FILE}"
            chmod 600 "${SWAP_FILE}"
            mkswap "${SWAP_FILE}" >/dev/null
        }
        swapon "${SWAP_FILE}"
        say "swap: activated"
    fi
    grep -q "^${SWAP_FILE} " /etc/fstab || \
        echo "${SWAP_FILE} none swap sw 0 0" >> /etc/fstab
    if ! grep -rqs '^vm.swappiness' /etc/sysctl.d/; then
        echo 'vm.swappiness=10' > /etc/sysctl.d/99-swap.conf
        sysctl -w vm.swappiness=10 >/dev/null
    fi
}

ensure_firewall() {
    command -v nft >/dev/null 2>&1 || {
        say "nft: installing nftables package"
        apt-get update -qq && apt-get install -y -qq nftables
    }
    mkdir -p /etc/nftables.d
    ruleset > "${NFT_RULES_FILE}"

    # Boot persistence: nftables.service loads /etc/nftables.conf; include
    # our table without flushing anything else (docker owns other tables).
    touch /etc/nftables.conf
    grep -q "${NFT_RULES_FILE}" /etc/nftables.conf || \
        echo "include \"${NFT_RULES_FILE}\"" >> /etc/nftables.conf
    systemctl enable nftables.service >/dev/null 2>&1 || true

    nft delete table inet "${NFT_TABLE}" 2>/dev/null || true
    nft -f "${NFT_RULES_FILE}"
    say "firewall: table ${NFT_TABLE} applied (lo/established/icmp + tcp ${ALLOW_TCP_PORTS} + mosh udp ${MOSH_UDP_RANGE} via ${MOSH_IFACE})"

    # Application-owned rules (one file per stack). The table was just
    # recreated, so the app rules have to be re-applied along with it.
    for frag in "${NFT_EXT_DIR}"/*.nft; do
        [ -e "$frag" ] || continue
        if nft -f "$frag"; then
            say "firewall: applied $(basename "$frag") (app rule)"
        else
            say "firewall: could not apply $(basename "$frag")"
        fi
    done
}

ensure_sshd() {
    mkdir -p /etc/ssh/sshd_config.d
    tmp="${SSHD_DROPIN_DST}.tmp"
    if ! load_sshd_dropin > "${tmp}" || [ ! -s "${tmp}" ]; then
        rm -f "${tmp}"
        say "sshd: no drop-in source (neither ${SSHD_DROPIN_SRC} nor the rig url), skipping"
        return 0
    fi
    # Keep the previous drop-in so a broken new one can be rolled back.
    cp "${SSHD_DROPIN_DST}" "${SSHD_DROPIN_DST}.bak" 2>/dev/null || true
    install -m 644 "${tmp}" "${SSHD_DROPIN_DST}"
    rm -f "${tmp}"
    # Validate BEFORE reloading: a broken drop-in must not take sshd down.
    # reload (not restart) keeps the sessions that are already open alive.
    if ! sshd -t; then
        say "sshd: config invalid, restoring the previous drop-in"
        if [ -f "${SSHD_DROPIN_DST}.bak" ]; then
            mv "${SSHD_DROPIN_DST}.bak" "${SSHD_DROPIN_DST}"
        else
            rm -f "${SSHD_DROPIN_DST}"
        fi
        return 1
    fi
    rm -f "${SSHD_DROPIN_DST}.bak"
    systemctl reload ssh 2>/dev/null || systemctl reload sshd 2>/dev/null || true
    say "sshd: puerto 22 con clave publica o usuario+password; sin root, sin teclado-interactivo, solo 'debian'"
}

ensure_exit_node() {
    # IP forwarding is the prerequisite to advertise this host as a tailscale
    # exit node: the tailnet's traffic is routed through it. The file in
    # /etc/sysctl.d survives reboots (systemd-sysctl reads it at boot).
    mkdir -p /etc/sysctl.d
    cat > "${SYSCTL_TAILSCALE_FILE}" <<'EOF'
net.ipv4.ip_forward = 1
net.ipv6.conf.all.forwarding = 1
EOF
    # Apply it now. The `sysctl` binary belongs to procps, which this host
    # does not have: writing /proc/sys is exactly what `sysctl -p` does.
    if command -v sysctl >/dev/null 2>&1; then
        sysctl -p "${SYSCTL_TAILSCALE_FILE}" >/dev/null
    else
        printf '1' > /proc/sys/net/ipv4/ip_forward
        printf '1' > /proc/sys/net/ipv6/conf/all/forwarding
    fi
    say "exit node: forwarding habilitado (${SYSCTL_TAILSCALE_FILE})"

    if ! command -v tailscale >/dev/null 2>&1; then
        say "exit node: tailscale no esta instalado; se omite el anuncio"
        return 0
    fi
    # `tailscale up` resets the preferences it does not receive, so the
    # advertisement goes AFTER the (re)connection.
    if ! tailscale status >/dev/null 2>&1; then
        if tailscale up >/dev/null 2>&1; then
            say "exit node: tailscale reconectado"
        else
            say "exit node: tailscale no se pudo conectar; se omite el anuncio"
            return 0
        fi
    fi
    if tailscale set --advertise-exit-node >/dev/null 2>&1; then
        say "exit node: anunciado (tailscale set --advertise-exit-node)"
    else
        say "exit node: no se pudo anunciar (el nodo tiene que estar conectado)"
    fi
}

exit_node_status() {
    printf 'ip_forward=%s ipv6_forwarding=%s\n' \
        "$(cat /proc/sys/net/ipv4/ip_forward 2>/dev/null || echo '?')" \
        "$(cat /proc/sys/net/ipv6/conf/all/forwarding 2>/dev/null || echo '?')"
    if command -v tailscale >/dev/null 2>&1 && \
        tailscale debug prefs 2>/dev/null | grep -q '"0\.0\.0\.0/0"'
    then
        say "exit node: anunciado (0.0.0.0/0 + ::/0)"
    else
        say "exit node: no anunciado"
    fi
}

schedule_revert() {
    systemctl stop "${REVERT_UNIT}" 2>/dev/null || true
    systemd-run --unit="${REVERT_UNIT%.timer}" --on-active=120 \
        --description="harden-vps auto-revert (ssh must still work)" \
        sh -c "nft delete table inet ${NFT_TABLE} && echo '[harden-vps] REVERTED (timer expired, not confirmed)'" \
        >/dev/null
    say "firewall: auto-revert armed in 120s"
}

case "${1:-}" in
    --confirm)
        if systemctl stop "${REVERT_UNIT}" 2>/dev/null; then
            say "revert timer cancelled"
        fi
        ensure_swap
        ensure_firewall
        ensure_sshd
        ensure_exit_node
        say "confirmed: state is persistent across reboots"
        ;;
    --status)
        swapon --show 2>/dev/null || echo "swap: none"
        nft list table inet "${NFT_TABLE}" 2>/dev/null || echo "firewall: table absent"
        exit_node_status
        ;;
    --exit-node)
        ensure_exit_node
        ;;
    *)
        ensure_swap
        ensure_firewall
        ensure_sshd
        ensure_exit_node
        schedule_revert
        say "VERIFY NOW (new ssh login + allowed ports), then run: $0 --confirm"
        ;;
esac
