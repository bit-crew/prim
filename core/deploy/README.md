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
| `PRIM_CF_ACCESS_CLIENT_ID` | El client id del service token de Access (el de las maquinas). | El panel de Access, en *Service Auth*. |
| `PRIM_CF_ACCESS_CLIENT_SECRET` | El client secret del service token. | El panel de Access, en *Service Auth*. |
| `PRIM_TURSO_API_TOKEN` | El Platform API Token de Turso. | `turso auth api-tokens mint` (siempre hay que ir a la UI). |
| `PRIM_TURSO_ORG` | La organizacion de Turso (si hay mas de una). | El panel de Turso. |
| `PRIM_DISCORD_CLIENT_ID` | El client id (Application ID) de la aplicacion de Discord que hace de IdP en Access. | El portal de Discord (*General Information*). |
| `PRIM_DISCORD_CLIENT_SECRET` | El client secret de esa misma aplicacion (el que se pega en Access). | El portal de Discord (*General Information*, *Reset secret*). |
| `PRIM_DISCORD_BOT_TOKEN` | El token del bot de Discord (este es el del bot, no el del login). | El portal de Discord. |
| `PRIM_DISCORD_GUILD_ID` | El id del servidor de Discord (el que creo la persona). | El portal de Discord (clic derecho sobre el icono). |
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
| `PRIM_MCP_TOKEN` | El service token de Cloudflare Access (el header `CF-Access-Client-Secret`): es el mismo valor que `PRIM_CF_ACCESS_CLIENT_SECRET`. |

## Que se automatiza y que no

| Componente | Lo que `prim install core` automatiza | Lo que aporta la persona |
|---|---|---|
| **Turso** | La base (`POST /v2/databases` de la Platform API) y el token de la base. | El registro de la cuenta y el Platform API Token (`turso auth api-tokens mint`): la UI hace falta siempre. |
| **Cloudflare** | El bucket de R2 (`POST /accounts/{id}/r2/buckets`), el despliegue del Worker (`wrangler deploy` con el API Token) y el secreto del token de Turso (`wrangler secret put`). | La cuenta con el correo verificado y el primer API Token (siempre hace falta la UI). El dominio propio. **El IdP de Discord en Access** (el client id y el client secret, la redirect URI, los scopes, los claims y la politica *Allow* del Worker): el panel de Access es la unica puerta. |
| **Discord** | Los canales del proyecto (`POST /guilds/{id}/channels`) y los roles. | **Crear el servidor**: el endpoint `POST /guilds` fue dado de baja (28 de julio de 2025). La aplicacion del IdP (el *Application ID* y el *Client Secret*) y autorizar al bot con su enlace OAuth. |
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
  *Allow* para las personas, con el IdP de la organizacion: **Discord**
  (la seccion siguiente).
- **La ruta por defecto no sirve**: `workers_dev = false`, porque
  `*.workers.dev` puede esquivar la politica de Access. El Worker se expone
  solo por un dominio propio.
- **Tailscale** queda para la red privada de la organizacion: los nodos, las
  ACLs y el acceso del hardware. Un Worker es una URL publica: Tailscale no
  puede ponerla detras.

## Discord como IdP de Cloudflare Access

El login de las personas al Core es **Discord**: el usuario hace "Login with
Discord" y no hay correos ni contraseñas. Lo que Access le entrega al Worker
es el **ID de usuario de Discord**, que es la clave de identidad de Prim.

**Access no tiene un IdP de Discord propio**: en la documentacion oficial de
Cloudflare, la lista de IdP de Access no incluye a Discord. El camino es el
conector **OIDC generico** apuntando al documento de descubrimiento de
Discord (`https://discord.com/.well-known/openid-configuration`), que es un
OIDC completo: `authorization_endpoint`, `token_endpoint`, `userinfo_endpoint`
y `jwks_uri`.

### 1. La aplicacion de Discord

