//! Manejadores HTTP (uno por acción del CRUD) y renderizado de plantillas.
//!
//! Cada manejador extrae el estado compartido (`Arc<EstadoAplicacion>`),
//! opera sobre las tablas de la base de datos embebida y responde con HTML
//! (Tera) o con una redirección tras las acciones de escritura. Las vistas
//! enriquecidas (`PublicacionVista`, `ComentarioVista`) resuelven las
//! referencias entre tablas (autor y etiqueta) para las plantillas.

use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::{Form, Path, State};
use axum::http::StatusCode;
use axum::response::{Html, Redirect};
use serde::{Deserialize, Serialize};
use tera::Context;

use crate::bd::BaseDeDatos;
use crate::modelos::{Publicacion, Usuario};
use crate::EstadoAplicacion;

/// Vista enriquecida de una publicación: añade el nombre del autor, el de la
/// etiqueta y el total de comentarios (resueltos desde las otras tablas).
#[derive(Debug, Serialize)]
pub struct PublicacionVista {
    pub id: String,
    pub titulo: String,
    pub contenido: String,
    pub fecha_creacion: String,
    pub fecha_actualizacion: String,
    pub autor: String,
    pub etiqueta: String,
    pub total_comentarios: usize,
}

/// Vista enriquecida de un comentario: añade el nombre de su autor.
#[derive(Debug, Serialize)]
pub struct ComentarioVista {
    pub id: String,
    pub texto: String,
    pub fecha_creacion: String,
    pub autor: String,
}

/// Campos del formulario de crear/editar publicación.
#[derive(Debug, Deserialize)]
pub struct DatosPublicacion {
    pub id_usuario: String,
    pub id_etiqueta: String,
    pub titulo: String,
    pub contenido: String,
}

/// Campos del formulario de comentarios.
#[derive(Debug, Deserialize)]
pub struct DatosComentario {
    pub id_usuario: String,
    pub texto: String,
}

/// Campo oculto del formulario para eliminar un comentario.
#[derive(Debug, Deserialize)]
pub struct DatosEliminarComentario {
    pub id_publicacion: String,
}

/// Alias del error de los manejadores: código HTTP + mensaje descriptivo.
type ErrorPagina = (StatusCode, String);
type ResultadoPagina<T> = std::result::Result<T, ErrorPagina>;

// ------------------------------------------------------------------ listar

/// GET / — lista las publicaciones con su autor, etiqueta y comentarios.
pub async fn listar(
    State(estado): State<Arc<EstadoAplicacion>>,
) -> ResultadoPagina<Html<String>> {
    let publicaciones = estado
        .base_datos
        .listar_publicaciones()
        .map_err(|error| error_interno("No se pudieron leer las publicaciones", &error))?;

    let vistas = construir_vistas(&estado.base_datos, &publicaciones)?;

    let mut contexto = Context::new();
    contexto.insert("publicaciones", &vistas);
    contexto.insert("hay_publicaciones", &!vistas.is_empty());
    renderizar(&estado, "index.html", contexto)
}

// --------------------------------------------------------------------- ver

/// GET /publicaciones/{id} — detalle de la publicación con sus comentarios.
pub async fn detalle(
    State(estado): State<Arc<EstadoAplicacion>>,
    Path(id): Path<String>,
) -> ResultadoPagina<Html<String>> {
    let publicacion = buscar_publicacion_o_fallar(&estado, &id)?;

    let vistas = construir_vistas(&estado.base_datos, std::slice::from_ref(&publicacion))?;
    let vista = vistas
        .into_iter()
        .next()
        .ok_or_else(|| no_encontrada(&id))?;

    let comentarios = estado
        .base_datos
        .listar_comentarios_de(&id)
        .map_err(|error| error_interno("No se pudieron leer los comentarios", &error))?;

    let usuarios = estado
        .base_datos
        .listar_usuarios()
        .map_err(|error| error_interno("No se pudieron leer los usuarios", &error))?;

    let mapa_usuarios = mapa_de_nombres_usuarios(&usuarios);
    let vistas_comentarios: Vec<ComentarioVista> = comentarios
        .iter()
        .map(|comentario| ComentarioVista {
            id: comentario.id.clone(),
            texto: comentario.texto.clone(),
            fecha_creacion: comentario.fecha_creacion.clone(),
            autor: mapa_usuarios
                .get(&comentario.id_usuario)
                .cloned()
                .unwrap_or_else(|| String::from("Autor desconocido")),
        })
        .collect();

    let mut contexto = Context::new();
    contexto.insert("publicacion", &vista);
    contexto.insert("comentarios", &vistas_comentarios);
    contexto.insert("hay_comentarios", &!vistas_comentarios.is_empty());
    contexto.insert("usuarios", &usuarios);
    renderizar(&estado, "detalle.html", contexto)
}

