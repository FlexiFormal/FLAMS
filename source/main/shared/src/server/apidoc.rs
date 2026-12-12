pub mod routes {
    use flams_backend_types::archive_json::Institution;
    use flams_backend_types::archives::{ArchiveData, ArchiveGroupData, DirectoryData, FileData};
    use flams_math_archives::backend::GlobalBackend;
    use flams_math_archives::{backend::LocalBackend, utils::errors::BackendError};
    use flams_router_content::ssr::insert_base_url;
    use flams_system::TokioEngine;
    use flams_system::backend::backend;
    use ftml_backend::utils::async_cache::CacheError;
    use ftml_ontology::domain::modules::{Module, ModuleLike};
    use ftml_ontology::narrative::documents::{Document, TocElem};
    use ftml_ontology::narrative::elements::{Notation, ParagraphOrProblemKind, SectionLevel};
    use ftml_ontology::utils::Css;
    use ftml_uris::components::{ComponentError, InvalidComponents};
    use ftml_uris::errors::UriParseError;
    use ftml_uris::{
        ArchiveId, DocumentElementUri, DocumentUri, NarrativeUri, Uri, UriComponentKind, UriKind,
        UriName,
    };
    use leptos::server_fn::ServerFnError;
    use leptos::server_fn::codec::IntoRes;
    use leptos::server_fn::error::ServerFnErrorErr;
    macro_rules! uri_params { () => { "\n\n\
    Exactly one of the following must be provided:\n\
    - The full `uri` and none of the other parameters,\n\
    - The `a` and `rp` parameters and none of the others (yields a [`DocumentUri`](#ftml/models/DocumentUri)),\n\
    - The `a` parameter, and any valid combination of the `d`, `l`, `e`, `m`, and `s` parameters" } }
    macro_rules! doc_uri_params { () => { "\n\n\
    Exactly one of the following must be provided:\n\
    - The full `uri` and none of the other parameters,\n\
    - The `a` and `rp` parameters and none of the others,\n\
    - The `a`, `d` and `l` parameters (and optionally the `p` parameter) and none of the others." } }
    macro_rules! module_uri_params {
        () => {
            "\n\n\
    Exactly one of the following must be provided:\n\
    - The full `uri` and none of the other parameters,\n\
    - The `a` and `m` parameters (and optionally the `p` parameter) and no `uri` parameter."
        };
    }
    macro_rules! symbol_uri_params {
        () => {
            "\n\n\
    Exactly one of the following must be provided:\n\
    - The full `uri` and none of the other parameters,\n\
    - The `a`, `m` and `s` parameters (and optionally the `p` parameter) and no `uri` parameter."
        };
    }
    macro_rules! leaf_uri_params {
        () => {
            "\n\n\
    Exactly one of the following must be provided:\n\
    - The full `uri` and none of the other parameters,\n\
    - The `a`, `m` and `s` parameters (and optionally the `p` parameter) and none of the other parameters.\n\
    - The `a`, `d`, `l` and `e` parameters (and optionally the `p` parameter) and none of the other parameters."
        };
    }
    macro_rules! narrative_uri_params { () => { "\n\n\
    Exactly one of the following must be provided:\n\
    - The full `uri` and none of the other parameters,\n\
    - The `a` and `rp` parameters and none of the others,\n\
    /// - The `a`, `d` and `l` parameters (and optionally the `p` parameter), and optionally the `e` parameter, and none of the others." } }

    #[derive(Clone, Debug, utoipa::IntoResponses, thiserror::Error)]
    pub enum BError {
        #[response(status = 404, description = "Archive does not exist")]
        #[error("archive not found: {0}")]
        ArchiveNotFound(ArchiveId),
        #[response(status = 404, description = "URI can not be resolved")]
        #[error("element for uri not found: {0}")]
        NotFound(Uri),
        #[response(status = 500, description = "Internal server error")]
        #[error("internal server error: {0}")]
        ServerError(String),
        #[response(status = 400, description = "error parsing URI")]
        #[error("error parsing URI: {0}")]
        UriParseError(UriParseError),
        #[response(status = 400, description = "Unexpected query parameters for URI")]
        #[error("unexpected components {1} for {0} URI")]
        InvalidComponentsFor(UriKind, InvalidComponents),
        #[response(status = 400, description = "Missing query parameters for URI")]
        #[error("missing components {1} for {0} URI")]
        MissingComponentsFor(UriKind, UriComponentKind),
        #[response(
            status = 400,
            description = "Illegal combination of query parameters for URI"
        )]
        #[error("invalid combination of URI query parameters")]
        NoValidCombination,
    }
    impl axum::response::IntoResponse for BError {
        fn into_response(self) -> axum::response::Response {
            let code = match &self {
                Self::ArchiveNotFound(_) | Self::NotFound(_) => axum::http::StatusCode::NOT_FOUND,
                Self::ServerError(_) => axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                Self::UriParseError(_)
                | Self::InvalidComponentsFor(_, _)
                | Self::MissingComponentsFor(_, _)
                | Self::NoValidCombination => axum::http::StatusCode::BAD_REQUEST,
            };
            (code, self.to_string()).into_response()
        }
    }
    impl From<BackendError> for BError {
        fn from(value: BackendError) -> Self {
            match value {
                BackendError::ArchiveNotFound(a) => Self::ArchiveNotFound(a.id),
                BackendError::NotFound(uri) => Self::NotFound(uri),
                e => Self::ServerError(e.to_string()), //axum::http::StatusCode::INTERNAL_SERVER_ERROR
            }
        }
    }
    impl From<ftml_backend::BackendError<ServerFnErrorErr>> for BError {
        fn from(value: ftml_backend::BackendError<ServerFnErrorErr>) -> Self {
            type BE = ftml_backend::BackendError<ServerFnErrorErr>;
            match value {
                BE::NotFound(u) => Self::NotFound(u),
                o => Self::ServerError(o.to_string()),
            }
        }
    }
    impl From<ComponentError> for BError {
        fn from(value: ComponentError) -> Self {
            match value {
                ComponentError::UnknownArchive(a) => Self::ArchiveNotFound(a),
                ComponentError::Parse(e) => Self::UriParseError(e),
                ComponentError::InvalidComponents(a, b) => Self::InvalidComponentsFor(a, b),
                ComponentError::MissingComponents(a, b) => Self::MissingComponentsFor(a, b),
                ComponentError::NoValidCombination => Self::NoValidCombination,
            }
        }
    }

    #[derive(
        serde::Serialize,
        serde::Deserialize,
        utoipa::ToResponse,
        utoipa::ToSchema,
        Clone,
        PartialEq,
        Eq,
    )]
    #[schema(description = "The HTML for a full [`Document`](#ftml/models/Document)")]
    /// The HTML for a full [`Document`]
    pub struct DocumentHTML {
        /// The full URI of the document
        uri: DocumentUri,
        /// The [`Css`](#ftml/models/Css) classes required to render the HTML
        css: Box<[Css]>,
        /// The HTML string of the document as a single `<div>` node (no header)
        html: Box<str>,
    }

    #[axum::debug_handler]
    #[utoipa::path(
        get,
        path = "/v1/html/document",
        extensions(("x-badges" = json!([{"name":"HTML","color":"blue"}]))),
        tag = "HTML", // tags = ["html"]
        summary = "Document HTML",
        description = concat!("Returns the HTML for a full [`Document`](#ftml/models/Document).",doc_uri_params!()),
        params(ftml_uris::components::DocumentUriParameters),
        responses(
            (status=200,body=DocumentHTML,content_type="application/json"),
            BError
        )
    )]
    /// Retrieve the HTML for a full [`Document`]
    pub async fn document_html(
        axum::extract::Query(uri): axum::extract::Query<
            ftml_uris::components::DocumentUriParameters,
        >,
    ) -> Result<axum::response::Json<DocumentHTML>, BError> {
        let uri = uri.get(flams_router_base::uris::get_uri)?;
        let (css, doc) = backend().get_html_body_async::<TokioEngine>(&uri).await?;
        let html = format!(
            "<div{}</div>",
            doc.strip_prefix("<body")
                .and_then(|s| s.strip_suffix("</body>"))
                .unwrap_or("")
        );
        Ok(DocumentHTML {
            uri,
            css: insert_base_url(css),
            html: html.into_boxed_str(),
        }
        .into())
    }

    #[derive(
        serde::Serialize,
        serde::Deserialize,
        utoipa::ToResponse,
        utoipa::ToSchema,
        Clone,
        PartialEq,
        Eq,
    )]
    #[schema(description = "The HTML for any FTML element")]
    /// The HTML for any FTML Element
    pub struct ElementHTML {
        /// The full URI of the resolved element
        uri: Uri,
        /// The [`Css`](#ftml/models/Css) classes required to render the HTML
        css: Box<[Css]>,
        /// The HTML string of the element as a single `<div>` node (no header)
        html: Box<str>,
    }

    #[derive(
        serde::Deserialize, Clone, Hash, PartialEq, Eq, utoipa::ToSchema, utoipa::IntoParams,
    )]
    #[into_params(style = Form, parameter_in = Query)]
    pub struct Context {
        /// The context in which the element occured; used to determine an "adequate" Definition
        /// for symbols, for example.
        context: Option<NarrativeUri>,
    }

    #[axum::debug_handler]
    #[utoipa::path(
        get,
        path = "/v1/html/any",
        extensions(("x-badges" = json!([{"name":"HTML","color":"blue"}]))),
        tag = "HTML", // tags = ["html"]
        summary = "Any Element HTML",
        description = concat!("Returns the HTML for any FTML Element.\n\n\
            - For [`Document`s](#ftml/models/Document), the full HTML as a single `<div>`-node,\n\
            - for [`Section`s](#ftml/models/Section), [`LogicalParagraph`s](#ftml/models/LogicalParagraph), \
                [`Slide`s](#ftml/models/DocumentElement), or [`Problem`s](#ftml/models/Problem), the HTML \
                of that element,\n\
            - for [`Symbol`s](#ftml/models/Symbol), a suitable definition as HTML.
            ",uri_params!()),
        params(ftml_uris::components::UriParameters,Context),
        responses(
            (status=200,body=ElementHTML,content_type="application/json"),
            BError
        )
    )]
    /// Retrieve the HTML for any FTML Element
    pub async fn element_html(
        axum::extract::Query((uri, Context { context })): axum::extract::Query<(
            ftml_uris::components::UriParameters,
            Context,
        )>,
    ) -> Result<axum::response::Json<ElementHTML>, BError> {
        let uri = uri.get(flams_router_base::uris::get_uri)?;
        let (uri, css, html) =
            flams_router_content::server_fns::server::fragment(uri, context).await?;

        Ok(ElementHTML {
            uri,
            css: insert_base_url(css),
            html,
        }
        .into())
    }

    #[axum::debug_handler]
    #[utoipa::path(
        get,
        path = "/v1/content/document",
        extensions(("x-badges" = json!([{"name":"content","color":"cyan"}]))),
        tag = "Content", // tags = ["html"]
        summary = "Document Content",
        description = concat!("Returns the full [`Document`](#ftml/models/Document) content as JSON.",doc_uri_params!()),
        params(ftml_uris::components::DocumentUriParameters),
        responses(
            (status=200,body=Document,content_type="application/json"),
            BError
        )
    )]
    /// Retrieve the JSON for a full [`Document`]
    pub async fn document_json(
        axum::extract::Query(uri): axum::extract::Query<
            ftml_uris::components::DocumentUriParameters,
        >,
    ) -> Result<axum::response::Json<Document>, BError> {
        let uri = uri.get(flams_router_base::uris::get_uri)?;
        backend()
            .get_document_async::<TokioEngine>(&uri)
            .await
            .map(Into::into)
            .map_err(Into::into)
    }

    #[axum::debug_handler]
    #[utoipa::path(
        get,
        path = "/v1/content/module",
        extensions(("x-badges" = json!([{"name":"content","color":"cyan"}]))),
        tag = "Content", // tags = ["html"]
        summary = "Module Content",
        description = concat!("Returns the full [`Module`](#ftml/models/Module) content as JSON.",module_uri_params!(),"\n\n\
            For nested modules, structures etc., returns the top Module in the first component, and the resolved relative name in the second."),
        params(ftml_uris::components::ModuleUriParameters),
        responses(
            // serde implementation for ModuleLike
            (status=200,body=(Module,Option<UriName>),content_type="application/json"),
            BError
        )
    )]
    /// Retrieve the JSON for a full [`Module`]
    pub async fn module_json(
        axum::extract::Query(uri): axum::extract::Query<ftml_uris::components::ModuleUriParameters>,
    ) -> Result<axum::response::Json<ModuleLike>, BError> {
        let uri = uri.get(flams_router_base::uris::get_uri)?;
        backend()
            .get_module_async::<TokioEngine>(&uri)
            .await
            .map_err(Into::into)
            .map(Into::into)
    }

    #[derive(
        serde::Serialize, serde::Deserialize, utoipa::ToResponse, utoipa::ToSchema, Clone, PartialEq,
    )]
    #[schema(description = "The table of contents for a [`Document`](#ftml/models/Document)")]
    pub struct Toc {
        /// The top-most [`SectionLevel`](#ftml/models/SectionLevel) of the [`Document`](#ftml/models/Document)
        level: SectionLevel,
        /// The [`Css`](#ftml/models/Css) classes required to render the HTML (titles etc.)
        css: Box<[Css]>,
        /// The actual [`TocElem`s](#ftml/models/TocElem)
        elems: Box<[TocElem]>,
    }

    #[axum::debug_handler]
    #[utoipa::path(
        get,
        path = "/v1/content/toc",
        extensions(("x-badges" = json!([{"name":"content","color":"cyan"}]))),
        tag = "Content", // tags = ["html"]
        summary = "Table of Contents",
        description = concat!("Returns the [Table of Contents](#ftml/models/Toc) of a [`Document`](#ftml/models/Document) as JSON.",doc_uri_params!()),
        params(ftml_uris::components::DocumentUriParameters),
        responses(
            (status=200,body=Toc,content_type="application/json"),
            BError
        )
    )]
    /// Retrieve the JSON for a full [`Document`]
    pub async fn toc(
        axum::extract::Query(uri): axum::extract::Query<
            ftml_uris::components::DocumentUriParameters,
        >,
    ) -> Result<axum::response::Json<Toc>, BError> {
        let uri = uri.get(flams_router_base::uris::get_uri)?;
        let (css, level, elems) = flams_router_content::server_fns::server::toc(uri).await?;
        Ok(Toc { css, level, elems }.into())
    }

    #[derive(
        serde::Deserialize, Clone, Hash, PartialEq, Eq, utoipa::ToSchema, utoipa::IntoParams,
    )]
    #[into_params(style = Form, parameter_in = Query)]
    pub struct Problems {
        /// Whether to also include [`Problem`s](#ftml/models/Problem) in the response
        #[serde(default)]
        problems: bool,
    }

    #[axum::debug_handler]
    #[utoipa::path(
        get,
        path = "/v1/content/elements",
        extensions(("x-badges" = json!([{"name":"content","color":"cyan"}]))),
        tag = "Content", // tags = ["html"]
        summary = "Associated Paragraphs",
        description = concat!("Returns the URIs of all paragraphs (and their types) associated with the given Symbol.",symbol_uri_params!()),
        params(ftml_uris::components::SymbolUriParameters,Problems),
        responses(
            (status=200,body=Vec<(DocumentElementUri,ParagraphOrProblemKind)>,content_type="application/json"),
            BError
        )
    )]
    pub async fn los(
        axum::extract::Query((uri, Problems { problems })): axum::extract::Query<(
            ftml_uris::components::SymbolUriParameters,
            Problems,
        )>,
    ) -> Result<axum::response::Json<Vec<(DocumentElementUri, ParagraphOrProblemKind)>>, String>
    {
        let uri = uri
            .get(flams_router_base::uris::get_uri)
            .map_err(|e| e.to_string())?;
        flams_router_content::server_fns::server::los(uri, problems)
            .await
            .map_err(|e| e.to_string())
            .map(Into::into)
    }

    #[axum::debug_handler]
    #[utoipa::path(
        get,
        path = "/v1/content/notations",
        extensions(("x-badges" = json!([{"name":"content","color":"cyan"}]))),
        tag = "Content", // tags = ["html"]
        summary = "All Notations",
        description = concat!("Returns the Notations for the given Symbol or Variable.",leaf_uri_params!()),
        params(ftml_uris::components::LeafUriParameters),
        responses(
            (status=200,body=Vec<(DocumentElementUri,Notation)>,content_type="application/json"),
            BError
        )
    )]
    pub async fn notations(
        axum::extract::Query(uri): axum::extract::Query<ftml_uris::components::LeafUriParameters>,
    ) -> Result<axum::response::Json<Vec<(DocumentElementUri, Notation)>>, String> {
        let uri = uri
            .get(flams_router_base::uris::get_uri)
            .map_err(|e| e.to_string())?;
        flams_router_content::server_fns::server::notations(uri.into())
            .await
            .map_err(|e| e.to_string())
            .map(Into::into)
    }

    #[derive(
        serde::Serialize,
        serde::Deserialize,
        utoipa::ToResponse,
        utoipa::ToSchema,
        Clone,
        PartialEq,
        Eq,
    )]
    #[schema(description = "The Title HTML for an element")]
    /// The HTML for a Title
    pub struct TitleHTML {
        /// The [`Css`](#ftml/models/Css) classes required to render the HTML
        css: Box<[Css]>,
        /// The HTML string of the title
        html: Box<str>,
    }

    #[axum::debug_handler]
    #[utoipa::path(
        get,
        path = "/v1/html/title",
        extensions(("x-badges" = json!([{"name":"HTML","color":"blue"}]))),
        tag = "HTML", // tags = ["html"]
        summary = "Title HTML",
        description = concat!("Returns the HTML title of some element.",narrative_uri_params!()),
        params(ftml_uris::components::NarrativeUriParameters),
        responses(
            (status=200,body=TitleHTML,content_type="application/json"),
            BError
        )
    )]
    /// Retrieve the HTML for a full [`Document`]
    pub async fn title(
        axum::extract::Query(uri): axum::extract::Query<
            ftml_uris::components::NarrativeUriParameters,
        >,
    ) -> Result<axum::response::Json<TitleHTML>, String> {
        let uri = uri
            .get(flams_router_base::uris::get_uri)
            .map_err(|e| e.to_string())?;
        let (css, html) = flams_router_content::server_fns::server::title(uri.into())
            .await
            .map_err(|e| e.to_string())?;
        Ok(TitleHTML {
            css: insert_base_url(css),
            html,
        }
        .into())
    }

    #[derive(serde::Serialize, serde::Deserialize, Clone, PartialEq, Eq, utoipa::IntoParams)]
    #[into_params(style = Form, parameter_in = Query)]
    pub struct OptionalArchiveIdParams {
        /// The [`ArchiveId`](#ftml/models/ArchiveId) of the group
        r#in: Option<ArchiveId>,
    }

    #[derive(serde::Serialize, serde::Deserialize, utoipa::ToResponse, utoipa::ToSchema, Clone)]
    #[schema(description = "The archives and archive groups (in some group)")]
    /// The archives and archive groups (in some group)
    pub struct ArchiveGroupEntries {
        /// groups
        groups: Vec<ArchiveGroupData>,
        /// archives
        archives: Vec<ArchiveData>,
    }

    #[axum::debug_handler]
    #[utoipa::path(
        get,
        path = "/v1/archives/archives",
        extensions(("x-badges" = json!([{"name":"archives","color":"blueviolet"}]))),
        tag = "Archives", // tags = ["html"]
        summary = "Archives and Archive Groups",
        description = "Returns the archives and archive groups at the top level or directly in the given archive group with the provided id.\n\n\
            File data is only returned if authenticated.
        ",
        params(OptionalArchiveIdParams),
        responses(
            (status=200,body=ArchiveGroupEntries,content_type="application/json"),
            // TODO errors
        )
    )]
    pub async fn group_entries(
        axum::extract::Query(OptionalArchiveIdParams { r#in: id }): axum::extract::Query<
            OptionalArchiveIdParams,
        >,
    ) -> Result<axum::response::Json<ArchiveGroupEntries>, String> {
        flams_router_backend::server_fns::server::group_entries(id)
            .await
            .map(|(groups, archives)| ArchiveGroupEntries { groups, archives }.into())
            .map_err(|e| e.to_string())
    }

    #[derive(serde::Serialize, serde::Deserialize, Clone, PartialEq, Eq, utoipa::IntoParams)]
    #[into_params(style = Form, parameter_in = Query)]
    pub struct ArchivePathParams {
        /// The [`ArchiveId`](#ftml/models/ArchiveId) of the archive
        archive: ArchiveId,
        /// The path of the subdirectory
        path: Option<String>,
    }

    #[derive(serde::Serialize, serde::Deserialize, utoipa::ToResponse, utoipa::ToSchema, Clone)]
    #[schema(description = "The directories and files in some archive (or subdirectory)")]
    /// The directories and files in some archive (or subdirectory)
    pub struct ArchiveEntries {
        /// directories
        directories: Vec<DirectoryData>,
        /// files
        files: Vec<FileData>,
    }

    #[axum::debug_handler]
    #[utoipa::path(
        get,
        path = "/v1/archives/files",
        extensions(("x-badges" = json!([{"name":"archives","color":"blueviolet"}]))),
        tag = "Archives", // tags = ["html"]
        summary = "Directories and Files",
        description = "Returns the directories and files in the given archive at the top level or directly in the given subdirectory.\n\n\
            File data is only returned if authenticated.
        ",
        params(ArchivePathParams),
        responses(
            (status=200,body=ArchiveEntries,content_type="application/json"),
            // TODO errors
        )
    )]
    pub async fn archive_entries(
        axum::extract::Query(ArchivePathParams { archive, path }): axum::extract::Query<
            ArchivePathParams,
        >,
    ) -> Result<axum::response::Json<ArchiveEntries>, String> {
        flams_router_backend::server_fns::server::archive_entries(archive, path)
            .await
            .map(|(directories, files)| ArchiveEntries { directories, files }.into())
            .map_err(|e| e.to_string())
    }

    #[derive(serde::Serialize, serde::Deserialize, Clone, PartialEq, Eq, utoipa::IntoParams)]
    #[into_params(style = Form, parameter_in = Query)]
    pub struct ArchiveIdParams {
        /// The [`ArchiveId`](#ftml/models/ArchiveId)
        id: ArchiveId,
    }

    #[axum::debug_handler]
    #[utoipa::path(
        get,
        path = "/v1/archives/download",
        extensions(("x-badges" = json!([{"name":"archives","color":"blueviolet"}]))),
        tag = "Archives", // tags = ["html"]
        summary = "Full Archive",
        description = "An entire archive's contents, including generated artifacts, as a gziped byte stream",
        params(ArchiveIdParams),
        responses(
            (status=200,content_type="application/gzip"),
            // TODO errors
        )
    )]
    pub async fn download(
        axum::extract::Query(ArchiveIdParams { id }): axum::extract::Query<ArchiveIdParams>,
    ) -> Result<impl axum::response::IntoResponse, String> {
        let stream = GlobalBackend
            .with_local_archive(&id, |a| a.map(flams_system::zip::zip))
            .ok_or_else(|| format!("No archive with id {id} found!"))?;
        Ok(axum::body::Body::from_stream(stream))
    }

    #[derive(serde::Serialize, serde::Deserialize, utoipa::ToResponse, utoipa::ToSchema, Clone)]
    #[schema(description = "The directories and files in some archive (or subdirectory)")]
    /// Index of primary documents/types of archives
    pub struct FullArchiveIndex {
        index: Vec<flams_backend_types::archive_json::ArchiveIndex>,
        /// institutions referenced in or associated with the archive index
        institutions: Vec<Institution>,
    }

    #[axum::debug_handler]
    #[utoipa::path(
        get,
        path = "/v1/archives/index",
        extensions(("x-badges" = json!([{"name":"archives","color":"blueviolet"}]))),
        tag = "Archives", // tags = ["html"]
        summary = "Archive Index",
        description = "Returns primary documents (books, full course notes) or \"types\" (module library, problem collection,...) of archives.",
        responses(
            (status=200,body=FullArchiveIndex,content_type="application/json"),
            // TODO errors
        )
    )]
    pub async fn archive_index() -> axum::response::Json<FullArchiveIndex> {
        let (institutions, index) =
            flams_math_archives::manager::ArchiveManager::index_async::<flams_system::TokioEngine>(
                || flams_system::settings::Settings::get().external_url(),
            )
            .await;
        FullArchiveIndex {
            index,
            institutions,
        }
        .into()
    }

    #[derive(
        Default, serde::Serialize, serde::Deserialize, Clone, PartialEq, Eq, utoipa::IntoParams,
    )]
    #[into_params(style = Form, parameter_in = Query)]
    pub struct SparqlParams {
        /// whether to URL-decode URIs in the response (technically violates the RDF-IRI specification);
        /// true by default.
        decode_uris: Option<bool>,
    }

    #[axum::debug_handler]
    #[utoipa::path(
        post,
        path = "/v1/content/sparql",
        extensions(("x-badges" = json!([{"name":"content","color":"cyan"}]))),
        tag = "Content", // tags = ["html"]
        summary = "SPARQL Query",
        description = "Query the RDF triple store. FTML URIs must be made valid IRIs by URL-escaping\
        invalid characters withing the components (most notably `%20` for space characters).\n\n\
        The following namespace abbreviations are predefined:\n\
        - `rdf`: `http://www.w3.org/1999/02/22-rdf-syntax-ns#`\n\
        - `rdfs`: `http://www.w3.org/2000/01/rdf-schema#`\n\
        - `dc`: `http://purl.org/dc/terms#`\n\
        - `ulo`: `http://mathhub.info/ulo#`\n\n\
        See [here](https://flexiformal.github.io/ftml/ulo/index.html) for the ULO ontology used for FTML content.",
        params(SparqlParams),
        request_body(content=String,content_type="application/sparql-query",example="SELECT ?x ?y WHERE {\n\
          ?x rdf:type ulo:declaration .\n\
          ?y rdf:type ulo:notation .\n\
          ?y ulo:notation-for ?x.\n\
        }\nLIMIT 10"),
        responses(
            (status=200,body=flams_backend_types::sparql::SparqlResult,content_type="application/sparql-results+json"),
            BError
        )
    )]
    pub async fn sparql(
        axum::extract::Query(SparqlParams { decode_uris }): axum::extract::Query<SparqlParams>,
        query: String,
    ) -> Result<axum::response::Json<flams_backend_types::sparql::SparqlResult>, String> {
        use flams_math_archives::backend::GlobalBackend;
        use flams_math_archives::triple_store::sparql::QueryResult;
        use flams_system::TokioEngine;
        /*let query: Vec<u8> = axum::body::to_bytes(query, usize::MAX)
            .await
            .map_err(|e| e.to_string())?
            .into();
        let query = String::from_utf8_lossy_owned(query);*/
        tracing::info!("Query: {query} (decode_uris: {decode_uris:?})");
        let decode_uris = decode_uris.unwrap_or(true);
        let r = tokio::task::spawn_blocking(move || {
            GlobalBackend
                .triple_store()
                .query_str::<TokioEngine>(&query)
                .map(|q| QueryResult::into_json(q, decode_uris))
        })
        .await; //.in_current_span().await;
        match r {
            Ok(Ok(r)) => Ok(r.into()),
            //Ok(Ok(Err(e))) => Err(ServerFnError::WrappedServerError(e.to_string())),
            Ok(Err(e)) => Err(e.to_string()),
            Err(e) => Err(e.to_string()),
        }
    }
}

