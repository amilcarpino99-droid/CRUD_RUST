//! Servidor web con CRUD completo (crear, listar, ver, editar, eliminar)
//! sobre una base de datos NoSQL embebida (`redb`) con **4 tablas**
//! (`usuarios`, `etiquetas`, `publicaciones`, `comentarios`) y plantillas
//! `Tera`.
//!
//! Ejecución: `cargo run` desde la raíz del proyecto. Todo es autocontenido:
//! sin servicios externos, sin Docker, sin `.env`, sin claves API. La base
//! de datos `datos.redb` se crea sola al arrancar y se rellena con datos de
//! ejemplo si está vacía. El visor de las 4 tablas está en la ruta `/tablas`.

mod bd;
mod modelos;
mod rutas;

use std::sync::Arc;

use axum::routing::{get, post};
use axum::Router;
use tera::Tera;

use crate::bd::BaseDeDatos;

/// Estado compartido por todos los manejadores de rutas.
pub struct EstadoAplicacion {
    pub base_datos: BaseDeDatos,
    pub plantillas: Tera,
}

/// Plantillas y nombres con los que se registran en Tera.
/// Los nombres deben coincidir con los usados en `{% extends %}` e `{% include %}`.
const PLANTILLAS: &[(&str, &str)] = &[
    ("templates/base.html", "base.html"),
    ("templates/header.html", "header.html"),
    ("templates/nav.html", "nav.html"),
    ("templates/footer.html", "footer.html"),
    ("templates/index.html", "index.html"),
    ("templates/detalle.html", "detalle.html"),
    ("templates/nueva.html", "nueva.html"),
    ("templates/editar.html", "editar.html"),
    ("templates/tablas.html", "tablas.html"),
];

/// Carga y analiza todas las plantillas del proyecto.
fn cargar_plantillas() -> Result<Tera, String> {
    let mut tera = Tera::default();
    for &(ruta, nombre) in PLANTILLAS {
        tera.add_template_file(ruta, Some(nombre))
            .map_err(|error| format!("Error al cargar '{ruta}' como '{nombre}': {error}"))?;
    }
    Ok(tera)
}

#[tokio::main]
async fn main() {
    // 1) Base de datos embebida: se crea `datos.redb` (4 tablas + datos de
    //    ejemplo) si no existe.
    let base_datos = match BaseDeDatos::abrir("datos.redb") {
        Ok(bd) => bd,
        Err(error) => {
            eprintln!("No se pudo abrir la base de datos embebida 'datos.redb': {error}");
            std::process::exit(1);
        }
    };

    // 2) Plantillas Tera (carpeta templates/).
    let plantillas = match cargar_plantillas() {
        Ok(plantillas) => plantillas,
        Err(mensaje) => {
            eprintln!("{mensaje}");
            eprintln!("Ejecuta el programa desde la raíz del proyecto (donde está Cargo.toml).");
            std::process::exit(1);
        }
    };

    let estado = Arc::new(EstadoAplicacion {
        base_datos,
        plantillas,
    });

    // 3) Rutas del CRUD, de comentarios y del visor de tablas.
    let aplicacion = Router::new()
        .route("/", get(rutas::listar))
        .route("/publicaciones", post(rutas::crear))
        .route("/publicaciones/nueva", get(rutas::formulario_nueva))
        .route("/publicaciones/{id}", get(rutas::detalle))
        .route(
            "/publicaciones/{id}/editar",
            get(rutas::formulario_editar).post(rutas::actualizar),
        )
        .route("/publicaciones/{id}/eliminar", post(rutas::eliminar))
        .route(
            "/publicaciones/{id}/comentarios",
            post(rutas::crear_comentario),
        )
        .route("/comentarios/{id}/eliminar", post(rutas::eliminar_comentario))
        .route("/tablas", get(rutas::ver_tablas))
        .nest_service("/static", tower_http::services::ServeDir::new("static"))
        .with_state(estado);

    // 4) Arranque del servidor (puerto 3000 por defecto; PUERTO opcional).
    let puerto: u16 = std::env::var("PUERTO")
        .ok()
        .and_then(|valor| valor.parse().ok())
        .unwrap_or(3000);

    let escucha = match tokio::net::TcpListener::bind(("0.0.0.0", puerto)).await {
        Ok(escucha) => escucha,
        Err(error) => {
            eprintln!("No se pudo escuchar en el puerto {puerto}: {error}");
            std::process::exit(1);
        }
    };

    println!("Servidor listo en http://localhost:{puerto}");
    println!("CRUD de publicaciones: listar, crear, ver, editar y eliminar.");
    println!("Visor de las 4 tablas: http://localhost:{puerto}/tablas");
    println!("Los datos se guardan localmente en 'datos.redb' (NoSQL embebida).");

    if let Err(error) = axum::serve(escucha, aplicacion).await {
        eprintln!("Error del servidor: {error}");
        std::process::exit(1);
    }
}
