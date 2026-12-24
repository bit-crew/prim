# El despliegue del Core: el Worker, la base y el resto

Acá vive lo que despliega la instancia del Core de una organización: el
Worker (Cloudflare), la base (Turso), el bucket (R2), el servidor de Discord
y el tailnet (Tailscale). `prim install core` automatiza lo que se puede
automatizar y deja anotado, paso por paso, lo que no.

## Que hay aqui

| Archivo | Que es |
|---|---|
| `wrangler.toml` | La configuracion del Worker: el nombre, el punto de entrada, la compatibilidad, `workers_dev = false` y el binding de R2. |
| `src/worker.js` | El shim: traduce el `fetch` del runtime a la llamada del modulo wasm. Es lo unico que hay en JavaScript (D9). |
| `worker/` | El crate del modulo wasm: el adaptador de la plataforma. El nucleo del protocolo y del dominio esta en `prim-core`. |

## Que necesita la organizacion

Esto es lo que la persona tiene que tener antes de que `prim install core`
pueda hacer su trabajo. Va en el `.env.local` de la organizacion
(`~/work/<org>/.env.local`, permisos 0600):

| Variable | Que es | De donde sale |
|---|---|---|
| `PRIM_CF_ACCOUNT_ID` | La cuenta de Cloudflare (el id de la cuenta, no el del Worker). | El panel de Cloudflare. |
| `PRIM_CF_API_TOKEN` | El API Token de Cloudflare (permisos: Workers Scripts, R2 Storage, Workers Routes, Access: Apps and Policies). | El panel, en el primer token siempre hay que ir a la UI. |
| `PRIM_CF_WORKER_DOMAIN` | El dominio propio del Core (el del Worker). | El dominio de la organizacion. |
| `PRIM_TURSO_API_TOKEN` | El Platform API Token de Turso. | `turso auth api-tokens mint` (siempre hay que ir a la UI). |
| `PRIM_TURSO_ORG` | La organizacion de Turso (si hay mas de una). | El panel de Turso. |
| `PRIM_DISCORD_BOT_TOKEN` | El token del bot de Discord. | El portal de Discord. |
| `PRIM_DISCORD_GUILD_ID` | El id del servidor de Discord. | El portal de Discord (clic derecho sobre el icono). |
| `PRIM_TAILSCALE_OAUTH_CLIENT_ID` | El client id del OAuth client de Tailscale. | El panel de Tailscale (Settings → OAuth clients). |
| `PRIM_TAILSCALE_OAUTH_CLIENT_SECRET` | El client secret del OAuth client. | El panel de Tailscale. |
| `PRIM_TAILSCALE_TAILNET` | El tailnet donde va la organizacion. | El panel de Tailscale. |

Lo que el Core necesita en su ambiente (lo escribe el instalador, en el
`.env.local` y como secreto del Worker):

| Variable | Que es |
|---|---|
| `PRIM_DOCS_DSN` | El DSN de Turso: `libsql://<base>.turso.io`. |
| `PRIM_DOCS_TOKEN` | El token de la base de Turso (de escritura). |
| `PRIM_MCP_URL` | La URL del endpoint del Core: `https://<dominio>/mcp`. |
| `PRIM_MCP_TOKEN` | El service token de Cloudflare Access (el header `CF-Access-Client-Secret`). |

## Que se automatiza y que no

| Componente | Lo que `prim install core` automatiza | Lo que aporta la persona |
|---|---|---|
| **Turso** | La base (`POST /v2/databases` de la Platform API) y el token de la base. | El registro de la cuenta y el Platform API Token (`turso auth api-tokens mint`): la UI hace falta siempre. |
| **Cloudflare** | El bucket de R2 (`POST /accounts/{id}/r2/buckets`), el despliegue del Worker (`wrangler deploy` con el API Token) y el secreto del token de Turso (`wrangler secret put`). | La cuenta con el correo verificado y el primer API Token (siempre hace falta la UI). El dominio propio y las politicas de Access, si la organizacion tiene un IdP que la CLI no conoce. |
| **Discord** | Los canales del proyecto (`POST /guilds/{id}/channels`) y los roles. | **Crear el servidor**: el endpoint `POST /guilds` fue dado de baja (28 de julio de 2025). Y autorizar al bot con su enlace OAuth. |
| **Tailscale** | Los sub-tailnets, las auth keys y el registro de los nodos (con el OAuth client). | La cuenta con su IdP y el OAuth client en el panel. |

