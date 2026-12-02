//! MCP Service for Pangolin Integration API

use crate::pangolin_client::PangolinClient;
use crate::swagger::SwaggerSpec;
use crate::types::{PangolinEndpoint, ParameterType, PropertySchema};
use rmcp::handler::server::ServerHandler;
use rmcp::model::*;
use rmcp::service::{RequestContext, RoleServer};
use rmcp::ErrorData;
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Arc;
use tracing::{debug, info, warn};

/// MCP Service for Pangolin Integration API
#[derive(Clone)]
pub struct PangolinService {
    /// Pangolin HTTP client
    client: Arc<PangolinClient>,
    /// Available endpoints parsed from Swagger spec
    endpoints: Arc<Vec<PangolinEndpoint>>,
    /// Read-only mode flag
    read_only: bool,
    /// Server info
    api_version: String,
    base_url: String,
}

impl PangolinService {
    /// Create a new PangolinService from Swagger spec
    pub fn new(
        spec: SwaggerSpec,
        api_key: String,
        base_url: String,
        read_only: bool,
    ) -> anyhow::Result<Self> {
        let client = PangolinClient::new(&base_url, api_key)?;
        let endpoints = spec.extract_endpoints();

        let available_count = if read_only {
            endpoints
                .iter()
                .filter(|e| !e.method.is_write_operation())
                .count()
        } else {
            endpoints.len()
        };

        info!(
            "Loaded {} endpoints from Swagger spec ({} available in current mode)",
            endpoints.len(),
            available_count
        );

        if read_only {
            info!("Running in READ-ONLY mode - write operations are disabled");
        }

        Ok(Self {
            client: Arc::new(client),
            endpoints: Arc::new(endpoints),
            read_only,
            api_version: spec.info.version.clone(),
            base_url,
        })
    }

    /// Get available endpoints (filtered by read-only mode if enabled)
    pub fn get_available_endpoints(&self) -> Vec<&PangolinEndpoint> {
        if self.read_only {
            self.endpoints
                .iter()
                .filter(|e| !e.method.is_write_operation())
                .collect()
        } else {
            self.endpoints.iter().collect()
        }
    }

    /// Find an endpoint by name
    fn find_endpoint(&self, name: &str) -> Option<&PangolinEndpoint> {
        self.endpoints.iter().find(|e| e.name == name)
    }

    /// Convert PangolinEndpoint to MCP Tool definition
    fn endpoint_to_mcp(&self, endpoint: &PangolinEndpoint) -> Tool {
        let mut properties = serde_json::Map::new();
        let mut required = Vec::new();

        // Add path parameters
        for param in &endpoint.path_params {
            let mut prop = serde_json::Map::new();
            prop.insert(
                "type".to_string(),
                serde_json::Value::String(param.param_type.to_json_schema_type().to_string()),
            );
            if let Some(ref desc) = param.description {
                prop.insert(
                    "description".to_string(),
                    serde_json::Value::String(desc.clone()),
                );
            }
            if let Some(ref default) = param.default_value {
                prop.insert("default".to_string(), default.clone());
            }
            properties.insert(param.name.clone(), serde_json::Value::Object(prop));
            if param.required {
                required.push(param.name.clone());
            }
        }

        // Add query parameters
        for param in &endpoint.query_params {
            let mut prop = serde_json::Map::new();
            prop.insert(
                "type".to_string(),
                serde_json::Value::String(param.param_type.to_json_schema_type().to_string()),
            );
            if let Some(ref desc) = param.description {
                prop.insert(
                    "description".to_string(),
                    serde_json::Value::String(desc.clone()),
                );
            }
            if let Some(ref default) = param.default_value {
                prop.insert("default".to_string(), default.clone());
            }
            properties.insert(param.name.clone(), serde_json::Value::Object(prop));
            if param.required {
                required.push(param.name.clone());
            }
        }

        // Add request body properties
        if let Some(ref body) = endpoint.request_body {
            for (name, prop) in &body.properties {
                properties.insert(
                    name.clone(),
                    serde_json::Value::Object(property_schema_to_json(prop)),
                );
            }

            // Add required fields from body
            for req_field in &body.required {
                if !required.contains(req_field) {
                    required.push(req_field.clone());
                }
            }
        }

        let mut schema = serde_json::Map::new();
        schema.insert(
            "type".to_string(),
            serde_json::Value::String("object".to_string()),
        );
        schema.insert(
            "properties".to_string(),
            serde_json::Value::Object(properties),
        );

        if !required.is_empty() {
            let required_arr: Vec<serde_json::Value> = required
                .iter()
                .map(|s| serde_json::Value::String(s.clone()))
                .collect();
            schema.insert(
                "required".to_string(),
                serde_json::Value::Array(required_arr),
            );
        }

        // Build description with method and tags
        let mut desc = format!("[{}] {}", endpoint.method.as_str(), endpoint.description);
        if !endpoint.tags.is_empty() {
            desc.push_str(&format!(" (Tags: {})", endpoint.tags.join(", ")));
        }

        let is_write = endpoint.method.is_write_operation();
        let annotations = ToolAnnotations {
            title: None,
            read_only_hint: Some(!is_write),
            destructive_hint: Some(endpoint.method == crate::types::HttpMethod::Delete),
            idempotent_hint: Some(matches!(
                endpoint.method,
                crate::types::HttpMethod::Get
                    | crate::types::HttpMethod::Put
                    | crate::types::HttpMethod::Delete
            )),
            open_world_hint: Some(true),
        };

        Tool {
            name: Cow::Owned(endpoint.name.clone()),
            description: Some(Cow::Owned(desc)),
            input_schema: Arc::new(schema),
            annotations: Some(annotations),
            icons: None,
            meta: None,
            output_schema: None,
            title: None,
        }
    }
}

