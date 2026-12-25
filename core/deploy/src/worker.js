// El shim del Worker: traduce el `fetch` del runtime a la llamada del módulo
// wasm. Es lo único que hay en JavaScript: el protocolo MCP y el dominio
// están en Rust (D9), y el shim solo mueve los bytes y las variables.
//
// El módulo wasm se genera antes del despliegue:
//
//   cargo build --release --target wasm32-unknown-unknown   (en core/deploy/worker)
//   wasm-bindgen --target bundler --out-dir ../dist \
//       target/wasm32-unknown-unknown/release/prim_core_worker.wasm

import { mcp_responder } from "../dist/prim_core_worker.js";

// La ruta que atiende el Core: la misma que el transporte HTTP del binario.
const RUTA = "/mcp";

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    if (url.pathname !== RUTA) {
      return new Response(`solo ${RUTA}`, { status: 404 });
    }
    if (request.method !== "POST") {
      return new Response("solo POST", { status: 405 });
    }
    const cuerpo = await request.text();
    // Las variables del Worker: el DSN es una variable y el token es un
    // secreto (nunca va en el repositorio ni en el receipt).
    const respuesta = await mcp_responder(
      cuerpo,
      env.PRIM_DOCS_DSN || "",
      env.PRIM_DOCS_TOKEN || "",
    );
    if (respuesta === "") {
      // Una notificación no se respuesta: se acusa recibo.
      return new Response(null, { status: 202 });
    }
    return new Response(respuesta, {
      headers: { "content-type": "application/json" },
    });
  },
};