pub fn get_openapi() -> axum::Router<super::ServerState> {
    //const SCALAR_JS: &str = include_str!("scalar.js");
    const SCALAR_HTML: &str = include_str!("scalar.html");
    #[derive(utoipa::OpenApi)]
    #[openapi(
        info(
            title = "FLAMS",
            description = r#"<span data-ftml-term="OMID" data-ftml-head="http://mathhub.info?a=sTeX/ComputerScience/Software&p=mod/systems&m=FLAMS&s=Flams" data-ftml-comp>𝖥𝖫∀𝖬∫</span> - Flexiformal Annotation Management System"#,  // Markdown allowed; or include_str!("api.md")
            contact(name = "Dennis Müller", url = "https://github.com/FlexiFormal/FLAMS"),
            //license(name = "…", identifier = "…"),
            // version = "…"   // defaults to CARGO_PKG_VERSION of this crate
        ),
        components(schemas(
            ftml_uris::ArchiveId,ftml_uris::UriPath,ftml_uris::SimpleUriName,ftml_uris::Language,
            ftml_uris::LeafUri,ftml_uris::NarrativeUri,
            ftml_ontology::terms::ComponentVar,
            ftml_ontology::domain::modules::Module,ftml_ontology::narrative::elements::ParagraphOrProblemKind,
            ftml_ontology::narrative::elements::Notation,flams_backend_types::archives::DirectoryData,
            flams_backend_types::archives::FileData,flams_backend_types::archives::ArchiveData,
            flams_backend_types::archives::ArchiveGroupData,
            flams_backend_types::sparql::SparqlResult,
            flams_backend_types::sparql::SparqlResultTerm
        )),
        tags(
            (name = "Archives", description =
                "Organizational data - Archives, source directories/files, etc."),
            (name = "Content", description =
                "Documents, Modules, and related content (as JSON)"),
            (name = "HTML", description =
                "Documents, Fragments, and other things represented as HTML + CSS"),
            (name = "Terms",description = "Types related to FTML Terms"),
            (name = "Narration",description = "Types related to the narrative model of FTML"),
            (name="Domain",description = "Types related to the domain model"),
            (name="URIs",description = "Types related to URIs, URI components, and identifiers.\n\nAll types are encoded as JSON strings")
        ),
        external_docs(url = "https://flexiformal.github.io/FLAMS", description = "Source & docs"),
    )]
    struct FlamsApi;

    let (app, mut open_api) =
        utoipa_axum::router::OpenApiRouter::<super::ServerState>::with_openapi(
            <FlamsApi as utoipa::OpenApi>::openapi(),
        )
        .routes(utoipa_axum::routes!(routes::document_json))
        .routes(utoipa_axum::routes!(routes::document_html))
        .routes(utoipa_axum::routes!(routes::toc))
        .routes(utoipa_axum::routes!(routes::module_json))
        .routes(utoipa_axum::routes!(routes::element_html))
        .routes(utoipa_axum::routes!(routes::los))
        .routes(utoipa_axum::routes!(routes::notations))
        .routes(utoipa_axum::routes!(routes::title))
        .routes(utoipa_axum::routes!(routes::group_entries))
        .routes(utoipa_axum::routes!(routes::archive_entries))
        .routes(utoipa_axum::routes!(routes::download))
        .routes(utoipa_axum::routes!(routes::archive_index))
        .routes(utoipa_axum::routes!(routes::sparql))
        .split_for_parts();
    open_api.servers = Some(vec![
        utoipa::openapi::ServerBuilder::new()
            .url(
                flams_system::settings::Settings::get()
                    .external_url()
                    .trim_end_matches('/'),
            )
            .description(Some("this server"))
            .build(),
        utoipa::openapi::ServerBuilder::new()
            .url("https://mathhub.info")
            .description(Some("MathHub.info"))
            .build(),
    ]);
    let open_api = {
        //utoipa::openapi::OpenApi = serde_json::from_value({
        let mut v = serde_json::to_value(&open_api).expect("serializable");
        ref_tuple_elements(&mut v);
        scalar_friendly_tuples(&mut v);
        tidy_tagged_variants(&mut v);
        tag_models(&mut v);
        tag_groups(&mut v);
        v
    }; //).expect("round-trips");
    app.merge(
        <utoipa_scalar::Scalar<_> as utoipa_scalar::Servable<_>>::with_url("/docs", open_api)
            .custom_html(
                SCALAR_HTML.replace(
                    "%%BACKEND_URL%%",
                    flams_system::settings::Settings::get()
                        .external_url()
                        .trim_end_matches('/'),
                ),
            ),
    )
    //.merge(utoipa_rapidoc::RapiDoc::new("/api-docs/openapi.json").path("/rapidoc"))
    //.merge(utoipa_swagger_ui::SwaggerUi::new("/docs").url("/api-docs/openapi.json", open_api))
    /*.route(
        "/api-docs/scalar.js",
        axum::routing::get(|| async {
            (
                [
                    (http::header::CONTENT_TYPE, "text/javascript; charset=utf-8"),
                    (
                        http::header::CACHE_CONTROL,
                        "public, max-age=31536000, immutable",
                    ),
                ],
                SCALAR_JS,
            )
        }),
    ) */
}