// ------------------------------------------------------------------- crear

/// GET /publicaciones/nueva — formulario con los selects de usuarios y etiquetas.
pub async fn formulario_nueva(
    State(estado): State<Arc<EstadoAplicacion>>,
) -> ResultadoPagina<Html<String>> {
    let usuarios = estado
        .base_datos
        .listar_usuarios()
        .map_err(|error| error_interno("No se pudieron leer los usuarios", &error))?;
    let etiquetas = estado
        .base_datos
        .listar_etiquetas()
        .map_err(|error| error_interno("No se pudieron leer las etiquetas", &error))?;

    let mut contexto = Context::new();
    contexto.insert("usuarios", &usuarios);
    contexto.insert("etiquetas", &etiquetas);
    renderizar(&estado, "nueva.html", contexto)
}

/// POST /publicaciones — guarda la nueva publicación con sus referencias.
pub async fn crear(
    State(estado): State<Arc<EstadoAplicacion>>,
    Form(datos): Form<DatosPublicacion>,
) -> ResultadoPagina<Redirect> {
    let titulo = datos.titulo.trim().to_string();
    let contenido = datos.contenido.trim().to_string();
    if titulo.is_empty() || contenido.is_empty() {
        return Err((
            StatusCode::UNPROCESSABLE_ENTITY,
            String::from("El título y el contenido son obligatorios."),
        ));
    }

    validar_referencias(&estado.base_datos, &datos.id_usuario, &datos.id_etiqueta)?;

    estado
        .base_datos
        .insertar_publicacion(datos.id_usuario, datos.id_etiqueta, titulo, contenido)
        .map_err(|error| error_interno("No se pudo guardar la publicación", &error))?;

    Ok(Redirect::to("/"))
}

// ------------------------------------------------------------------ editar

/// GET /publicaciones/{id}/editar — formulario de edición con los datos actuales.
pub async fn formulario_editar(
    State(estado): State<Arc<EstadoAplicacion>>,
    Path(id): Path<String>,
) -> ResultadoPagina<Html<String>> {
    let publicacion = buscar_publicacion_o_fallar(&estado, &id)?;

    let usuarios = estado
        .base_datos
        .listar_usuarios()
        .map_err(|error| error_interno("No se pudieron leer los usuarios", &error))?;
    let etiquetas = estado
        .base_datos
        .listar_etiquetas()
        .map_err(|error| error_interno("No se pudieron leer las etiquetas", &error))?;

    let mut contexto = Context::new();
    contexto.insert("publicacion", &publicacion);
    contexto.insert("usuarios", &usuarios);
    contexto.insert("etiquetas", &etiquetas);
    renderizar(&estado, "editar.html", contexto)
}

/// POST /publicaciones/{id}/editar — guarda los cambios de una publicación.
pub async fn actualizar(
    State(estado): State<Arc<EstadoAplicacion>>,
    Path(id): Path<String>,
    Form(datos): Form<DatosPublicacion>,
) -> ResultadoPagina<Redirect> {
    let titulo = datos.titulo.trim().to_string();
    let contenido = datos.contenido.trim().to_string();
    if titulo.is_empty() || contenido.is_empty() {
        return Err((
            StatusCode::UNPROCESSABLE_ENTITY,
            String::from("El título y el contenido son obligatorios."),
        ));
    }

    validar_referencias(&estado.base_datos, &datos.id_usuario, &datos.id_etiqueta)?;

    let editada = estado
        .base_datos
        .actualizar_publicacion(&id, datos.id_usuario, datos.id_etiqueta, titulo, contenido)
        .map_err(|error| error_interno("No se pudo actualizar la publicación", &error))?;

    if !editada {
        return Err(no_encontrada(&id));
    }

    Ok(Redirect::to(&format!("/publicaciones/{id}")))
}

// --------------------------------------------------------------- eliminar

/// POST /publicaciones/{id}/eliminar — elimina la publicación y, en cascada,
/// sus comentarios de la tabla `comentarios`.
pub async fn eliminar(
    State(estado): State<Arc<EstadoAplicacion>>,
    Path(id): Path<String>,
) -> ResultadoPagina<Redirect> {
    let eliminada = estado
        .base_datos
        .eliminar_publicacion(&id)
        .map_err(|error| error_interno("No se pudo eliminar la publicación", &error))?;

    if !eliminada {
        return Err(no_encontrada(&id));
    }

    Ok(Redirect::to("/"))
}

// ------------------------------------------------------------- comentarios