impl ServerHandler for PangolinService {
    fn get_info(&self) -> ServerInfo {
        let mode = if self.read_only {
            "read-only"
        } else {
            "read-write"
        };

        ServerInfo {
            protocol_version: ProtocolVersion::V_2024_11_05,
            capabilities: ServerCapabilities::builder().enable_tools().build(),
            server_info: Implementation {
                name: "mcp-pangolin".to_string(),
                version: env!("CARGO_PKG_VERSION").to_string(),
                icons: None,
                title: None,
                website_url: None,
            },
            instructions: Some(format!(
                "Pangolin Integration API server.\n\
                 Connected to: {}\n\
                 API version: {}\n\
                 Mode: {}\n\
                 Available tools: {}\n\n\
                 Use these tools to manage your Pangolin resources including organizations, sites, resources, roles, users, and more.",
                self.base_url,
                self.api_version,
                mode,
                self.get_available_endpoints().len()
            )),
        }
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParam>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let available = self.get_available_endpoints();
        debug!("Listing {} tools", available.len());

        let tools: Vec<Tool> = available.iter().map(|e| self.endpoint_to_mcp(e)).collect();

        Ok(ListToolsResult {
            tools,
            next_cursor: None,
            meta: None,
        })
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParam,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, ErrorData> {
        let tool_name = request.name.as_ref();
        debug!("Calling tool: {}", tool_name);

        // Find the endpoint
        let endpoint = self.find_endpoint(tool_name).ok_or_else(|| {
            ErrorData::invalid_params(format!("Unknown tool: {}", tool_name), None)
        })?;

        // Check read-only mode for write operations
        if self.read_only && endpoint.method.is_write_operation() {
            warn!(
                "Blocked write operation in read-only mode: {} {}",
                endpoint.method.as_str(),
                endpoint.path
            );
            return Ok(CallToolResult {
                content: vec![Content::text(format!(
                    "Error: Write operation '{}' is not allowed in read-only mode. \
                     The server is configured with PANGOLIN_READ_ONLY=true.",
                    tool_name
                ))],
                is_error: Some(true),
                meta: None,
                structured_content: None,
            });
        }

        // Extract parameters from arguments
        let args: HashMap<String, serde_json::Value> = match request.arguments {
            Some(map) => map.into_iter().collect(),
            None => HashMap::new(),
        };

        // Separate path params, query params, and body params
        let mut path_params: HashMap<String, String> = HashMap::new();
        let mut query_params: HashMap<String, String> = HashMap::new();
        let mut body_params: serde_json::Map<String, serde_json::Value> = serde_json::Map::new();

        // Extract path parameters
        for param in &endpoint.path_params {
            if let Some(value) = args.get(&param.name) {
                path_params.insert(param.name.clone(), value_to_string(value));
            } else if param.required {
                return Err(ErrorData::invalid_params(
                    format!("Missing required path parameter: {}", param.name),
                    None,
                ));
            }
        }

        // Extract query parameters
        for param in &endpoint.query_params {
            if let Some(value) = args.get(&param.name) {
                query_params.insert(param.name.clone(), value_to_string(value));
            }
        }

        // Extract body parameters (everything else goes to body)
        if endpoint.request_body.is_some() {
            for (key, value) in &args {
                let is_path_param = endpoint.path_params.iter().any(|p| &p.name == key);
                let is_query_param = endpoint.query_params.iter().any(|p| &p.name == key);

                if !is_path_param && !is_query_param {
                    body_params.insert(key.clone(), value.clone());
                }
            }
        }

        let body = if body_params.is_empty() {
            None
        } else {
            Some(serde_json::Value::Object(body_params))
        };

        // Call the Pangolin API
        match self
            .client
            .call(
                endpoint.method,
                &endpoint.path,
                path_params,
                query_params,
                body,
            )
            .await
        {
            Ok(result) => {
                let text =
                    serde_json::to_string_pretty(&result).unwrap_or_else(|_| result.to_string());

                Ok(CallToolResult {
                    content: vec![Content::text(text)],
                    is_error: Some(false),
                    meta: None,
                    structured_content: None,
                })
            }
            Err(e) => Ok(CallToolResult {
                content: vec![Content::text(format!("Error: {}", e))],
                is_error: Some(true),
                meta: None,
                structured_content: None,
            }),
        }
    }
}

/// Recursively convert a `PropertySchema` into a valid JSON Schema object.
/// Ensures array schemas always declare `items`, nested objects preserve `properties`,
/// and enum values retain their original JSON types.
fn property_schema_to_json(prop: &PropertySchema) -> serde_json::Map<String, serde_json::Value> {
    let mut schema_prop = serde_json::Map::new();
    schema_prop.insert(
        "type".to_string(),
        serde_json::Value::String(prop.param_type.to_json_schema_type().to_string()),
    );
    if let Some(ref desc) = prop.description {
        schema_prop.insert(
            "description".to_string(),
            serde_json::Value::String(desc.clone()),
        );
    }
    if let Some(ref default) = prop.default_value {
        schema_prop.insert("default".to_string(), default.clone());
    }
    if let Some(ref enum_vals) = prop.enum_values {
        schema_prop.insert(
            "enum".to_string(),
            serde_json::Value::Array(enum_vals.clone()),
        );
    }
    if prop.param_type == ParameterType::Array {
        let items_schema = match &prop.items {
            Some(item_prop) => serde_json::Value::Object(property_schema_to_json(item_prop)),
            None => serde_json::Value::Object(serde_json::Map::new()),
        };
        schema_prop.insert("items".to_string(), items_schema);
    }
    if prop.param_type == ParameterType::Object {
        if let Some(ref nested_props) = prop.properties {
            let mut nested_map = serde_json::Map::new();
            for (k, v) in nested_props {
                nested_map.insert(
                    k.clone(),
                    serde_json::Value::Object(property_schema_to_json(v)),
                );
            }
            schema_prop.insert(
                "properties".to_string(),
                serde_json::Value::Object(nested_map),
            );
        }
        if let Some(ref req) = prop.required {
            if !req.is_empty() {
                schema_prop.insert(
                    "required".to_string(),
                    serde_json::Value::Array(
                        req.iter()
                            .map(|r| serde_json::Value::String(r.clone()))
                            .collect(),
                    ),
                );
            }
        }
    }
    schema_prop
}

/// Convert a JSON value to a string for URL parameters
fn value_to_string(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::Bool(b) => b.to_string(),
        serde_json::Value::Null => String::new(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_endpoint_to_mcp_emits_array_items_and_typed_enums() {
        let raw = r#"{
            "openapi": "3.0.0",
            "info": { "title": "Test", "version": "1.0.0" },
            "paths": {
                "/org/{orgId}/rules": {
                    "put": {
                        "description": "Create rules",
                        "parameters": [
                            { "name": "orgId", "in": "path", "required": true, "schema": { "type": "string" } }
                        ],
                        "requestBody": {
                            "content": {
                                "application/json": {
                                    "schema": {
                                        "type": "object",
                                        "properties": {
                                            "tags": {
                                                "type": "array",
                                                "items": { "type": "string" }
                                            },
                                            "untypedList": {
                                                "type": "array"
                                            },
                                            "port": {
                                                "type": "integer",
                                                "enum": [80, 443]
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }"#;

        let spec = SwaggerSpec::from_json(raw).expect("valid spec");
        let service = PangolinService::new(
            spec,
            "key".to_string(),
            "https://api.example.com/v1".to_string(),
            false,
        )
        .expect("service");

        let endpoint = service.get_available_endpoints()[0];
        let tool = service.endpoint_to_mcp(endpoint);
        let props = tool
            .input_schema
            .get("properties")
            .and_then(|v| v.as_object())
            .expect("properties");

        assert_eq!(
            props
                .get("tags")
                .and_then(|v| v.get("items"))
                .and_then(|v| v.get("type")),
            Some(&serde_json::json!("string"))
        );
        assert!(props
            .get("untypedList")
            .and_then(|v| v.get("items"))
            .is_some());
        assert_eq!(
            props.get("port").and_then(|v| v.get("enum")),
            Some(&serde_json::json!([80, 443]))
        );
    }
}