En el [Discord Developer Portal](https://discord.com/developers/applications):

1. **New Application**: el nombre es el que ve la persona en la pantalla de
   login (algo como "Prim").
2. **General Information**: el **Application ID** es el *client id* y el
   **Client Secret** (boton *Reset secret*) es el *client secret*. Copialos:
   van al `.env.local` (`PRIM_DISCORD_CLIENT_ID` y
   `PRIM_DISCORD_CLIENT_SECRET`) y de ahi al panel de Access.
3. **OAuth2 > Redirects**: la redirect URI de la aplicacion es la de Access:

   ```txt
   https://<team-name>.cloudflareaccess.com/cdn-cgi/access/callback
   ```

   `<team-name>` es el nombre del equipo de Zero Trust: es el subdominio de
   `*.cloudflareaccess.com` (sale en la barra de direcciones del panel).

### 2. El IdP en Cloudflare Zero Trust

En el panel: **Zero Trust > Integrations > Identity providers > Add new
identity provider > OpenID Connect** (el conector generico).

| Campo | Que se pega |
|---|---|
| Client ID | el Application ID de Discord |
| Client secret | el Client Secret de Discord |
| Auth URL | `https://discord.com/api/oauth2/authorize` |
| Token URL | `https://discord.com/api/oauth2/token` |
| Certificate URL | `https://discord.com/api/oauth2/keys` |
| Scopes | `identify` y, si se quiere el correo, `email` |
| Email claim | `email` (solo si se pidio el scope `email`) |
| OIDC claims | `sub` (el ID de usuario de Discord) |

- **PKCE**: Discord anuncia `S256` en su documento de descubrimiento, asi que
  se puede activar.
- **El scope `email`**: Discord solo devuelve el correo si la cuenta lo tiene
  verificado. Sin el, el header `Cf-Access-Authenticated-User-Email` puede
  llegar vacio: por eso la identidad no es el correo, es el ID de Discord.
- **El claim `sub`**: el `sub` de Discord es el ID numerico del usuario (el
  mismo `id` que devuelve `GET /users/@me`). Declararlo en *OIDC claims* lo
  mete en el JWT de Access (dentro de `custom`) y habilita el selector
  *OIDC Claim* de las politicas.
- **El scope `openid`**: Discord no lo anuncia en su lista de scopes, pero su
  documento de descubrimiento declara `response_types_supported`,
  `userinfo_endpoint` y `jwks_uri`, o sea que habla OIDC. Si el boton *Test*
  se queja del token de id, se agrega `openid` a los scopes y se prueba otra
  vez.
- **Probarlo**: el boton **Test** del IdP muestra los claims que llegan
  (`oidc_fields`). Ahi se ve el `sub` con el ID de Discord: ese es el valor
  que tiene que llegar al Worker.

### 3. La politica de Access del Core

En la aplicacion de Access del dominio del Core (**Applications > el dominio
del Worker**):

1. Una politica **Allow**.
2. La regla **no puede ser "Everyone"**: con Discord, cualquier cuenta del
   mundo completa el login. Las opciones:
   - **OIDC Claim** (o *IdP OIDC Claim*) con el claim del IdP y el valor del
     ID de Discord de cada miembro: la lista corta de la organizacion.
   - Si la organizacion pide el scope `email`: la regla **Emails**, con los
     correos de los miembros.
3. Las maquinas entran por otra politica: **Service Auth** con el service
   token (`PRIM_CF_ACCESS_CLIENT_ID` y `PRIM_CF_ACCESS_CLIENT_SECRET`).

Lo que queda para la etapa siguiente: el Worker puede preguntarle a Discord
si el ID de la sesion es miembro del servidor (`PRIM_DISCORD_GUILD_ID` y el
token del bot), con lo que la regla se sostiene sola y no hay que mantener a
mano una lista de IDs.

## Como viaja la identidad al Worker

Access mete en la peticion que llega al Worker:

| Header | Que es |
|---|---|
| `Cf-Access-Authenticated-User-Email` | El correo con el que se logueo la persona (con Discord puede venir vacio). |
| `Cf-Access-Jwt-Assertion` | El JWT de Access (RS256): `aud` (el AUD tag de la aplicacion), `iss` (el equipo de Access), `exp`, `sub` (el usuario) y `custom` (los claims OIDC que declaro el IdP: el ID de Discord). |
| `CF_Authorization` | El mismo JWT, en la cookie, cuando la peticion viene de un navegador. |

El Worker tiene que **validar** el JWT, no solo ver que el header este: la
firma se verifica con las claves del equipo
(`https://<team-name>.cloudflareaccess.com/cdn-cgi/access/certs`) y hay que
mirar `aud` y `exp`. Access no es la unica puerta: `*.workers.dev` esquivaria
la politica, por eso `workers_dev = false`.

Para la identidad completa, Access tiene el endpoint
`/cdn-cgi/access/get-identity`, que devuelve el JSON de la sesion (el correo,
los claims del IdP y los grupos). Como el origen es el Worker, ese path lo
sirve el propio Worker.

## `prim install core`

El instalador hace, en este orden, lo que se puede hacer con las API:

| # | Que hace | Que escribe en el `.env.local` |
|---|---|---|
| 0 | Instala el binario del Core (`prim-mcp`), sin el cual no hay quien lea la configuracion ni imprima el paquete de conexion. | — |
| 1 | Crea la base de Turso (`POST /v2/databases`) y su token. | `PRIM_DOCS_DSN`, `PRIM_DOCS_TOKEN` |
| 2 | Crea el bucket de R2 (`POST /accounts/{id}/r2/buckets`). | — |
| 3 | Despliega el Worker (`wrangler deploy`) y deja el token de Turso como secreto (`wrangler secret put`). | `PRIM_MCP_URL` |
| 4 | Crea los canales del proyecto en Discord (`POST /guilds/{id}/channels`) y sus roles, con los nombres del `.env.local` (`PRIM_DISCORD_CHANNELS`) o los que dice el Core. | — (los nombres se leen) |
| 5 | Crea la auth key de Tailscale. | `PRIM_TAILSCALE_AUTH_KEY` |
| 6 | Copia el service token de Access al paquete de conexion del MCP. | `PRIM_MCP_TOKEN` |

Es **idempotente**: lo que ya existe se reutiliza. Al final imprime el
paquete de conexion del MCP (la URL y el token) y los **pasos manuales** que
quedaron: lo que la API no puede hacer (crear cuentas, crear el servidor de
Discord, el primer token de cada proveedor, el service token de Access).
Escribe un *receipt* con lo que escribio, para que `prim uninstall core` lo
saque.

Lo que el instalador todavia **no** lista entre sus pasos manuales es el IdP de
Discord en Access (la seccion "Discord como IdP de Cloudflare Access" de este
documento): esa correccion es del CLI, no de este documento.

Lo que el Core necesita de la configuracion esta en la tabla de arriba: las
variables de la organizacion las aporta la persona (las de la UI de cada
proveedor) y el instalador agrega las que puede resolver solo (la base, la
URL del Worker, la auth key). El Core no lee el `.env.local` del IdP: el
`PRIM_DISCORD_CLIENT_ID` y el `PRIM_DISCORD_CLIENT_SECRET` quedan ahi para
tener la trazabilidad de lo que se configuro en Access, y el login no usa un
token: el token del bot (`PRIM_DISCORD_BOT_TOKEN`) es para el bot, no para el
login.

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
