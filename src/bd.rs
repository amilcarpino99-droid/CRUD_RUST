//! Capa de almacenamiento: base de datos NoSQL embebida con `redb`.
//!
//! La base de datos tiene **4 tablas**, todas clave-valor donde el valor es
//! un documento JSON (`serde_json`):
//!
//! | Tabla           | Constante            | Contenido                              |
//! |-----------------|----------------------|----------------------------------------|
//! | `usuarios`      | `TABLA_USUARIOS`     | autores de publicaciones y comentarios |
//! | `etiquetas`     | `TABLA_ETIQUETAS`    | temas asignables a las publicaciones   |
//! | `publicaciones` | `TABLA_PUBLICACIONES`| las entradas del CRUD                  |
//! | `comentarios`   | `TABLA_COMENTARIOS`  | comentarios de cada publicación        |
//!
//! Las 4 tablas viven dentro del archivo local `datos.redb` (sin servicios
//! externos) y se crean automáticamente al arrancar, junto con datos de
//! ejemplo si la base está vacía. Las relaciones son referencias lógicas
//! por id entre documentos.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use redb::{Database, ReadableTable, TableDefinition};
use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::modelos::{Comentario, Etiqueta, Publicacion, Usuario};

/// Tabla `usuarios`: clave = id, valor = documento JSON del usuario.
const TABLA_USUARIOS: TableDefinition<&str, &str> = TableDefinition::new("usuarios");

/// Tabla `etiquetas`: clave = id, valor = documento JSON de la etiqueta.
const TABLA_ETIQUETAS: TableDefinition<&str, &str> = TableDefinition::new("etiquetas");

/// Tabla `publicaciones`: clave = id, valor = documento JSON de la publicación.
const TABLA_PUBLICACIONES: TableDefinition<&str, &str> = TableDefinition::new("publicaciones");

/// Tabla `comentarios`: clave = id, valor = documento JSON del comentario.
const TABLA_COMENTARIOS: TableDefinition<&str, &str> = TableDefinition::new("comentarios");

/// Tipo de resultado unificado para esta capa.
pub type Resultado<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

/// Envoltorio sobre `redb`, una base de datos clave-valor 100% embebida.
pub struct BaseDeDatos {
    base: Database,
}

impl BaseDeDatos {
    /// Abre (o crea, si no existe) la base de datos en `ruta`, por ejemplo
    /// "datos.redb". Garantiza las 4 tablas y siembra datos de ejemplo si
    /// la base está vacía.
    pub fn abrir(ruta: impl AsRef<Path>) -> Resultado<Self> {
        let base = Database::create(ruta)?;

        // Garantiza que las 4 tablas existan desde el arranque.
        {
            let transaccion = base.begin_write()?;
            transaccion.open_table(TABLA_USUARIOS)?;
            transaccion.open_table(TABLA_ETIQUETAS)?;
            transaccion.open_table(TABLA_PUBLICACIONES)?;
            transaccion.open_table(TABLA_COMENTARIOS)?;
            transaccion.commit()?;
        }

        let bd = Self { base };

        // Si la base está vacía, la rellena con datos de ejemplo.
        if bd.listar_usuarios()?.is_empty() {
            bd.sembrar_datos_iniciales()?;
        }

        Ok(bd)
    }

    // ------------------------------------------------------------ lecturas

    /// Lee todos los documentos JSON de una tabla y los deserializa.
    fn leer_tabla<T: DeserializeOwned>(
        &self,
        definicion: TableDefinition<&str, &str>,
    ) -> Resultado<Vec<T>> {
        let transaccion = self.base.begin_read()?;
        let tabla = transaccion.open_table(definicion)?;

        let mut documentos = Vec::new();
        for registro in tabla.iter()? {
            let (_, valor) = registro?;
            documentos.push(serde_json::from_str(valor.value())?);
        }

        Ok(documentos)
    }

    /// Lista la tabla `usuarios` ordenada por id.
    pub fn listar_usuarios(&self) -> Resultado<Vec<Usuario>> {
        let mut usuarios: Vec<Usuario> = self.leer_tabla(TABLA_USUARIOS)?;
        usuarios.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(usuarios)
    }

    /// Lista la tabla `etiquetas` ordenada por nombre.
    pub fn listar_etiquetas(&self) -> Resultado<Vec<Etiqueta>> {
        let mut etiquetas: Vec<Etiqueta> = self.leer_tabla(TABLA_ETIQUETAS)?;
        etiquetas.sort_by(|a, b| a.nombre.cmp(&b.nombre));
        Ok(etiquetas)
    }