/// POST /publicaciones/{id}/comentarios — añade un comentario a la publicación.
pub async fn crear_comentario(
    State(estado): State<Arc<EstadoAplicacion>>,
    Path(id): Path<String>,
    Form(datos): Form<DatosComentario>,
) -> ResultadoPagina<Redirect> {
    let texto = datos.texto.trim().to_string();
    if texto.is_empty() {
        return Err((
            StatusCode::UNPROCESSABLE_ENTITY,
            String::from("El comentario no puede estar vacío."),
        ));
    }

    let publicacion_existe = estado
        .base_datos
        .obtener_publicacion(&id)
        .map_err(|error| error_interno("Error al consultar la tabla publicaciones", &error))?
        .is_some();
    if !publicacion_existe {
        return Err(no_encontrada(&id));
    }

    let usuario_existe = estado
        .base_datos
        .obtener_usuario(&datos.id_usuario)
        .map_err(|error| error_interno("Error al consultar la tabla usuarios", &error))?
        .is_some();
    if !usuario_existe {
        return Err((
            StatusCode::UNPROCESSABLE_ENTITY,
            String::from("El autor del comentario no existe."),
        ));
    }

    estado
        .base_datos
        .insertar_comentario(id.clone(), datos.id_usuario, texto)
        .map_err(|error| error_interno("No se pudo guardar el comentario", &error))?;

    Ok(Redirect::to(&format!("/publicaciones/{id}")))
}

/// POST /comentarios/{id}/eliminar — elimina un comentario y vuelve al detalle.
pub async fn eliminar_comentario(
    State(estado): State<Arc<EstadoAplicacion>>,
    Path(id): Path<String>,
    Form(datos): Form<DatosEliminarComentario>,
) -> ResultadoPagina<Redirect> {
    let eliminado = estado
        .base_datos
        .eliminar_comentario(&id)
        .map_err(|error| error_interno("No se pudo eliminar el comentario", &error))?;

    if !eliminado {
        return Err((
            StatusCode::NOT_FOUND,
            String::from("No existe ningún comentario con ese identificador."),
        ));
    }

    // Si la publicación sigue existiendo, vuelve a su detalle; si no, al listado.
    let publicacion_vive = estado
        .base_datos
        .obtener_publicacion(&datos.id_publicacion)
        .unwrap_or(None)
        .is_some();

    let destino = if publicacion_vive {
        format!("/publicaciones/{}", datos.id_publicacion)
    } else {
        String::from("/")
    };

    Ok(Redirect::to(&destino))
}

// ------------------------------------------------------------------ tablas

/// GET /tablas — visor de las 4 tablas de la base de datos embebida.
pub async fn ver_tablas(
    State(estado): State<Arc<EstadoAplicacion>>,
) -> ResultadoPagina<Html<String>> {
    let usuarios = estado
        .base_datos
        .listar_usuarios()
        .map_err(|error| error_interno("No se pudo leer la tabla usuarios", &error))?;
    let etiquetas = estado
        .base_datos
        .listar_etiquetas()
        .map_err(|error| error_interno("No se pudo leer la tabla etiquetas", &error))?;
    let publicaciones = estado
        .base_datos
        .listar_publicaciones()
        .map_err(|error| error_interno("No se pudo leer la tabla publicaciones", &error))?;
    let comentarios = estado
        .base_datos
        .listar_comentarios()
        .map_err(|error| error_interno("No se pudo leer la tabla comentarios", &error))?;

    let mut contexto = Context::new();
    contexto.insert("usuarios_json", &serializar_bonito(&usuarios));
    contexto.insert("hay_usuarios", &!usuarios.is_empty());
    contexto.insert("total_usuarios", &usuarios.len());
    contexto.insert("etiquetas_json", &serializar_bonito(&etiquetas));
    contexto.insert("hay_etiquetas", &!etiquetas.is_empty());
    contexto.insert("total_etiquetas", &etiquetas.len());
    contexto.insert("publicaciones_json", &serializar_bonito(&publicaciones));
    contexto.insert("hay_publicaciones", &!publicaciones.is_empty());
    contexto.insert("total_publicaciones", &publicaciones.len());
    contexto.insert("comentarios_json", &serializar_bonito(&comentarios));
    contexto.insert("hay_comentarios", &!comentarios.is_empty());
    contexto.insert("total_comentarios", &comentarios.len());
    contexto.insert(
        "total_registros",
        &(usuarios.len() + etiquetas.len() + publicaciones.len() + comentarios.len()),
    );

    renderizar(&estado, "tablas.html", contexto)
}

// -------------------------------------------------------------- utilidades

