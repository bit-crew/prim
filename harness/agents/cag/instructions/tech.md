---
inclusion: always
name: technology-stack
description: Paradigmas, stack y herramientas usadas en este workspace.
---

# Technology Stack

## Paradigmas Recomendados

| Lenguaje   | Primera eleccion | Segunda eleccion | Tercera eleccion | Evitar como enfoque principal                   |
| ---------- | ---------------- | ---------------- | ---------------- | ----------------------------------------------- |
| **Rust**   | Funcional        | Data-Oriented    | Imperativo       | OOP tradicional, abstracciones innecesarias     |
| **Go**     | Procedimental    | Event-Driven     | Data-Oriented    | OOP jerarquico, abstracciones excesivas         |
| **Python** | Funcional        | Vectorial        | Data-Oriented    | OOP excesivo, procesamiento elemento a elemento |

- **Rust**: Funcional + Data-Oriented. Zero-copy, Borrowing en lugar de clonar,
  Streaming, SIMD, Async para I/O.
- **Go**: Procedimental + Event-Driven. Goroutines limitadas, Channels cuando
  aporten valor, Backpressure, Streaming.
- **Python**: Funcional + Vectorial (NumPy, Polars, PyArrow). Evitar loops Python
  para procesamiento masivo, usar Arrow, Generadores para streaming, AsyncIO.

## Modelos de Procesamiento transversales

- Streaming / Pipeline: Grandes volumenes sin cargar todo en memoria.
- Event-Driven: APIs, workers y procesamiento asincrono.
- Vectorized / Array Programming: Procesamiento masivo de datos.
- Functional Core, Imperative Shell: Logica sencilla, testeable y pocos efectos
  secundarios.

## Conclusion

Functional Programming + Data-Oriented Design + Streaming + Event-Driven, con
programacion imperativa unicamente donde los efectos secundarios y el control de
ejecucion lo requieran. No necesitas una arquitectura sofisticada. Necesitas una
arquitectura pequena, eficiente, predecible y que un agente pueda entender y
modificar sin reconstruir diez capas.
