# PoE 2 Companion

Companion de escritorio para **Path of Exile 2**, escrito en Rust con [egui](https://github.com/emilk/egui). Consulta la economía, calcula costes, planifica tu árbol de pasivas, lleva el progreso de tus personajes y busca objetos únicos, todo en una ventana con tema oscuro arcano.

> Proyecto no oficial y sin relación con Grinding Gear Games.

## Funciones

- **Economía**: precios de divisas, fragmentos, esencias, runas, núcleos de alma y más por liga, con búsqueda, selector de unidad (Divine, Exalted, Chaos…) y tendencia de 7 días.
- **Calculadora**: conversor entre divisas y estimación del coste de un crafteo repetido (intentos esperados y con 90 % de seguridad).
- **Checklist**: objetivos por personaje con barra de progreso, guardados en local (`%LOCALAPPDATA%\poe2-companion\checklist.json`).
- **Árbol de pasivas**: visor y planificador del árbol completo (5 592 nodos). Arrastra para moverte, rueda para hacer zoom, clic para asignar el camino más corto hasta un nodo o quitarlo (se liberan los nodos que queden desconectados). Elige clase, busca nodos por nombre o estadística, ve el resumen de estadísticas y guarda/carga builds en `%LOCALAPPDATA%\poe2-companion\builds`.
- **Build y filtro**: elige un build guardado, añade los objetos únicos que buscas (con precio y coste total), equipa objetos en cada hueco (un único de poe.ninja con sus modificadores, o el texto de un objeto copiado con Ctrl+C en el juego) y mira los atributos y las estadísticas sumadas de árbol + equipo (p. ej. «+85 to maximum Life» en vez de líneas repetidas). Genera un **filtro de botín** (`.filter`) que resalta en el juego esos únicos, las divisas valiosas y las bases de armadura de tus atributos. Se guarda en `Documentos\My Games\Path of Exile 2` si existe (si no, en `%LOCALAPPDATA%\poe2-companion\filters`); actívalo en el juego en Opciones › Juego › Filtro de botín y pulsa Recargar.
- **Buscador**: objetos únicos (armas, armaduras, accesorios, frascos, joyas, reliquias, tablillas…) por nombre, base o modificador, con su precio.

## Datos

El árbol de pasivas usa el [export oficial de GGG](https://github.com/grindinggear/poe2-skilltree-export), recortado a `assets/tree.json` (se regenera con `cargo run --example trim_tree -- data.json assets/tree.json`). No se modelan aún las restricciones de ascendencias, las opciones múltiples ni los puntos máximos.

Los precios salen de la API pública de economía de [poe.ninja](https://poe.ninja/docs/api), usada según sus pautas:

- User-Agent descriptivo y sin uso de endpoints internos (builds, perfiles).
- Caché local de 10 minutos; si no hay conexión se usan los últimos datos guardados.
- No se usa `POESESSID`, ni la API de comercio, ni se lee ningún archivo ni la memoria del juego. El resaltado en el juego se hace solo con filtros de botín, la vía oficial. Los filtros usan nombres en inglés (cliente del juego en inglés).

poe.ninja no garantiza la estabilidad de estos endpoints, así que pueden cambiar sin aviso.

## Uso

Descarga `poe2-companion.exe` desde [Releases](../../releases) y ejecútalo. No necesita claves ni instalación.

### Compilar desde el código

Requiere [Rust](https://rustup.rs/).

```powershell
cargo run --release
```

### Tests

```powershell
cargo test
cargo clippy --all-targets -- -D warnings
```

## Estructura

| Módulo | Contenido |
| --- | --- |
| `api.rs` | Cliente de poe.ninja con caché y categorías |
| `models.rs` | Modelos de respuesta y limpieza del marcado de modificadores |
| `calc.rs` | Tabla de precios, conversión y costes de crafteo |
| `checklist.rs` | Personajes, tareas y guardado en JSON |
| `cache.rs` | Caché en disco con caducidad |
| `tree.rs` | Grafo del árbol de pasivas, caminos y búsqueda |
| `planner.rs` | Asignar/quitar nodos, contadores y builds guardados (con únicos y notas) |
| `gear.rs` | Huecos de equipo y lectura del texto de objetos copiados |
| `stats.rs` | Suma de estadísticas del árbol y atributos totales |
| `filter.rs` | Generador de filtros de botín |
| `app.rs`, `tree_view.rs`, `build_view.rs` | Interfaz egui |

Desarrollado por VicenteAGP con la ayuda de Claude Code. Datos: [poe.ninja](https://poe.ninja) y [GGG](https://github.com/grindinggear/poe2-skilltree-export).

## Licencia

[MIT](LICENSE)