    /// Lista la tabla `publicaciones`, de la más reciente a la más antigua.
    pub fn listar_publicaciones(&self) -> Resultado<Vec<Publicacion>> {
        let mut publicaciones: Vec<Publicacion> = self.leer_tabla(TABLA_PUBLICACIONES)?;
        publicaciones.sort_by(|a, b| {
            b.fecha_creacion
                .cmp(&a.fecha_creacion)
                .then_with(|| b.id.cmp(&a.id))
        });
        Ok(publicaciones)
    }

    /// Lista la tabla `comentarios` completa, del más antiguo al más nuevo.
    pub fn listar_comentarios(&self) -> Resultado<Vec<Comentario>> {
        let mut comentarios: Vec<Comentario> = self.leer_tabla(TABLA_COMENTARIOS)?;
        comentarios.sort_by(|a, b| {
            a.fecha_creacion
                .cmp(&b.fecha_creacion)
                .then_with(|| a.id.cmp(&b.id))
        });
        Ok(comentarios)
    }

    /// Comentarios de una publicación concreta, del más antiguo al más nuevo.
    pub fn listar_comentarios_de(&self, id_publicacion: &str) -> Resultado<Vec<Comentario>> {
        let comentarios = self.listar_comentarios()?;
        Ok(comentarios
            .into_iter()
            .filter(|c| c.id_publicacion == id_publicacion)
            .collect())
    }

    /// Busca un documento por id en la tabla indicada.
    fn obtener_de<T: DeserializeOwned>(
        &self,
        definicion: TableDefinition<&str, &str>,
        id: &str,
    ) -> Resultado<Option<T>> {
        let transaccion = self.base.begin_read()?;
        let tabla = transaccion.open_table(definicion)?;

        let encontrada = match tabla.get(id)? {
            Some(valor) => Some(serde_json::from_str(valor.value())?),
            None => None,
        };

        Ok(encontrada)
    }

    /// Busca un usuario por id en la tabla `usuarios`.
    pub fn obtener_usuario(&self, id: &str) -> Resultado<Option<Usuario>> {
        self.obtener_de(TABLA_USUARIOS, id)
    }

    /// Busca una etiqueta por id en la tabla `etiquetas`.
    pub fn obtener_etiqueta(&self, id: &str) -> Resultado<Option<Etiqueta>> {
        self.obtener_de(TABLA_ETIQUETAS, id)
    }

    /// Busca una publicación por id en la tabla `publicaciones`.
    pub fn obtener_publicacion(&self, id: &str) -> Resultado<Option<Publicacion>> {
        self.obtener_de(TABLA_PUBLICACIONES, id)
    }

    // ----------------------------------------------------------- escrituras

    /// Guarda (inserta o sobrescribe) un documento JSON en la tabla indicada.
    fn guardar<T: Serialize>(
        &self,
        definicion: TableDefinition<&str, &str>,
        id: &str,
        documento: &T,
    ) -> Resultado<()> {
        let transaccion = self.base.begin_write()?;
        {
            let mut tabla = transaccion.open_table(definicion)?;
            tabla.insert(id, serde_json::to_string(documento)?.as_str())?;
        }
        transaccion.commit()?;
        Ok(())
    }

    /// Inserta una publicación nueva con identificador único.
    pub fn insertar_publicacion(
        &self,
        id_usuario: String,
        id_etiqueta: String,
        titulo: String,
        contenido: String,
    ) -> Resultado<Publicacion> {
        let transaccion = self.base.begin_write()?;

        let publicacion = {
            let mut tabla = transaccion.open_table(TABLA_PUBLICACIONES)?;

            // Identificador basado en la hora actual; con sufijo incremental
            // si por una colisión ya existiera.
            let semilla = generar_marca_de_tiempo();
            let mut id = semilla.clone();
            let mut sufijo = 0u32;
            while tabla.get(id.as_str())?.is_some() {
                sufijo += 1;
                id = format!("{semilla}-{sufijo}");
            }

            let publicacion =
                Publicacion::nueva(id.clone(), id_usuario, id_etiqueta, titulo, contenido);
            tabla.insert(
                id.as_str(),
                serde_json::to_string(&publicacion)?.as_str(),
            )?;
            publicacion
        };

        transaccion.commit()?;
        Ok(publicacion)
    }