fn scalar_friendly_tuples(v: &mut serde_json::Value) {
    use serde_json::{Value, json};
    /// Display name of a schema: its title, `$ref` name, the non-null branch of a
    /// `oneOf [T, null]`, or its type.
    fn label(s: &Value) -> Option<String> {
        if let Some(t) = s.get("title").and_then(Value::as_str) {
            return Some(t.to_owned());
        }
        if let Some(r) = s.get("$ref").and_then(Value::as_str) {
            return r.rsplit('/').next().map(str::to_owned);
        }
        if let Some(Value::Array(alts)) = s.get("oneOf") {
            let null = json!({ "type": "null" });
            let non_null: Vec<_> = alts.iter().filter(|a| **a != null).collect();
            if non_null.len() == 1 {
                return label(non_null[0]);
            }
        }
        s.get("type").and_then(Value::as_str).map(str::to_owned)
    }
    match v {
        Value::Object(m) => {
            if let (Some(Value::Array(prefix)), Some(Value::Bool(false))) =
                (m.get("prefixItems"), m.get("items"))
            {
                let n = prefix.len();
                // positional titles only on the display copies, not on prefixItems
                let entries: Vec<Value> = prefix
                    .iter()
                    .enumerate()
                    .map(|(i, p)| {
                        let mut e = p.clone();
                        if let (Some(o), Some(l)) = (e.as_object_mut(), label(p)) {
                            o.insert("title".into(), format!("[{i}] {l}").into());
                        }
                        e
                    })
                    .collect();
                m.insert("items".into(), json!({ "anyOf": entries }));
                m.insert("minItems".into(), n.into());
                m.insert("maxItems".into(), n.into());
            }
            m.values_mut().for_each(scalar_friendly_tuples);
        }
        Value::Array(a) => a.iter_mut().for_each(scalar_friendly_tuples),
        _ => {}
    }
}

