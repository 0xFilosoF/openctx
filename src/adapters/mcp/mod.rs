//! A local read-only MCP session. The SDK handles framing, lifecycle and cancellation.
//! The application layer remains the sole implementation of evidence selection.

mod tools;

use {
    super::fs,
    crate::{app::Workspace, domain::*, retrieval},
    rmcp::{
        ErrorData, RoleServer, ServerHandler, ServiceExt,
        model::{
            CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
            ListToolsResult, PaginatedRequestParams, ProtocolVersion, ServerCapabilities,
            ServerConfig,
        },
        service::{RequestContext, ServerInitializeError},
        transport::async_rw::AsyncRwTransport,
    },
    std::{borrow::Cow, path::PathBuf, sync::Arc, time::Duration},
    time::OffsetDateTime,
    tokio::sync::Semaphore,
    tools::{MAX_RESULT, Operation},
};

/// Bind to the startup project. A config edit can change the authorization
/// boundary, so even a more permissive replacement requires an explicit restart.
struct Binding {
    root: PathBuf,
    file: Option<PathBuf>,
    config: Config,
    floor: Trust,
    handoff: Option<(OffsetDateTime, String)>,
}

fn changed() -> Error {
    Error::new(
        6,
        "SNAPSHOT_MISMATCH",
        "Workspace changed. Restart openctx mcp and refresh affected packets.",
    )
}

impl Binding {
    fn call(&self, op: Operation, mut request: Request) -> Result<CallToolResult> {
        if let Some(file) = &self.file {
            let fresh = fs::discover(&self.root, Some(file), None)?;
            if json_line(&fresh.config) != json_line(&self.config) {
                return Err(changed());
            }
        }
        let now = self
            .handoff
            .as_ref()
            .map_or_else(OffsetDateTime::now_utc, |(at, _)| *at);
        request.min_trust = Some(self.floor);
        if matches!(op, Operation::Pack) && request.budget.is_none() && request.max_bytes.is_none()
        {
            request.max_bytes = Some(self.config.selection.max_bytes.min(MAX_RESULT));
        }
        let mut req = request.resolve(&self.config, now, None)?;
        if matches!(op, Operation::Pack) {
            req = req.with_policies(&self.config);
        }
        // Scan on every call. No bodies or vectors survive between requests.
        let workspace = Workspace::load(fs::Project {
            root: self.root.clone(),
            config: self.config.clone(),
        })?;
        if self
            .handoff
            .as_ref()
            .is_some_and(|(_, snapshot)| snapshot != &workspace.index.snapshot)
        {
            return Err(changed());
        }
        req.verify(&workspace.index.snapshot)?;
        // A standalone CLI preview does not inherit the MCP trust floor.
        let requires_confirmation = req.policy.min_trust > Trust::Unverified;
        let result = match op {
            Operation::Pack => {
                let packet = workspace.deliver(&req, false, false)?;
                serde_json::from_str(&packet.bytes).map_err(|_| internal())?
            }
            Operation::Get(id) => workspace.get(&req, &id, false).map_err(|mut error| {
                // Follow replacements without parsing the human-readable error.
                let index = &workspace.index;
                if error.code == "NO_MATCH"
                    && let Some(&i) = index.ids.get(&id)
                    && let Ok((target, _)) = retrieval::redirect(index, i)
                    && retrieval::exclusion(&index.docs[target], &req) == Some("draft")
                {
                    let doc = &index.docs[target];
                    error.message = if requires_confirmation
                        || matches!(doc.freshness(req.as_of), "stale" | "malformed")
                    {
                        tools::OWNER_HINT
                    } else {
                        tools::DRAFT_HINT
                    }
                    .into();
                }
                error
            })?,
            Operation::Search(limit) => workspace.search(&req, false, limit, false)?,
            Operation::Impact => {
                let mut report = workspace.impact(&req)?;
                // Audit-only states are never exposed via MCP, even as reverse links.
                let visible = |v: &Value| {
                    v.as_str()
                        .and_then(|id| workspace.index.ids.get(id))
                        .is_some_and(|i| {
                            retrieval::exclusion(&workspace.index.docs[*i], &req).is_none()
                        })
                };
                for key in ["direct", "indirect"] {
                    if let Some(items) = report[key].as_array_mut() {
                        items.retain_mut(|item| {
                            if !visible(&item["id"]) {
                                return false;
                            }
                            if let Some(refs) =
                                item.get_mut("references").and_then(Value::as_array_mut)
                            {
                                refs.retain(visible);
                                return !refs.is_empty();
                            }
                            true
                        });
                    }
                }
                report
            }
        };
        let size = json_line(&result).len();
        if size > MAX_RESULT {
            return Err(Error::limit(
                "MCP evidence exceeds 256 KiB. Narrow the request or split the rule and retry.",
            ));
        }
        // Preserve the canonical CLI object and its first text copy. An empty
        // search in a draft-only workspace may have no matching omission.
        let guide = result["outcome"] == "empty"
            && !req.policy.allow_drafts
            && (result["omitted"].get("draft").is_some()
                || (!workspace.index.docs.is_empty()
                    && workspace.index.docs.iter().all(|d| d.status == "draft")));
        let mut reply = CallToolResult::structured(result);
        if guide {
            let hint = ContentBlock::text(if requires_confirmation {
                tools::OWNER_HINT
            } else {
                tools::EMPTY_HINT
            });
            if size + json_line(&hint).len() <= MAX_RESULT {
                reply.content.push(hint);
            }
        }
        Ok(reply)
    }
}