Lo que el instalador no puede hacer nunca: crear cuentas de terceros. Eso
exige la verificacion de identidad del proveedor.

## Como se despliega

El instalador lo hace todo; el paso a paso, para hacerlo a mano:

```sh
# 1. El modulo wasm (el adaptador de la plataforma).
cd core/deploy/worker
cargo build --release --target wasm32-unknown-unknown
wasm-bindgen --target bundler --out-dir ../dist \
    target/wasm32-unknown-unknown/release/prim_core_worker.wasm

# 2. El despliegue, con el token de la organizacion.
cd core/deploy
CLOUDFLARE_API_TOKEN=$PRIM_CF_API_TOKEN CLOUDFLARE_ACCOUNT_ID=$PRIM_CF_ACCOUNT_ID \
  wrangler deploy --var PRIM_DOCS_DSN:$PRIM_DOCS_DSN
CLOUDFLARE_API_TOKEN=$PRIM_CF_API_TOKEN CLOUDFLARE_ACCOUNT_ID=$PRIM_CF_ACCOUNT_ID \
  wrangler secret put PRIM_DOCS_TOKEN
```

`wrangler` necesita el API Token en el ambiente, no en la linea de comandos.
El `wasm-bindgen` de la linea anterior es el CLI de `wasm-bindgen` (el paquete
`wasm-bindgen-cli`); sin el, el `.wasm` sale pero sin el pegamento de JavaScript.

## La proteccion

- **Cloudflare Access** es lo que protege el Worker: una politica de *Service
  Auth* para las maquinas (los headers `CF-Access-Client-Id` y
  `CF-Access-Client-Secret`, que van en el `.env.local`) y una politica
  *Allow* para las personas, con el IdP de la organizacion.
- **La ruta por defecto no sirve**: `workers_dev = false`, porque
  `*.workers.dev` puede esquivar la politica de Access. El Worker se expone
  solo por un dominio propio.
- **Tailscale** queda para la red privada de la organizacion: los nodos, las
  ACLs y el acceso del hardware. Un Worker es una URL publica: Tailscale no
  puede ponerla detras.

## El limite del Worker: el runtime no tiene I/O sincronico

El dominio del Core es sincrono (una operacion de ticket lee y escribe en la
base y devuelve), y el Store habla con Turso por HTTP. En el binario, ese
HTTP es `ureq` y es sincrono. En el Worker, el unico cliente HTTP es la
Fetch API del runtime, que es **asincrona**: el runtime no tiene I/O
sincronico, asi que el `Store` no puede esperar la respuesta de Turso desde
el codigo sincrono del dominio.

Por eso el cliente HTTP del Store esta atras de un trait
(`domain::store::ClienteHttp`): el binario usa `ureq` y el Worker tiene la
Fetch API (`ClienteFetch::post_async`). Lo que falta para que el Worker
sirva las operaciones que tocan la base es que el dominio sea asincrono —un
cambio en `core/src/domain/`, que es de otra etapa—.

Mientras tanto, el Worker sirve lo que no toca la base (el canon, el
manifiesto de las operaciones y el protocolo) y la organizacion puede
exponer el Core **desde una maquina del tailnet**, que es la otra forma de
D7 (la recomendacion (b) del documento de diseño):

```sh
# En la maquina de la organizacion (dentro del tailnet):
prim-mcp --http --puerto 8765
tailscale serve --bg http://127.0.0.1:8765
```

El binario ya habla MCP por HTTP (`POST /mcp`): el `tailscale serve` le
pone el TLS y lo deja solo en la red privada.
