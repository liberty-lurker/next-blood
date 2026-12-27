//! Native route handlers. Next owns matching, the worker only accepts a compiled route ID.
use tokio_util::sync::CancellationToken;
use turbopack_blood::{BuildMode, SourceSet, Toolchain, route_sources};

use super::*;

#[turbo_tasks::value(shared)]
pub(super) struct BloodEndpoint {
    pub(super) project: ResolvedVc<Project>,
    pub(super) page: AppPage,
    pub(super) path: FileSystemPath,
}

#[turbo_tasks::value(shared)]
struct Bundle {
    routes: Vec<(FileSystemPath, Vec<RcStr>, ResolvedVc<SourceSet>)>,
    name: RcStr,
    asset: ResolvedVc<Box<dyn OutputAsset>>,
}

// The package, lock and entry point belong to Next. The compiler resolves public
// functions in each exact route file, type-checks all generated calls and links once.
const WORKER: &str = include_str!("../templates/blood/main.blood");
const METHODS: &[&str] = &["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS"];

/// Blood's Exchange is monomorphic. Generate a closed enum of the exact state
/// types used by this executable, keeping buffered handlers on the Reply path.
#[derive(Default)]
struct Dispatch {
    handlers: String,
    streams: Vec<String>,
}

impl Dispatch {
    fn register(&mut self, id: usize, method: &str, name: &str, streaming: bool) {
        self.handlers.push_str(&format!(
            "        if route == \"{id}\" && method == \"{method}\" {{\n"
        ));
        if streaming {
            let index = self.streams.len();
            self.streams.push(name.to_owned());
            self.handlers.push_str(&format!(
                r#"            let (head, state) = {name}(req)
            put(streams, meta.request_id, Active.S{index}(move state))
            return .Pull {{ head }}
"#
            ));
        } else {
            self.handlers
                .push_str(&format!("            return .Reply({name}(req))\n"));
        }
        self.handlers.push_str("        }\n");
    }

    fn render(self) -> String {
        let source = WORKER.replace("        // NEXT_DISPATCH", &self.handlers);
        if self.streams.is_empty() {
            return source;
        }
        let mut variants = String::new();
        let mut pulls = String::new();
        let mut closes = String::new();
        for (index, name) in self.streams.iter().enumerate() {
            variants.push_str(&format!("    S{index}({name}State),\n"));
            pulls.push_str(&format!(
                r#"            .S{index}(state) => {{
                let step = {name}_pull(mut state, mut out)
                put(streams, meta.request_id, Active.S{index}(move state))
                step
            }},
"#
            ));
            closes.push_str(&format!(
                "            .S{index}(state) => {name}_close(move state, reason),\n"
            ));
        }
        let state = include_str!("../templates/blood/streams.blood.in")
            .replace("    // NEXT_VARIANTS", &variants);
        let hooks = include_str!("../templates/blood/hooks.blood.in")
            .replace("            // NEXT_PULL", &pulls)
            .replace("            // NEXT_CLOSE", &closes);
        source
            .replace("// NEXT_STREAMS", &state)
            .replace("    // NEXT_HOOKS", &hooks)
            // Wait needs a future reactor turn even without further socket traffic.
            .replace("            // NEXT_TICK", "            tick_ms: .Some(25)")
    }
}