    /// Actualiza una publicación existente. Devuelve `false` si no existe.
    pub fn actualizar_publicacion(
        &self,
        id: &str,
        id_usuario: String,
        id_etiqueta: String,
        titulo: String,
        contenido: String,
    ) -> Resultado<bool> {
        let transaccion = self.base.begin_write()?;

        let actualizada = {
            let mut tabla = transaccion.open_table(TABLA_PUBLICACIONES)?;

            // Se materializa primero la publicación encontrada (dato propietario)
            // para liberar el préstamo de la tabla antes de modificarla.
            let existente: Option<Publicacion> = match tabla.get(id)? {
                Some(valor) => Some(serde_json::from_str(valor.value())?),
                None => None,
            };

            if let Some(publicacion) = existente {
                let nueva =
                    publicacion.actualizada(id_usuario, id_etiqueta, titulo, contenido);
                tabla.insert(id, serde_json::to_string(&nueva)?.as_str())?;
                true
            } else {
                false
            }
        };

        transaccion.commit()?;
        Ok(actualizada)
    }

    /// Elimina una publicación y, en cascada, todos sus comentarios
    /// (ambas tablas se modifican dentro de la misma transacción).
    pub fn eliminar_publicacion(&self, id: &str) -> Resultado<bool> {
        let transaccion = self.base.begin_write()?;

        let eliminada = {
            let mut publicaciones = transaccion.open_table(TABLA_PUBLICACIONES)?;
            let mut comentarios = transaccion.open_table(TABLA_COMENTARIOS)?;

            let resultado = publicaciones.remove(id)?;

            // Cascada: borra los comentarios que apuntan a esta publicación.
            let mut claves_a_borrar: Vec<String> = Vec::new();
            for registro in comentarios.iter()? {
                let (clave, valor) = registro?;
                let comentario: Comentario = serde_json::from_str(valor.value())?;
                if comentario.id_publicacion == id {
                    claves_a_borrar.push(clave.value().to_string());
                }
            }
            for clave in &claves_a_borrar {
                comentarios.remove(clave.as_str())?;
            }

            resultado.is_some()
        };

        transaccion.commit()?;
        Ok(eliminada)
    }

    /// Inserta un comentario nuevo con identificador único.
    pub fn insertar_comentario(
        &self,
        id_publicacion: String,
        id_usuario: String,
        texto: String,
    ) -> Resultado<Comentario> {
        let transaccion = self.base.begin_write()?;

        let comentario = {
            let mut tabla = transaccion.open_table(TABLA_COMENTARIOS)?;

            let semilla = generar_marca_de_tiempo();
            let mut id = semilla.clone();
            let mut sufijo = 0u32;
            while tabla.get(id.as_str())?.is_some() {
                sufijo += 1;
                id = format!("{semilla}-{sufijo}");
            }

            let comentario = Comentario::nuevo(id.clone(), id_publicacion, id_usuario, texto);
            tabla.insert(
                id.as_str(),
                serde_json::to_string(&comentario)?.as_str(),
            )?;
            comentario
        };

        transaccion.commit()?;
        Ok(comentario)
    }

    /// Elimina un comentario. Devuelve `false` si no existía.
    pub fn eliminar_comentario(&self, id: &str) -> Resultado<bool> {
        let transaccion = self.base.begin_write()?;

        let eliminado = {
            let mut tabla = transaccion.open_table(TABLA_COMENTARIOS)?;
            let resultado = tabla.remove(id)?;
            resultado.is_some()
        };

        transaccion.commit()?;
        Ok(eliminado)
    }

    // ----------------------------------------- datos de ejemplo iniciales