fn internal() -> Error {
    Error::new(1, "INTERNAL", "The local evidence request failed.")
}

/// Avoid attaching file contents, parser diagnostics or task strings to protocol errors.
fn failure(mut error: Error) -> CallToolResponse {
    error.details = None;
    if error.message.len() > 1024 {
        error.message = "Request failed. Check local configuration and inputs.".into();
    }
    CallToolResult::structured_error(json!(error)).into()
}

struct Server {
    binding: Arc<Binding>,
    permits: Arc<Semaphore>,
}

impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_instructions(tools::INSTRUCTIONS)
            .with_server_info(Implementation::new("openctx", env!("CARGO_PKG_VERSION")))
    }
    fn supported_protocol_versions(&self) -> Cow<'static, [ProtocolVersion]> {
        Cow::Borrowed(&[
            ProtocolVersion::V_2025_06_18,
            ProtocolVersion::V_2025_11_25,
            ProtocolVersion::V_2026_07_28,
        ])
    }
    async fn list_tools(
        &self,
        _: Option<PaginatedRequestParams>,
        _: RequestContext<RoleServer>,
    ) -> std::result::Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(tools::list()))
    }
    async fn call_tool(
        &self,
        call: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> std::result::Result<CallToolResponse, ErrorData> {
        let Some(tool) = tools::list().into_iter().find(|t| t.name == call.name) else {
            return Err(ErrorData::invalid_params("Unknown openctx tool.", None));
        };
        let (op, request) = match tools::decode(&tool, call.arguments.unwrap_or_default()) {
            Ok(args) => args,
            Err(error) => return Ok(failure(error)),
        };
        let Ok(permit) = self.permits.clone().try_acquire_owned() else {
            return Ok(failure(Error::limit(
                "Two calls are already in progress. Retry later.",
            )));
        };
        let binding = self.binding.clone();
        let cancelled = context.ct.clone();
        let work = tokio::task::spawn_blocking(move || {
            // The permit stays with a running scan even if its caller cancels.
            let _permit = permit;
            if context.ct.is_cancelled() {
                return Err(Error::limit("Call cancelled."));
            }
            binding.call(op, request)
        });
        let result = tokio::select! {
            biased;
            () = cancelled.cancelled() => Err(Error::new(5,"CANCELLED","MCP request cancelled.")),
            result = tokio::time::timeout(Duration::from_secs(15), work) => match result {
            Ok(Ok(value)) => value,
            Ok(Err(_)) => Err(internal()),
            Err(_) => Err(Error::limit(
                "MCP call timed out. Narrow the workspace and retry.",
            )),
            },
        };
        Ok(match result {
            Ok(value) => value.into(),
            Err(error) => failure(error),
        })
    }
}

/// Start the transport only on the explicit mcp command. EOF is a clean shutdown.
pub(crate) fn serve(
    project: fs::Project,
    file: Option<PathBuf>,
    minimum: Option<Trust>,
    as_of: Option<OffsetDateTime>,
) -> Result<()> {
    let handoff = as_of
        .map(|at| fs::scan(&project).map(|scan| (at, scan.id)))
        .transpose()?;
    let binding = Binding {
        root: project.root,
        file,
        floor: minimum
            .unwrap_or_default()
            .max(project.config.selection.min_trust),
        config: project.config,
        handoff,
    };
    let server = Server {
        binding: Arc::new(binding),
        permits: Arc::new(Semaphore::new(2)),
    };
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .max_blocking_threads(4)
        .build()
        .map_err(|_| internal())?;
    let outcome = rt.block_on(async move {
        let (input, output) = rmcp::transport::stdio();
        let transport = AsyncRwTransport::<RoleServer, _, _>::new(input, output)
            .with_max_line_length(128 << 10);
        match server.serve(transport).await {
            Ok(service) => {
                service.waiting().await.map_err(|_| internal())?;
            }
            Err(ServerInitializeError::ConnectionClosed(_)) => {}
            Err(_) => return Err(Error::usage("Invalid MCP initialization.")),
        }
        Ok(())
    });
    rt.shutdown_timeout(Duration::from_secs(1));
    outcome
}