#[turbo_tasks::function(session_dependent)]
async fn bundle(project: ResolvedVc<Project>, dev: Option<FileSystemPath>) -> Result<Vc<Bundle>> {
    let cancel = CancellationToken::new();
    let _guard = cancel.clone().drop_guard();
    let (paths, mode) = if let Some(path) = dev {
        (vec![path], BuildMode::Development)
    } else {
        let app = (*project.app_project().await?).context("missing app directory")?;
        let mut paths = vec![];
        for entry in app.app_entrypoints().await?.values() {
            if let AppEntrypoint::AppBloodRoute { path, .. } = entry {
                paths.push(path.clone());
            }
        }
        paths.sort_by(|a, b| a.path.cmp(&b.path));
        (paths, BuildMode::Release)
    };
    let mut files = std::collections::BTreeMap::from([
        (
            "package.blood".to_owned(),
            include_str!("../templates/blood/package.blood").to_owned(),
        ),
        (
            "package.lock".to_owned(),
            include_str!("../templates/blood/package.lock").to_owned(),
        ),
        (
            "next.blood".to_owned(),
            include_str!("../templates/blood/next.blood").to_owned(),
        ),
        ("main.blood".to_owned(), WORKER.to_owned()),
    ]);
    let mut routes = vec![];
    for (id, path) in paths.into_iter().enumerate() {
        let sources = route_sources(path.parent()).to_resolved().await?;
        for (file, text) in sources.await?.files() {
            files.insert(format!("r{id}/{file}"), text.to_string());
        }
        routes.push((path, Vec::new(), sources));
    }
    let tool = Toolchain::discover(None, &cancel).await?;
    let mut analysis = tool
        .stage(
            files
                .iter()
                .map(|(k, v)| (k.as_str(), v.as_bytes()))
                .collect::<Vec<_>>(),
            &cancel,
        )
        .await?;
    let mut dispatch = Dispatch::default();
    let mut names = std::collections::BTreeSet::new();
    for (id, (path, methods, _)) in routes.iter_mut().enumerate() {
        let functions = analysis
            .functions(&format!("r{id}/route.blood"), &cancel)
            .await
            .with_context(|| format!("reading {}", path.path))?;
        let exports: std::collections::BTreeSet<_> = functions
            .iter()
            .map(|function| function.name.as_str())
            .collect();
        for name in &exports {
            if let Some(base) = name
                .strip_suffix("_pull")
                .or_else(|| name.strip_suffix("_close"))
                && let Some((_, method)) = base.rsplit_once('.')
                && METHODS.contains(&method)
            {
                ensure!(
                    exports.contains(base)
                        && exports.contains(format!("{base}_pull").as_str())
                        && exports.contains(format!("{base}_close").as_str()),
                    "{}: streaming requires public {method}, {method}_pull and {method}_close \
                     functions in route.blood",
                    path.path
                );
            }
        }
        for function in &functions {
            let name = &function.name;
            let Some((_, method)) = name.rsplit_once('.') else {
                continue;
            };
            if !METHODS.contains(&method) {
                continue;
            }
            ensure!(
                name.split('.').all(|part| !part.is_empty()
                    && part.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')),
                "invalid handler name {name}"
            );
            ensure!(
                names.insert(name.clone()),
                "duplicate Blood handler {name}. Use a distinct namespace per route"
            );
            ensure!(
                !methods.iter().any(|m: &RcStr| m.as_str() == method),
                "duplicate {method} in {}",
                path.path
            );
            methods.push(RcStr::from(method));
            dispatch.register(
                id,
                method,
                name,
                exports.contains(format!("{name}_pull").as_str()),
            );
        }
        ensure!(
            !methods.is_empty(),
            "{} must export a public HTTP method, e.g. pub fn GET(req: http.Request) -> \
             http.Response",
            path.path
        );
    }
    drop(analysis);
    files.insert("main.blood".to_owned(), dispatch.render());
    let mut compiler = tool
        .stage(
            files
                .iter()
                .map(|(k, v)| (k.as_str(), v.as_bytes()))
                .collect::<Vec<_>>(),
            &cancel,
        )
        .await?;
    let bytes = compiler
        .build("nextworker.main", mode, &cancel)
        .await
        .with_context(|| {
            format!(
                "Blood route inputs: {}",
                routes
                    .iter()
                    .enumerate()
                    .map(|(id, (p, _, _))| format!("r{id} = {}", p.parent().path))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })?;
    for (_, _, sources) in &routes {
        sources.await?.validate(&cancel).await?;
    }
    let file = FileContent::Content(
        File::from(bytes).with_permissions(turbo_tasks_fs::Permissions::Executable),
    )
    .cell();
    let content = AssetContent::file(file);
    let hash = content
        .hash(no_hash_salt(), HashAlgorithm::Xxh3Hash128Hex)
        .await?;
    let name = format!("blood-{hash}{}", std::env::consts::EXE_SUFFIX);
    let asset = VirtualOutputAsset::new(
        project.node_root().await?.join(&format!("server/{name}"))?,
        content,
    )
    .to_resolved()
    .await?;
    Ok(Bundle {
        routes,
        name: name.into(),
        asset: ResolvedVc::upcast(asset),
    }
    .cell())
}

#[turbo_tasks::value_impl]
impl Endpoint for BloodEndpoint {
    #[turbo_tasks::function]
    async fn output(self: Vc<Self>) -> Result<Vc<EndpointOutput>> {
        let this = self.await?;
        let project = this.project;
        let original_name = this.page.to_string();
        let entry = format!("app{original_name}.blood.native.json");
        let output_paths = EndpointOutputPaths::Native {
            entry_path: entry.clone().into(),
        }
        .resolved_cell();
        let empty_assets = OutputAssets::empty().to_resolved().await?;
        let empty = || {
            EndpointOutput {
                project,
                output_paths,
                output_assets: empty_assets,
                native_build: None,
                first_load_chunks: None,
            }
            .cell()
        };
        if !*project.next_config().blood_routes().await? {
            NativeRouteIssue {
                source: None,
                path: this.path.clone(),
                message: rcstr!("route.blood requires experimental.bloodRoutes: true"),
            }
            .resolved_cell()
            .emit();
            return Ok(empty());
        }
        let mode = *project.next_mode().await?;
        let dev = (!mode.is_production()).then(|| this.path.clone());
        let built = match bundle(*project, dev).await {
            Ok(value) => value,
            Err(error) => {
                NativeRouteIssue {
                    source: None,
                    path: this.path.clone(),
                    message: format!("{error:#}").into(),
                }
                .resolved_cell()
                .emit();
                return Ok(empty());
            }
        };
        let (id, (_, methods, sources)) = built
            .routes
            .iter()
            .enumerate()
            .find(|(_, (path, _, _))| *path == this.path)
            .context("missing route.blood")?;
        let node_root = project.node_root().owned().await?;
        let descriptor = serde_json::json!({ "executable": built.name, "route": id.to_string(), "methods": methods, "os": std::env::consts::OS, "arch": std::env::consts::ARCH });
        let descriptor_path = node_root.join(&format!("server/{entry}"))?;
        let executable_path = node_root.join(&format!("server/{}", built.name))?;
        let trace = serde_json::json!({ "version": 1, "files": [descriptor_path.parent().get_relative_path_to(&executable_path).context("native executable outside descriptor filesystem")?] });
        let mut assets = vec![built.asset];
        for (path, data) in [
            (node_root.join(&format!("server/{entry}.nft.json"))?, trace),
            (descriptor_path, descriptor),
        ] {
            let content = FileContent::Content(File::from(serde_json::to_string(&data)?)).cell();
            assets.push(ResolvedVc::upcast(
                VirtualOutputAsset::new(path, AssetContent::file(content))
                    .to_resolved()
                    .await?,
            ));
        }
        assets
            .push(create_app_paths_manifest(node_root, &original_name, entry.into(), mode).await?);
        sources.await?.validate(&CancellationToken::new()).await?;
        Ok(EndpointOutput {
            project,
            output_assets: Vc::<OutputAssets>::cell(assets).to_resolved().await?,
            output_paths,
            native_build: None,
            first_load_chunks: None,
        }
        .cell())
    }
    #[turbo_tasks::function]
    async fn server_changed(self: Vc<Self>) -> Result<Vc<FixintU64>> {
        Ok(self
            .project()
            .server_changed(*self.output().await?.output_assets))
    }
    #[turbo_tasks::function]
    async fn lazy_server_changed(self: Vc<Self>, key: RcStr) -> Result<Vc<FixintU64>> {
        Ok(self
            .project()
            .lazy_server_changed(*self.output().await?.output_assets, key))
    }
    #[turbo_tasks::function]
    fn client_changed(self: Vc<Self>) -> Vc<FixintU64> {
        // There is no client side output, so it never changes.
        Vc::cell(0)
    }
    #[turbo_tasks::function]
    fn entries(self: Vc<Self>) -> Vc<GraphEntries> {
        GraphEntries::empty()
    }
    #[turbo_tasks::function]
    fn module_graphs(self: Vc<Self>) -> Vc<ModuleGraphs> {
        Vc::cell(vec![])
    }
    #[turbo_tasks::function]
    fn project(&self) -> Vc<Project> {
        *self.project
    }
    #[turbo_tasks::function]
    fn traced_files(self: Vc<Self>) -> Vc<FileSystemPathVec> {
        Vc::cell(vec![])
    }
}