/// Externally tagged enum variants (`{"Variant": payload}`): use the variant name as `title`
/// (Scalar's oneOf labels) and drop the wrapper description if it just repeats the payload's.
fn tidy_tagged_variants(v: &mut serde_json::Value) {
    use serde_json::Value;
    /// The variant name of a oneOf/anyOf alternative, if recognizable:
    /// - internally tagged (`#[serde(tag = "…")]`): a required property fixed to a single
    ///   string value (`enum: ["Part"]` or `const: "Part"`) → that value;
    /// - externally tagged: `{properties: {Name: …}, required: [Name]}` → `Name`.
    fn variant_name(
        o: &serde_json::Map<String, serde_json::Value>,
    ) -> Option<(String, Option<String>)> {
        use serde_json::Value;
        let props = o.get("properties")?.as_object()?;
        let req = o.get("required")?.as_array()?;
        // internally tagged: look for a required, single-valued string property
        for r in req.iter().filter_map(Value::as_str) {
            let p = props.get(r)?;
            let single = p
                .get("const")
                .and_then(Value::as_str)
                .or_else(|| match p.get("enum") {
                    Some(Value::Array(vs)) if vs.len() == 1 => vs[0].as_str(),
                    _ => None,
                });
            if let Some(name) = single {
                return Some((name.to_owned(), None)); // no payload property to compare descriptions with
            }
        }
        // externally tagged
        match (props.len(), req.as_slice()) {
            (1, [Value::String(r)]) if props.contains_key(r) => Some((r.clone(), Some(r.clone()))),
            _ => None,
        }
    }
    match v {
        Value::Object(m) => {
            for key in ["oneOf", "anyOf"] {
                if let Some(Value::Array(alts)) = m.get_mut(key) {
                    for alt in alts.iter_mut().filter_map(Value::as_object_mut) {
                        let Some((variant, payload)) = variant_name(alt) else {
                            continue;
                        };
                        alt.entry("title").or_insert_with(|| variant.clone().into());
                        let inner_desc = payload
                            .as_ref()
                            .and_then(|p| alt["properties"][p].get("description").cloned());
                        if alt.get("description").is_none()
                            || alt.get("description") == inner_desc.as_ref()
                        {
                            alt.insert("description".into(), "".into());
                        }
                    }
                }
            }
            m.values_mut().for_each(tidy_tagged_variants);
        }
        Value::Array(a) => a.iter_mut().for_each(tidy_tagged_variants),
        _ => {}
    }
}
/// utoipa always inlines tuple elements. Where an element (or the non-null branch of an
/// `Option<T>` element) is identical to a registered component, replace it with a `$ref` so
/// Scalar labels it by name and links to the model. Must run *before* `scalar_friendly_tuples`.
fn ref_tuple_elements(v: &mut serde_json::Value) {
    use serde_json::{Value, json};
    fn label(s: &Value) -> Option<String> {
        s.get("$ref")
            .and_then(Value::as_str)
            .and_then(|r| r.rsplit('/').next())
            .map(str::to_owned)
            .or_else(|| s.get("title").and_then(Value::as_str).map(str::to_owned))
            .or_else(|| s.get("type").and_then(Value::as_str).map(str::to_owned))
    }
    fn walk(x: &mut Value, as_ref: &dyn Fn(&Value) -> Option<Value>) {
        match x {
            Value::Object(m) => {
                if let Some(Value::Array(items)) = m.get_mut("prefixItems") {
                    for it in items.iter_mut() {
                        if let Some(r) = as_ref(it) {
                            *it = r;
                            continue;
                        }
                        let Some(obj) = it.as_object_mut() else {
                            continue;
                        };
                        let contains_title = obj.contains_key("title");
                        if let Some(Value::Array(alts)) = obj.get_mut("oneOf") {
                            for a in alts.iter_mut() {
                                if let Some(r) = as_ref(a) {
                                    *a = r;
                                }
                            }
                            let null = json!({ "type": "null" });
                            let non_null: Vec<_> = alts.iter().filter(|a| **a != null).collect();
                            if alts.len() == 2
                                && non_null.len() == 1
                                && !contains_title
                                && let Some(l) = label(non_null[0])
                            {
                                obj.insert("title".into(), format!("{l} | null").into());
                            }
                        }
                    }
                }
                m.values_mut().for_each(|c| walk(c, as_ref));
            }
            Value::Array(a) => a.iter_mut().for_each(|c| walk(c, as_ref)),
            _ => {}
        }
    }
    let comps: Vec<(String, Value)> = v
        .pointer("/components/schemas")
        .and_then(Value::as_object)
        .map_or_default(|m| m.iter().map(|(k, s)| (k.clone(), s.clone())).collect());
    let as_ref = |s: &Value| {
        comps
            .iter()
            .find(|(_, c)| c == s)
            .map(|(n, _)| json!({ "$ref": format!("#/components/schemas/{n}") }))
    };
    walk(v, &as_ref);
}