/// Renderiza una plantilla Tera con el contexto dado.
fn renderizar(
    estado: &EstadoAplicacion,
    plantilla: &str,
    contexto: Context,
) -> ResultadoPagina<Html<String>> {
    estado
        .plantillas
        .render(plantilla, &contexto)
        .map(Html)
        .map_err(|error| error_interno("No se pudo generar la página", &error))
}

/// Construye las vistas enriquecidas resolviendo autor, etiqueta y número de
/// comentarios desde las otras tablas.
fn construir_vistas(
    base: &BaseDeDatos,
    publicaciones: &[Publicacion],
) -> ResultadoPagina<Vec<PublicacionVista>> {
    let usuarios = base
        .listar_usuarios()
        .map_err(|error| error_interno("No se pudieron leer los usuarios", &error))?;
    let etiquetas = base
        .listar_etiquetas()
        .map_err(|error| error_interno("No se pudieron leer las etiquetas", &error))?;
    let comentarios = base
        .listar_comentarios()
        .map_err(|error| error_interno("No se pudieron leer los comentarios", &error))?;

    let mapa_usuarios = mapa_de_nombres_usuarios(&usuarios);
    let mapa_etiquetas: HashMap<String, String> = etiquetas
        .iter()
        .map(|e| (e.id.clone(), e.nombre.clone()))
        .collect();

    let mut conteo: HashMap<String, usize> = HashMap::new();
    for comentario in &comentarios {
        *conteo
            .entry(comentario.id_publicacion.clone())
            .or_insert(0) += 1;
    }

    Ok(publicaciones
        .iter()
        .map(|p| PublicacionVista {
            id: p.id.clone(),
            titulo: p.titulo.clone(),
            contenido: p.contenido.clone(),
            fecha_creacion: p.fecha_creacion.clone(),
            fecha_actualizacion: p.fecha_actualizacion.clone(),
            autor: mapa_usuarios
                .get(&p.id_usuario)
                .cloned()
                .unwrap_or_else(|| String::from("Autor desconocido")),
            etiqueta: mapa_etiquetas
                .get(&p.id_etiqueta)
                .cloned()
                .unwrap_or_else(|| String::from("Sin etiqueta")),
            total_comentarios: *conteo.get(&p.id).unwrap_or(&0),
        })
        .collect())
}

/// Mapa id -> nombre para resolver autores de publicaciones y comentarios.
fn mapa_de_nombres_usuarios(usuarios: &[Usuario]) -> HashMap<String, String> {
    usuarios
        .iter()
        .map(|u| (u.id.clone(), u.nombre.clone()))
        .collect()
}

/// Serializa cada documento como JSON legible para el visor de tablas.
fn serializar_bonito<T: Serialize>(datos: &[T]) -> Vec<String> {
    datos
        .iter()
        .map(|d| {
            serde_json::to_string_pretty(d)
                .unwrap_or_else(|_| String::from("{}"))
        })
        .collect()
}

/// Busca una publicación o devuelve un error 404 listo para responder.
fn buscar_publicacion_o_fallar(
    estado: &Arc<EstadoAplicacion>,
    id: &str,
) -> ResultadoPagina<Publicacion> {
    let publicacion = estado
        .base_datos
        .obtener_publicacion(id)
        .map_err(|error| error_interno("Error al consultar la tabla publicaciones", &error))?;

    publicacion.ok_or_else(|| no_encontrada(id))
}

/// Comprueba que el usuario y la etiqueta referenciados existan en sus tablas.
fn validar_referencias(
    base: &BaseDeDatos,
    id_usuario: &str,
    id_etiqueta: &str,
) -> ResultadoPagina<()> {
    let usuario_existe = base
        .obtener_usuario(id_usuario)
        .map_err(|error| error_interno("Error al consultar la tabla usuarios", &error))?
        .is_some();
    let etiqueta_existe = base
        .obtener_etiqueta(id_etiqueta)
        .map_err(|error| error_interno("Error al consultar la tabla etiquetas", &error))?
        .is_some();

    if !usuario_existe || !etiqueta_existe {
        return Err((
            StatusCode::UNPROCESSABLE_ENTITY,
            String::from("El autor o la etiqueta seleccionados no existen en la base de datos."),
        ));
    }

    Ok(())
}

/// Error 500 con mensaje legible.
fn error_interno(mensaje: &str, error: impl std::fmt::Display) -> ErrorPagina {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        format!("{mensaje}: {error}"),
    )
}

/// Error 404 cuando el identificador no existe en la base de datos.
fn no_encontrada(id: &str) -> ErrorPagina {
    (
        StatusCode::NOT_FOUND,
        format!("No existe ninguna publicación con el identificador '{id}'."),
    )
}
