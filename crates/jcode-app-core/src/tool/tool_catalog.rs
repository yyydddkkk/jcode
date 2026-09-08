//! Fixed discovery/dispatch surface for optional built-ins. Discovery does not
//! mutate the registry or the agent's locked prefix, so cached prompts stay stable.
use super::{Tool, ToolContext, ToolOutput, WeakRegistry};
use crate::message::ToolDefinition;
use anyhow::{Context, Result, bail};
use async_trait::async_trait;
use serde::Deserialize;
use serde_json::{Value, json};

const OPTIONAL_TOOLS: &[&str] = &[
    "browser",
    "gmail",
    "maintainer_feedback",
    "schedule",
    "initiative",
    "side_panel",
];

pub(crate) fn is_optional(name: &str) -> bool {
    OPTIONAL_TOOLS.contains(&name)
}

pub(crate) fn apply_exposure(tools: &mut Vec<ToolDefinition>, deferred: bool) {
    // Disabling the discovery entry point must never hide otherwise enabled tools.
    let has_catalog = tools.iter().any(|tool| tool.name == "tool_catalog");
    let names: Vec<String> = tools
        .iter()
        .filter(|tool| is_optional(&tool.name))
        .map(|tool| tool.name.clone())
        .collect();
    if !deferred || !has_catalog || names.is_empty() {
        tools.retain(|tool| tool.name != "tool_catalog");
        return;
    }
    tools.retain(|tool| !is_optional(&tool.name));
    if let Some(catalog) = tools.iter_mut().find(|tool| tool.name == "tool_catalog") {
        catalog.input_schema["properties"]["name"]["enum"] = json!(names);
    }
}

pub(super) struct ToolCatalog {
    registry: WeakRegistry,
}

impl ToolCatalog {
    pub(super) fn new(registry: WeakRegistry) -> Self {
        Self { registry }
    }
}

#[derive(Deserialize)]
struct Input {
    action: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    arguments_json: Option<String>,
}

#[async_trait]
impl Tool for ToolCatalog {
    fn name(&self) -> &str {
        "tool_catalog"
    }
    fn description(&self) -> &str {
        "Discover optional tools, describe their schemas, then call them."
    }
    fn parameters_schema(&self) -> Value {
        json!({"type":"object", "properties":{
            "action":{"type":"string","enum":["list","describe","call"]},
            "name":{"type":"string","description":"Optional tool name for describe/call.","enum":OPTIONAL_TOOLS},
            "arguments_json":{"type":"string","description":"For call: JSON object as a string, matching the described schema, including intent and confirmations."}
        },"required":["action"]})
    }
    async fn execute(&self, input: Value, ctx: ToolContext) -> Result<ToolOutput> {
        let params: Input = serde_json::from_value(input)?;
        let registry = self
            .registry
            .upgrade()
            .context("Tool registry unavailable")?;
        let policy = super::session_tool_policy(&ctx.session_id);
        let mut definitions = registry
            .definitions(policy.as_ref().and_then(|p| p.allowed_tools.as_ref()))
            .await;
        definitions.retain(|tool| {
            is_optional(&tool.name)
                && policy
                    .as_ref()
                    .is_none_or(|p| !super::tool_name_is_disabled(&p.disabled_tools, &tool.name))
        });
        if params.action == "list" {
            let items: Vec<Value> = definitions
                .iter()
                .map(|tool| json!({"name":tool.name,"description":tool.description}))
                .collect();
            return Ok(ToolOutput::new(serde_json::to_string_pretty(&items)?));
        }
        if !matches!(params.action.as_str(), "describe" | "call") {
            bail!("Unknown action. Use list, describe, or call.");
        }
        let name = params
            .name
            .as_deref()
            .context("name is required for describe/call")?;
        let definition = definitions
            .iter()
            .find(|tool| tool.name == name)
            .context("Optional tool unavailable or forbidden. Use list to see accessible tools.")?;
        if params.action == "describe" {
            return Ok(ToolOutput::new(serde_json::to_string_pretty(definition)?));
        }
        let arguments: Value = serde_json::from_str(
            params
                .arguments_json
                .as_deref()
                .context("arguments_json is required for call")?,
        )
        .context("arguments_json must encode a JSON object")?;
        if !arguments.is_object() {
            bail!("arguments_json must encode a JSON object");
        }
        let mut child_ctx = ctx;
        child_ctx.tool_call_id = format!("{}:catalog:{}", child_ctx.tool_call_id, name);
        // Use normal execution: policy, hooks, confirmation and telemetry remain
        // enforced by the underlying tool/registry. No direct implementation bypass.
        registry.execute(name, arguments, child_ctx).await
    }
}