const MODEL_TAGS: &[(&str, &str)] = &[
    ("DataRef_GradingNote", "Narration"),
    ("DataRef_Notation", "Narration"),
    ("DataRef_Solutions", "Narration"),
    ("DataRef_String", "Narration"),
    ("Document", "Narration"),
    ("DocumentCounter", "Narration"),
    ("DocumentElement", "Narration"),
    ("DocumentKind", "Narration"),
    ("DocumentStyle", "Narration"),
    ("DocumentStyles", "Narration"),
    ("DocumentTerm", "Narration"),
    ("LogicalParagraph", "Narration"),
    ("NodeOrText", "Narration"),
    ("Notation", "Narration"),
    ("NotationComponent", "Narration"),
    ("NotationNode", "Narration"),
    ("NotationReference", "Narration"),
    ("ParagraphFormatting", "Narration"),
    ("ParagraphKind", "Narration"),
    ("ParagraphOrProblemKind", "Narration"),
    ("ParagraphStep", "Narration"),
    ("Problem", "Narration"),
    ("ProblemData", "Narration"),
    ("Section", "Narration"),
    ("SectionLevel", "Narration"),
    ("Slide", "Narration"),
    ("TocElem", "Narration"),
    ("VariableNotationReference", "Narration"),
    ("ArgumentMode", "Domain"),
    ("ArgumentSpec", "Domain"),
    ("Assignment", "Domain"),
    ("AssocType", "Domain"),
    ("ComponentVar", "Domain"),
    ("Declaration", "Domain"),
    ("MathStructure", "Domain"),
    ("Morphism", "Domain"),
    ("Module", "Domain"),
    ("NestedModule", "Domain"),
    ("StructureDeclaration", "Domain"),
    ("StructureExtension", "Domain"),
    ("Symbol", "Domain"),
    ("SymbolData", "Domain"),
    ("VariableData", "Domain"),
    ("VariableDeclaration", "Domain"),
    ("AnyOpaque", "Terms"),
    ("Application", "Terms"),
    ("ApplicationTerm", "Terms"),
    ("Argument", "Terms"),
    ("Binding", "Terms"),
    ("BindingTerm", "Terms"),
    ("BoundArgument", "Terms"),
    ("ComponentVar", "Terms"),
    ("MaybeSequence_ComponentVar", "Terms"),
    ("MaybeSequence_Term", "Terms"),
    ("MutableTerm", "Terms"),
    ("Numeric", "Terms"),
    ("Opaque", "Terms"),
    ("OpaqueNode", "Terms"),
    ("OpaqueTerm", "Terms"),
    ("RecordField", "Terms"),
    ("RecordFieldTerm", "Terms"),
    ("Term", "Terms"),
    ("TermContainer", "Terms"),
    ("Variable", "Terms"),
    ("VarOrSym", "Terms"),
    ("ArchiveId", "URIs"),
    ("ArchiveUri", "URIs"),
    ("BaseUri", "URIs"),
    ("DocumentElementUri", "URIs"),
    ("DocumentUri", "URIs"),
    ("Id", "URIs"),
    ("LeafUri", "URIs"),
    ("ModuleUri", "URIs"),
    ("NarrativeUri", "URIs"),
    ("PathUri", "URIs"),
    ("SimpleUriName", "URIs"),
    ("SymbolUri", "URIs"),
    ("Uri", "URIs"),
    ("UriName", "URIs"),
    ("UriPath", "URIs"),
    ("ArchiveData", "Auxiliary"),
    ("ArchiveEntries", "Auxiliary"),
    ("ArchiveGroupData", "Auxiliary"),
    ("ArchiveGroupEntries", "Auxiliary"),
    ("ArchiveIndex", "Auxiliary"),
    ("Css", "Auxiliary"),
    ("CognitiveDimension", "Auxiliary"),
    ("DirectoryData", "Auxiliary"),
    ("DocumentHTML", "Auxiliary"),
    ("DocumentRange", "Auxiliary"),
    ("ElementHTML", "Auxiliary"),
    ("FileData", "Auxiliary"),
    ("FileStateSummary", "Auxiliary"),
    ("Float64", "Auxiliary"),
    ("FullArchiveIndex", "Auxiliary"),
    ("HashMap_String_SparqlResultTerm", "Auxiliary"),
    ("Institution", "Auxiliary"),
    ("Language", "Auxiliary"),
    ("Permutation", "Auxiliary"),
    ("SourcePos", "Auxiliary"),
    ("SourceRange", "Auxiliary"),
    ("SparqlResult", "Auxiliary"),
    ("SparqlResultBindings", "Auxiliary"),
    ("SparqlResultTriple", "Auxiliary"),
    ("SparqlResultsHead", "Auxiliary"),
    ("SparqlResultTerm", "Auxiliary"),
    ("Timestamp", "Auxiliary"),
    ("TitleHTML", "Auxiliary"),
    ("Toc", "Auxiliary"),
];