    /// Rellena las 4 tablas con datos de ejemplo la primera vez que se
    /// arranca (solo si la tabla `usuarios` está vacía). Los ids son fijos
    /// (u1, e1, p1, c1...) para que las referencias entre tablas sean claras.
    fn sembrar_datos_iniciales(&self) -> Resultado<()> {
        // Tabla `usuarios`: los autores.
        let usuarios = vec![
            Usuario {
                id: String::from("u1"),
                nombre: String::from("Ana Torres"),
                email: String::from("ana@correo.com"),
                fecha_registro: String::from("2026-01-10 09:15:00"),
            },
            Usuario {
                id: String::from("u2"),
                nombre: String::from("Beto Ruiz"),
                email: String::from("beto@correo.com"),
                fecha_registro: String::from("2026-01-12 11:40:00"),
            },
            Usuario {
                id: String::from("u3"),
                nombre: String::from("Carla Méndez"),
                email: String::from("carla@correo.com"),
                fecha_registro: String::from("2026-01-15 16:05:00"),
            },
        ];
        for usuario in &usuarios {
            self.guardar(TABLA_USUARIOS, &usuario.id, usuario)?;
        }

        // Tabla `etiquetas`: los temas.
        let etiquetas = vec![
            Etiqueta {
                id: String::from("e1"),
                nombre: String::from("Rust"),
                descripcion: String::from("Lenguaje de programación de sistemas"),
            },
            Etiqueta {
                id: String::from("e2"),
                nombre: String::from("Bases de datos"),
                descripcion: String::from("Almacenamiento y persistencia de datos"),
            },
            Etiqueta {
                id: String::from("e3"),
                nombre: String::from("Web"),
                descripcion: String::from("Desarrollo web y HTTP"),
            },
            Etiqueta {
                id: String::from("e4"),
                nombre: String::from("Tutoriales"),
                descripcion: String::from("Guías paso a paso"),
            },
        ];
        for etiqueta in &etiquetas {
            self.guardar(TABLA_ETIQUETAS, &etiqueta.id, etiqueta)?;
        }

        // Tabla `publicaciones`: las entradas del CRUD.
        let publicaciones = vec![
            Publicacion::con_datos(
                "p1",
                "u1",
                "e1",
                "Mi primer servidor en Rust",
                "Con Axum monté un servidor web en pocas líneas: rutas tipadas, extractores y respuestas claras. La experiencia fue muy satisfactoria y el rendimiento excelente. En este post cuento los primeros pasos.",
                "2026-02-01 10:00:00",
            ),
            Publicacion::con_datos(
                "p2",
                "u2",
                "e2",
                "redb: NoSQL embebida sin servidor",
                "redb guarda los datos en un archivo local sin necesitar ningún servicio externo. Cada documento se serializa con serde y se persiste en transacciones seguras. Ideal para aplicaciones autocontenidas.",
                "2026-02-02 12:30:00",
            ),
            Publicacion::con_datos(
                "p3",
                "u3",
                "e4",
                "CRUD con Axum y Tera paso a paso",
                "En esta guía armamos un CRUD completo: listar, crear, ver, editar y eliminar. Las plantillas Tera separan el HTML en un layout y parciales reutilizables. El visor de tablas ayuda a entender dónde vive cada documento.",
                "2026-02-03 15:45:00",
            ),
            Publicacion::con_datos(
                "p4",
                "u1",
                "e3",
                "Plantillas modulares con Tera",
                "Dividir la interfaz en base.html, header, nav y footer hace el mantenimiento mucho más sencillo. Con bloques e includes, cada vista solo define su propio contenido.",
                "2026-02-04 18:20:00",
            ),
        ];
        for publicacion in &publicaciones {
            self.guardar(TABLA_PUBLICACIONES, &publicacion.id, publicacion)?;
        }

        // Tabla `comentarios`: referencian a publicaciones y usuarios.
        let comentarios = vec![
            Comentario {
                id: String::from("c1"),
                id_publicacion: String::from("p1"),
                id_usuario: String::from("u2"),
                texto: String::from("Muy buen ejemplo, me funcionó a la primera."),
                fecha_creacion: String::from("2026-02-01 12:30:00"),
            },
            Comentario {
                id: String::from("c2"),
                id_publicacion: String::from("p1"),
                id_usuario: String::from("u3"),
                texto: String::from("¿Funciona igual en Windows? Tengo pendiente probarlo ahí."),
                fecha_creacion: String::from("2026-02-02 09:45:00"),
            },
            Comentario {
                id: String::from("c3"),
                id_publicacion: String::from("p2"),
                id_usuario: String::from("u1"),
                texto: String::from("Justo lo que buscaba: sin instalar MongoDB ni configurar puertos."),
                fecha_creacion: String::from("2026-02-03 10:10:00"),
            },
            Comentario {
                id: String::from("c4"),
                id_publicacion: String::from("p3"),
                id_usuario: String::from("u2"),
                texto: String::from("El visor de tablas de la base de datos es muy útil para aprender."),
                fecha_creacion: String::from("2026-02-04 21:10:00"),
            },
        ];
        for comentario in &comentarios {
            self.guardar(TABLA_COMENTARIOS, &comentario.id, comentario)?;
        }

        Ok(())
    }
}

/// Marca de tiempo en milisegundos (UTC) como texto; sirve como id único.
fn generar_marca_de_tiempo() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duracion| duracion.as_millis().to_string())
        .unwrap_or_else(|_| String::from("0"))
}
