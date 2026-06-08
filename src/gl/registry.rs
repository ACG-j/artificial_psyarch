use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::permissions::{GlPermission, PermissionDecision, PermissionSet};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolRegistration {
    pub name: String,
    pub required_permission: GlPermission,
    pub description: String,
}

impl ToolRegistration {
    pub fn new(
        name: impl Into<String>,
        required_permission: GlPermission,
        description: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            required_permission,
            description: description.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionRegistration {
    pub name: String,
    pub required_permission: GlPermission,
    pub description: String,
}

impl ActionRegistration {
    pub fn new(
        name: impl Into<String>,
        required_permission: GlPermission,
        description: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            required_permission,
            description: description.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolInvocation {
    pub tool_name: String,
    pub arguments_json: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionInvocation {
    pub action_name: String,
    pub target: String,
}

#[derive(Debug, Default, Clone)]
pub struct GlRegistry {
    tools: HashMap<String, ToolRegistration>,
    actions: HashMap<String, ActionRegistration>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GlRegistryEntry {
    Tool(ToolRegistration),
    Action(ActionRegistration),
}

impl GlRegistryEntry {
    fn register(self, registry: &mut GlRegistry) {
        match self {
            Self::Tool(tool) => registry.register_tool(tool),
            Self::Action(action) => registry.register_action(action),
        }
    }
}

impl GlRegistry {
    pub fn with_default_interactive_tools() -> Self {
        let mut registry = Self::default();
        default_interactive_entries()
            .into_iter()
            .for_each(|entry| entry.register(&mut registry));
        registry
    }

    pub fn register_tool(&mut self, tool: ToolRegistration) {
        self.tools.insert(tool.name.clone(), tool);
    }

    pub fn register_action(&mut self, action: ActionRegistration) {
        self.actions.insert(action.name.clone(), action);
    }

    pub fn tool_names(&self) -> Vec<String> {
        sorted_keys(&self.tools)
    }

    pub fn action_names(&self) -> Vec<String> {
        sorted_keys(&self.actions)
    }

    pub fn authorize_tool(
        &self,
        invocation: &ToolInvocation,
        permissions: &PermissionSet,
    ) -> Result<PermissionDecision, RegistryError> {
        let registration = self
            .tools
            .get(&invocation.tool_name)
            .ok_or_else(|| RegistryError::UnknownTool(invocation.tool_name.clone()))?;
        Ok(permissions.decide(registration.required_permission))
    }

    pub fn authorize_action(
        &self,
        invocation: &ActionInvocation,
        permissions: &PermissionSet,
    ) -> Result<PermissionDecision, RegistryError> {
        let registration = self
            .actions
            .get(&invocation.action_name)
            .ok_or_else(|| RegistryError::UnknownAction(invocation.action_name.clone()))?;
        Ok(permissions.decide(registration.required_permission))
    }
}

pub fn default_interactive_entries() -> Vec<GlRegistryEntry> {
    [
        tool_entry(
            "export_trace",
            GlPermission::ExportTrace,
            "export AP runtime trace log",
        ),
        tool_entry(
            "render_media",
            GlPermission::RenderMedia,
            "render image/audio artifact references",
        ),
        action_entry(
            "ap_runtime_tick",
            GlPermission::ProbeRuntime,
            "run APV21 runtime probe tick",
        ),
        action_entry(
            "ap_train_feedback",
            GlPermission::LearnMemory,
            "write controlled feedback memory into AP runtime",
        ),
    ]
    .into_iter()
    .collect()
}

fn tool_entry(
    name: impl Into<String>,
    permission: GlPermission,
    description: impl Into<String>,
) -> GlRegistryEntry {
    GlRegistryEntry::Tool(ToolRegistration::new(name, permission, description))
}

fn action_entry(
    name: impl Into<String>,
    permission: GlPermission,
    description: impl Into<String>,
) -> GlRegistryEntry {
    GlRegistryEntry::Action(ActionRegistration::new(name, permission, description))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryError {
    UnknownTool(String),
    UnknownAction(String),
}

fn sorted_keys<T>(map: &HashMap<String, T>) -> Vec<String> {
    let mut keys = map.keys().cloned().collect::<Vec<_>>();
    keys.sort();
    keys
}
