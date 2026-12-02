//! Modelos de dominio: los documentos JSON que viven en las 4 tablas de la
//! base de datos embebida (`redb`).
//!
//! Cada struct se serializa con `serde` a JSON y se guarda como el valor de
//! una entrada cuya clave es su identificador. Las relaciones entre tablas
//! son referencias lógicas por id (id_usuario, id_etiqueta, id_publicacion).

use serde::{Deserialize, Serialize};

// ------------------------------------------------------------- usuarios

/// Autor/a de publicaciones y comentarios. Tabla `usuarios`
/// (constante `TABLA_USUARIOS` en `src/bd.rs`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Usuario {
    pub id: String,
    pub nombre: String,
    pub email: String,
    pub fecha_registro: String,
}

// ------------------------------------------------------------ etiquetas

/// Etiqueta temática que se puede asignar a una publicación. Tabla
/// `etiquetas` (constante `TABLA_ETIQUETAS` en `src/bd.rs`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Etiqueta {
    pub id: String,
    pub nombre: String,
    pub descripcion: String,
}

// -------------------------------------------------------- publicaciones

/// Una publicación del CRUD. Tabla `publicaciones` (constante
/// `TABLA_PUBLICACIONES` en `src/bd.rs`). Referencia por id al usuario
/// autor y a su etiqueta temática.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Publicacion {
    pub id: String,
    /// Id del usuario autor (tabla `usuarios`).
    pub id_usuario: String,
    /// Id de la etiqueta asignada (tabla `etiquetas`).
    pub id_etiqueta: String,
    pub titulo: String,
    pub contenido: String,
    /// Fecha de creación con formato "AAAA-MM-DD HH:MM:SS" (ordenable).
    pub fecha_creacion: String,
    /// Fecha de la última edición; coincide con `fecha_creacion` si nunca se editó.
    pub fecha_actualizacion: String,
}

impl Publicacion {
    /// Crea una nueva publicación a partir de los datos del formulario.
    pub fn nueva(
        id: String,
        id_usuario: String,
        id_etiqueta: String,
        titulo: String,
        contenido: String,
    ) -> Self {
        let ahora = fecha_actual();
        Self {
            id,
            id_usuario,
            id_etiqueta,
            titulo,
            contenido,
            fecha_creacion: ahora.clone(),
            fecha_actualizacion: ahora,
        }
    }

    /// Construye una publicación con fecha fija (datos de ejemplo iniciales).
    pub fn con_datos(
        id: &str,
        id_usuario: &str,
        id_etiqueta: &str,
        titulo: &str,
        contenido: &str,
        fecha: &str,
    ) -> Self {
        Self {
            id: id.to_string(),
            id_usuario: id_usuario.to_string(),
            id_etiqueta: id_etiqueta.to_string(),
            titulo: titulo.to_string(),
            contenido: contenido.to_string(),
            fecha_creacion: fecha.to_string(),
            fecha_actualizacion: fecha.to_string(),
        }
    }

    /// Devuelve una copia con los campos editados y la fecha de edición actualizada.
    pub fn actualizada(
        &self,
        id_usuario: String,
        id_etiqueta: String,
        titulo: String,
        contenido: String,
    ) -> Self {
        Self {
            id: self.id.clone(),
            id_usuario,
            id_etiqueta,
            titulo,
            contenido,
            fecha_creacion: self.fecha_creacion.clone(),
            fecha_actualizacion: fecha_actual(),
        }
    }
}

// ---------------------------------------------------------- comentarios

/// Un comentario asociado a una publicación. Tabla `comentarios` (constante
/// `TABLA_COMENTARIOS` en `src/bd.rs`). Referencia por id a la publicación
/// y al usuario que lo escribió.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Comentario {
    pub id: String,
    /// Id de la publicación comentada (tabla `publicaciones`).
    pub id_publicacion: String,
    /// Id del usuario que comenta (tabla `usuarios`).
    pub id_usuario: String,
    pub texto: String,
    pub fecha_creacion: String,
}

impl Comentario {
    /// Crea un nuevo comentario a partir de los datos del formulario.
    pub fn nuevo(id: String, id_publicacion: String, id_usuario: String, texto: String) -> Self {
        Self {
            id,
            id_publicacion,
            id_usuario,
            texto,
            fecha_creacion: fecha_actual(),
        }
    }
}

/// Fecha y hora local actual con formato "AAAA-MM-DD HH:MM:SS".
fn fecha_actual() -> String {
    chrono::Local::now()
        .format("%Y-%m-%d %H:%M:%S")
        .to_string()
}