/// Moves models into Scalar tag sections (`x-tags`) and rewrites `#ftml/models/<Name>`
/// links to the new `#ftml/tag/<tag-slug>/models/<Name>` anchors.
/// Tags not yet declared in the top-level `tags` are appended (Scalar silently drops
/// models whose tag isn't declared).
#[allow(clippy::single_match_else)]
fn tag_models(v: &mut serde_json::Value) {
    use serde_json::Value;
    const PREFIX: &str = "#ftml/models/";
    // Scalar's tag slug: lowercase, runs of non-alphanumerics -> '-'
    fn slug(tag: &str) -> String {
        let mut s = String::with_capacity(tag.len());
        for c in tag.chars() {
            if c.is_alphanumeric() {
                s.extend(c.to_lowercase());
            } else if !s.is_empty() && !s.ends_with('-') {
                s.push('-');
            }
        }
        if s.ends_with('-') {
            s.pop();
        }
        s
    }
    fn rewrite(v: &mut Value) {
        match v {
            Value::String(s) if s.contains(PREFIX) => {
                let mut out = String::with_capacity(s.len());
                let mut rest = s.as_str();
                while let Some(i) = rest.find(PREFIX) {
                    out.push_str(&rest[..i]);
                    let after = &rest[i + PREFIX.len()..];
                    let end = after
                        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
                        .unwrap_or(after.len());
                    let name = &after[..end];
                    match MODEL_TAGS.iter().find(|(tp, _)| *tp == name) {
                        Some((_, tag)) => {
                            out.push_str("#ftml/tag/");
                            out.push_str(&slug(tag));
                            out.push_str("/models/");
                        }
                        None => out.push_str(PREFIX),
                    }
                    out.push_str(name);
                    rest = &after[end..];
                }
                out.push_str(rest);
                *s = out;
            }
            Value::Array(a) => a.iter_mut().for_each(rewrite),
            Value::Object(o) => o.values_mut().for_each(rewrite),
            _ => {}
        }
    }

    if let Some(schemas) = v
        .pointer_mut("/components/schemas")
        .and_then(Value::as_object_mut)
    {
        for (tp, tag) in MODEL_TAGS {
            match schemas.get_mut(*tp).and_then(Value::as_object_mut) {
                Some(s) => match s
                    .entry("x-tags")
                    .or_insert_with(|| Value::Array(Vec::new()))
                {
                    Value::Array(tags) if !tags.iter().any(|t| t == tag) => {
                        tags.push((*tag).into());
                    }
                    _ => {}
                },
                None => tracing::warn!("tag_models: no schema named {tp}"),
            }
        }
    }
    if let Some(root) = v.as_object_mut()
        && let Value::Array(tags) = root
            .entry("tags")
            .or_insert_with(|| Value::Array(Vec::new()))
    {
        for (_, tag) in MODEL_TAGS {
            if !tags
                .iter()
                .any(|t| t.get("name").and_then(Value::as_str) == Some(tag))
            {
                tags.push(serde_json::json!({ "name": tag }));
            }
        }
    }

    // Per-tag "Models" card (same markup as Scalar's "Operations" card), appended to the
    // tag's description; scalar.html moves it into the right-hand column. Runs before
    // `rewrite`, so the `#ftml/models/..` links get rewritten to the tagged anchors.
    fn esc(s: &str) -> String {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    }
    let mut cards: Vec<(&str, String)> = Vec::new();
    if let Some(schemas) = v.pointer("/components/schemas").and_then(Value::as_object) {
        for (tp, tag) in MODEL_TAGS {
            let Some(schema) = schemas.get(*tp) else {
                continue;
            };
            let summary = schema
                .get("description")
                .and_then(Value::as_str)
                .and_then(|d| d.lines().map(str::trim).find(|l| !l.is_empty()))
                .unwrap_or("");
            let li = format!(
                r#"<li><a href="{PREFIX}{tp}" title="{tp}"><span class="ftml-model-name">{tp}</span></a><p class="ftml-model-summary">{s}</p></li>"#,
                s = esc(summary)
            );
            match cards.iter_mut().find(|(t, _)| **t == **tag) {
                Some((_, lis)) => lis.push_str(&li),
                None => cards.push((tag, li)),
            }
        }
    }
    if let Some(tags) = v.get_mut("tags").and_then(Value::as_array_mut) {
        for (tag, lis) in cards {
            let Some(t) = tags
                .iter_mut()
                .find(|t| t.get("name").and_then(Value::as_str) == Some(tag))
                .and_then(Value::as_object_mut)
            else {
                continue;
            };
            if let Value::String(d) = t.entry("description").or_insert_with(|| "".into()) {
                if !d.is_empty() {
                    d.push_str("\n\n");
                }
                // must stay on one line: a blank line would end the markdown HTML block
                d.push_str(&format!(
                    concat!(
                        r#"<div class="ftml-models-card scalar-card bg-b-2 flex flex-col divide-y rounded-xl border">"#,
                        r#"<div class="scalar-card-content scalar-card-header flex flex-wrap gap-y-1 leading-[22px] font-medium py-[6.75px] px-3 shrink-0 first:rounded-t-[inherit]">"#,
                        r#"<div class="scalar-card-header-title min-w-0 flex-auto">Models</div></div>"#,
                        r#"<div class="scalar-card-content flex overflow-auto custom-scroll max-h-[60vh] last:rounded-b-[inherit]">"#,
                        r#"<ul>{}</ul></div></div>"#
                    ),
                    lis
                ));
            }
        }
    }
    rewrite(v);
}

const TAG_GROUPS: &[(&str, &[&str])] = &[
    ("Endpoints", &["Archives", "HTML", "Content"]),
    (
        "Types",
        &["Narration", "Domain", "Terms", "URIs", "Auxiliary"],
    ),
];

fn tag_groups(v: &mut serde_json::Value) {
    let groups: Vec<_> = TAG_GROUPS
        .iter()
        .map(|(name, tags)| serde_json::json!({ "name": name, "tags": tags }))
        .collect();
    if let Some(root) = v.as_object_mut() {
        root.insert("x-tagGroups".into(), groups.into());
    }

    if let Some(tags) = v["tags"].as_array() {
        for t in tags.iter().filter_map(|t| t["name"].as_str()) {
            if !TAG_GROUPS.iter().any(|(_, ts)| ts.contains(&t)) {
                tracing::warn!("tag {t:?} is in no x-tagGroup and will be hidden by Scalar");
            }
        }
    }
}
