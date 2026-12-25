//! Prim Core: la lógica de dominio de Prim, sin el harness ni los agentes.
//!
//! Acá vive lo que Prim sabe y puede hacer: la base de datos, los esquemas,
//! los tickets, el roster, el conocimiento —los documentos—, la memoria
//! compartida y la traza de peticiones. Las interfaces —el CLI, y más adelante
//! el MCP y el HTTP— lo invocan: ninguna reimplementa la lógica.
//!
//! El Core no depende del runtime, del protocolo ni de la memoria: se puede
//! usar sin un LLM.
//!
//! `config` es la capa de la empresa: su configuracion (los roles, los
//! equipos, los proyectos y el tema visual), leida y validada contra las
//! garantias del canon.

// La extracción de los documentos (AnyDoc) es parte del dominio: la reexporta
// el Core para que las interfaces no dependan de ella.
#[cfg(not(target_arch = "wasm32"))]
pub use anydoc;

// En el Worker no hay sistema de archivos: no hay documento que extraer. El
// dominio llama a `anydoc::to_markdown` siempre, asi que el modulo existe con
// la misma forma y dice, en vez de dejar al llamador con una surprise.
#[cfg(target_arch = "wasm32")]
pub mod anydoc {
    /// El error de la extracción en el Worker: no hay archivos.
    #[derive(Debug)]
    pub struct Error;

    impl std::fmt::Display for Error {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("en el Worker no hay archivos: la extracción de documentos no aplica")
        }
    }

    impl std::error::Error for Error {}

    /// La extracción de un documento: en el Worker no hay de donde.
    pub fn to_markdown(_path: impl AsRef<std::path::Path>) -> Result<String, Error> {
        Err(Error)
    }
}

pub mod api;
pub mod config;
pub mod domain;

// ---------------------------------------------------------------------------
// El executor del binario nativo.
// ---------------------------------------------------------------------------

/// El executor mínimo del binario nativo: una tarea y un hilo.
///
/// El dominio es asíncrono —el runtime del Worker no tiene I/O síncrono—, pero
/// el binario nativo es secuencial: una petición, una respuesta. Este es el
/// runtime que la sostiene: un hilo que espera y se deja despertar.
///
/// No hay runtime externo: son `std` y un candado. El Worker no lo usa —allá
/// el runtime es el del JavaScript— y por eso vive fuera de `wasm32`.
#[cfg(not(target_arch = "wasm32"))]
pub fn bloquear<T>(futuro: impl std::future::Future<Output = T>) -> T {
    use std::sync::{Arc, Condvar, Mutex};
    use std::task::{Context, Poll, Wake, Waker};

    /// El despertador: un candado y una señal.
    struct Despertador {
        /// Si hay que despertar al hilo.
        listo: Mutex<bool>,
        /// La señal.
        aviso: Condvar,
    }

    impl Wake for Despertador {
        fn wake(self: Arc<Self>) {
            self.wake_by_ref();
        }

        fn wake_by_ref(self: &Arc<Self>) {
            let mut listo = self.listo.lock().expect("el candado del despertador");
            *listo = true;
            self.aviso.notify_one();
        }
    }

    let despertador = Arc::new(Despertador {
        listo: Mutex::new(false),
        aviso: Condvar::new(),
    });
    let waker = Waker::from(Arc::clone(&despertador));
    let mut contexto = Context::from_waker(&waker);
    let mut futuro = std::pin::pin!(futuro);
    loop {
        match futuro.as_mut().poll(&mut contexto) {
            Poll::Ready(valor) => return valor,
            Poll::Pending => {
                let mut listo = despertador
                    .listo
                    .lock()
                    .expect("el candado del despertador");
                while !*listo {
                    listo = despertador
                        .aviso
                        .wait(listo)
                        .expect("el candado del despertador");
                }
                *listo = false;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// El puente con el runtime del Worker.
// ---------------------------------------------------------------------------

/// La promesa de JavaScript de un futuro: el puente del Worker.
///
/// El shim del Worker (`core/deploy/src/worker.js`) espera esta promesa: el
/// dispatcher es asíncrono y su respuesta sale cuando termina.
#[cfg(target_arch = "wasm32")]
pub use wasm_bindgen_futures::future_to_promise;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use std::future::Future;
    use std::pin::Pin;
    use std::task::{Context, Poll};

    /// Un futuro que primero dice "todavia no" y se deja despertar.
    struct Turno {
        /// Si ya dio su turno.
        listo: bool,
    }

    impl Future for Turno {
        type Output = u32;

        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<u32> {
            if self.listo {
                return Poll::Ready(7);
            }
            self.listo = true;
            // Se despierta a si mismo: el executor tiene que volver a preguntar.
            cx.waker().wake_by_ref();
            Poll::Pending
        }
    }

    /// El executor devuelve el valor de un futuro que ya esta listo.
    #[test]
    fn el_executor_devuelve_el_valor_del_futuro() {
        assert_eq!(bloquear(async { 1 + 1 }), 2);
    }

    /// El executor espera a un futuro que todavia no esta y se deja despertar.
    #[test]
    fn el_executor_espera_a_un_futuro_que_se_despierta() {
        assert_eq!(bloquear(Turno { listo: false }), 7);
    }
}
