# CRUD de Publicaciones en Rust (NoSQL embebida, 4 tablas)

Aplicación web autocontenida con **CRUD completo** (crear, listar, ver, editar y
eliminar publicaciones) escrita en **Rust** con:

- **Axum**: framework web ligero y estándar.
- **redb**: base de datos NoSQL embebida (clave-valor) con **4 tablas**. Cada
  registro se guarda como documento JSON (`serde` + `serde_json`) en el archivo
  local `datos.redb`, que se crea automáticamente al arrancar **y se rellena
  con datos de ejemplo** si está vacío.
- **Tera**: motor de plantillas con layout base y parciales
  (`header.html`, `nav.html`, `footer.html`).
- **Visor de tablas** en la ruta `/tablas`: muestra el contenido JSON de las
  4 tablas dentro de la propia aplicación.

Cero configuración externa: sin MongoDB/Redis, sin Docker, sin `.env`, sin
puertos ni claves API. Todo funciona al ejecutar `cargo run`.

## Requisitos

- Rust 1.75 o superior: https://rustup.rs

## Ejecución

```bash
cargo run
```

Abre http://localhost:3000 en el navegador. El visor de las 4 tablas está en
http://localhost:3000/tablas.

Notas:

- Ejecuta el comando desde la raíz del proyecto (donde está `Cargo.toml`),
  para que el programa encuentre las carpetas `templates/` y `static/`.
- Opcionalmente puedes cambiar el puerto con la variable `PUERTO`
  (por defecto usa 3000): `PUERTO=8080 cargo run`.
- Para restablecer la aplicación con sus datos de ejemplo, borra el archivo
  `datos.redb` y vuelve a arrancar.
- Si tenías la versión anterior (1 tabla), borra `datos.redb`: el esquema
  cambió a 4 tablas.

## Las 4 tablas (dónde están y qué contienen)

**Dónde están definidas:** en `src/bd.rs`, como constantes `TableDefinition`.

**Dónde viven físicamente:** dentro del archivo `datos.redb` (raíz del
proyecto, formato binario de redb; no es editable a mano).

**Dónde verlas:** en la aplicación, ruta `/tablas` (visor con los documentos
JSON de cada tabla y sus contadores de registros).

| Tabla | Constante | Campos del documento | Referencias |
|---|---|---|---|
| `usuarios` | `TABLA_USUARIOS` | `id`, `nombre`, `email`, `fecha_registro` | — |
| `etiquetas` | `TABLA_ETIQUETAS` | `id`, `nombre`, `descripcion` | — |
| `publicaciones` | `TABLA_PUBLICACIONES` | `id`, `id_usuario`, `id_etiqueta`, `titulo`, `contenido`, `fecha_creacion`, `fecha_actualizacion` | → `usuarios`, `etiquetas` |
| `comentarios` | `TABLA_COMENTARIOS` | `id`, `id_publicacion`, `id_usuario`, `texto`, `fecha_creacion` | → `publicaciones`, `usuarios` |

Datos de ejemplo que se siembran al primer arranque:

- `usuarios`: 3 registros (Ana Torres, Beto Ruiz, Carla Méndez) — ids `u1`..`u3`
- `etiquetas`: 4 registros (Rust, Bases de datos, Web, Tutoriales) — ids `e1`..`e4`
- `publicaciones`: 4 registros — ids `p1`..`p4`
- `comentarios`: 4 registros — ids `c1`..`c4`

Las relaciones son referencias lógicas por id entre documentos. Al eliminar
una publicación se borran en cascada sus comentarios (misma transacción).

## Rutas

| Acción                          | Método | Ruta                            |
|---------------------------------|--------|---------------------------------|
| Listar publicaciones            | GET    | `/`                             |
| Ver detalle con comentarios     | GET    | `/publicaciones/{id}`           |
| Formulario de creación          | GET    | `/publicaciones/nueva`          |
| Crear (envío del formulario)    | POST   | `/publicaciones`                |
| Formulario de edición           | GET    | `/publicaciones/{id}/editar`    |
| Actualizar (envío del form.)    | POST   | `/publicaciones/{id}/editar`    |
| Eliminar (cascada comentarios)  | POST   | `/publicaciones/{id}/eliminar`  |
| Crear comentario                | POST   | `/publicaciones/{id}/comentarios` |
| Eliminar comentario             | POST   | `/comentarios/{id}/eliminar`    |
| **Visor de las 4 tablas**       | GET    | `/tablas`                       |

## Estructura del proyecto

```
.
├── Cargo.toml
├── src/
│   ├── main.rs      # arranque, estado compartido, registro de rutas
│   ├── modelos.rs   # Usuario, Etiqueta, Publicacion, Comentario (JSON con serde)
│   ├── bd.rs        # las 4 tablas redb + siembra de datos + CRUD + cascada
│   └── rutas.rs     # manejadores HTTP + vistas enriquecidas + visor de tablas
├── templates/
│   ├── base.html    # layout principal (bloques + includes)
│   ├── header.html  # parcial: encabezado del sitio
│   ├── nav.html     # parcial: navegación
│   ├── footer.html  # parcial: pie de página
│   ├── index.html   # vista: listado de publicaciones
│   ├── detalle.html # vista: detalle + comentarios
│   ├── nueva.html   # vista: formulario de creación
│   ├── editar.html  # vista: formulario de edición
│   └── tablas.html  # vista: visor de las 4 tablas de la base de datos
└── static/
    └── estilos.css  # estilos mínimos (sin dependencias externas)
```

## Cómo persisten los datos

`redb` guarda los documentos en `datos.redb` (formato binario propio, propiedad
de la librería). Cada operación de crear, editar y eliminar se realiza dentro
de una transacción (`begin_write` + `commit`), por lo que los cambios quedan
persistidos aunque se reinicie el programa.
