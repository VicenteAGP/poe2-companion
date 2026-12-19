# PoE 2 Companion

Companion de escritorio para **Path of Exile 2**, escrito en Rust con [egui](https://github.com/emilk/egui). Consulta la economía, calcula costes, lleva el progreso de tus personajes y busca objetos únicos, todo en una ventana con tema oscuro arcano.

> Proyecto no oficial y sin relación con Grinding Gear Games.

## Funciones

- **Economía**: precios de divisas, fragmentos, esencias, runas, núcleos de alma y más por liga, con búsqueda, selector de unidad (Divine, Exalted, Chaos…) y tendencia de 7 días.
- **Calculadora**: conversor entre divisas y estimación del coste de un crafteo repetido (intentos esperados y con 90 % de seguridad).
- **Checklist**: objetivos por personaje con barra de progreso, guardados en local (`%LOCALAPPDATA%\poe2-companion\checklist.json`).
- **Buscador**: objetos únicos (armas, armaduras, accesorios, frascos, joyas, reliquias, tablillas…) por nombre, base o modificador, con su precio.

## Datos

Los precios salen de la API pública de economía de [poe.ninja](https://poe.ninja/docs/api), usada según sus pautas:

- User-Agent descriptivo y sin uso de endpoints internos (builds, perfiles).
- Caché local de 10 minutos; si no hay conexión se usan los últimos datos guardados.
- No se usa `POESESSID`, ni la API de comercio, ni se lee ningún archivo del juego.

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
| `app.rs` | Interfaz egui |

Desarrollado por VicenteAGP con la ayuda de Claude Code. Datos: [poe.ninja](https://poe.ninja).

## Licencia

[MIT](LICENSE)
