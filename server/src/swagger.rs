//! Swagger/OpenAPI specification parser for Pangolin API
//!
//! This module parses the Pangolin OpenAPI 3.0 specification and extracts
//! all endpoints as MCP tools.

use anyhow::{Context, Result};
use indexmap::IndexMap;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::types::{
    EndpointParameter, HttpMethod, PangolinEndpoint, ParameterType, PropertySchema,
    RequestBodySchema,
};

fn deserialize_null_default<'de, D, T>(deserializer: D) -> std::result::Result<T, D::Error>
where
    T: Default + Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    let opt = Option::deserialize(deserializer)?;
    Ok(opt.unwrap_or_default())
}

/// Deserializes OpenAPI `type`, supporting 3.0 string (`"string"`), 3.1 array (`["string", "null"]`), or `null`.
fn deserialize_schema_type<'de, D>(deserializer: D) -> std::result::Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(match value {
        Some(serde_json::Value::String(s)) => Some(s),
        Some(serde_json::Value::Array(arr)) => arr
            .into_iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .find(|t| t != "null"),
        _ => None,
    })
}

/// Root OpenAPI specification structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwaggerSpec {
    pub openapi: String,
    pub info: SwaggerInfo,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub servers: Vec<SwaggerServer>,
    pub paths: IndexMap<String, PathItem>,
    #[serde(default)]
    pub components: Option<Components>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwaggerInfo {
    pub title: String,
    pub version: String,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwaggerServer {
    pub url: String,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PathItem {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub parameters: Vec<Parameter>,
    #[serde(default)]
    pub get: Option<Operation>,
    #[serde(default)]
    pub post: Option<Operation>,
    #[serde(default)]
    pub put: Option<Operation>,
    #[serde(default)]
    pub delete: Option<Operation>,
    #[serde(default)]
    pub patch: Option<Operation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Operation {
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub tags: Vec<String>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub parameters: Vec<Parameter>,
    #[serde(default)]
    pub request_body: Option<RequestBody>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub security: Vec<serde_json::Value>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub responses: IndexMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Parameter {
    pub name: String,
    #[serde(rename = "in")]
    pub location: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub required: bool,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub schema: Option<ParameterSchema>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParameterSchema {
    #[serde(default, rename = "type", deserialize_with = "deserialize_schema_type")]
    pub schema_type: Option<String>,
    #[serde(default)]
    pub format: Option<String>,
    #[serde(default)]
    pub default: Option<serde_json::Value>,
    #[serde(default, rename = "enum")]
    pub enum_values: Option<Vec<serde_json::Value>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RequestBody {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub required: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub content: HashMap<String, MediaType>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaType {
    #[serde(default)]
    pub schema: Option<Schema>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Schema {
    #[serde(default, rename = "type", deserialize_with = "deserialize_schema_type")]
    pub schema_type: Option<String>,
    #[serde(default)]
    pub properties: Option<HashMap<String, SchemaProperty>>,
    #[serde(default)]
    pub required: Option<Vec<String>>,
    #[serde(default)]
    pub additional_properties: Option<serde_json::Value>,
    #[serde(default)]
    pub items: Option<Box<SchemaProperty>>,
    #[serde(default, rename = "allOf")]
    pub all_of: Option<Vec<Schema>>,
    #[serde(default, rename = "anyOf")]
    pub any_of: Option<Vec<Schema>>,
    #[serde(default, rename = "oneOf")]
    pub one_of: Option<Vec<Schema>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SchemaProperty {
    #[serde(default, rename = "type", deserialize_with = "deserialize_schema_type")]
    pub schema_type: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub format: Option<String>,
    #[serde(default)]
    pub default: Option<serde_json::Value>,
    #[serde(default, rename = "enum")]
    pub enum_values: Option<Vec<serde_json::Value>>,
    #[serde(default)]
    pub nullable: Option<bool>,
    #[serde(default)]
    pub min_length: Option<i64>,
    #[serde(default)]
    pub max_length: Option<i64>,
    #[serde(default)]
    pub minimum: Option<f64>,
    #[serde(default)]
    pub maximum: Option<f64>,
    #[serde(default)]
    pub exclusive_minimum: Option<serde_json::Value>,
    #[serde(default)]
    pub pattern: Option<String>,
    #[serde(default)]
    pub items: Option<Box<SchemaProperty>>,
    #[serde(default)]
    pub properties: Option<HashMap<String, SchemaProperty>>,
    #[serde(default)]
    pub required: Option<Vec<String>>,
    #[serde(default, rename = "anyOf")]
    pub any_of: Option<Vec<SchemaProperty>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Components {
    #[serde(default)]
    pub schemas: Option<HashMap<String, serde_json::Value>>,
    #[serde(default, rename = "securitySchemes")]
    pub security_schemes: Option<HashMap<String, serde_json::Value>>,
    #[serde(default)]
    pub parameters: Option<HashMap<String, serde_json::Value>>,
}

/// Wrapper for the full Swagger document with swaggerDoc field
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SwaggerDocument {
    pub swagger_doc: SwaggerSpec,
    #[serde(default)]
    pub custom_options: Option<serde_json::Value>,
}

impl SwaggerSpec {
    /// Load from file
    #[allow(dead_code)]
    pub fn from_file(path: &str) -> Result<Self> {
        let content = std::fs::read_to_string(path).context("Failed to read swagger file")?;
        Self::from_json(&content)
    }

    /// Parse from JSON string
    pub fn from_json(json: &str) -> Result<Self> {
        // First try to parse as SwaggerDocument (with swaggerDoc wrapper)
        if let Ok(doc) = serde_json::from_str::<SwaggerDocument>(json) {
            return Ok(doc.swagger_doc);
        }
        // Otherwise try direct parsing
        serde_json::from_str(json).context("Failed to parse swagger JSON")
    }

    /// Extract all endpoints from the specification
    pub fn extract_endpoints(&self) -> Vec<PangolinEndpoint> {
        let mut endpoints = Vec::new();

        for (path, path_item) in &self.paths {
            let path_level_params = &path_item.parameters;
            // Process each HTTP method
            if let Some(op) = &path_item.get {
                if let Some(endpoint) =
                    self.create_endpoint(path, HttpMethod::Get, path_level_params, op)
                {
                    endpoints.push(endpoint);
                }
            }
            if let Some(op) = &path_item.post {
                if let Some(endpoint) =
                    self.create_endpoint(path, HttpMethod::Post, path_level_params, op)
                {
                    endpoints.push(endpoint);
                }
            }
            if let Some(op) = &path_item.put {
                if let Some(endpoint) =
                    self.create_endpoint(path, HttpMethod::Put, path_level_params, op)
                {
                    endpoints.push(endpoint);
                }
            }
            if let Some(op) = &path_item.delete {
                if let Some(endpoint) =
                    self.create_endpoint(path, HttpMethod::Delete, path_level_params, op)
                {
                    endpoints.push(endpoint);
                }
            }
            if let Some(op) = &path_item.patch {
                if let Some(endpoint) =
                    self.create_endpoint(path, HttpMethod::Patch, path_level_params, op)
                {
                    endpoints.push(endpoint);
                }
            }
        }

        endpoints
    }

    fn create_endpoint(
        &self,
        path: &str,
        method: HttpMethod,
        path_level_params: &[Parameter],
        operation: &Operation,
    ) -> Option<PangolinEndpoint> {
        // Generate tool name from path and method
        let name = generate_tool_name(path, method);

        // Get description
        let description = operation
            .description
            .clone()
            .or_else(|| operation.summary.clone())
            .unwrap_or_else(|| format!("{} {}", method.as_str(), path));

        // Merge path-level and operation-level parameters (operation overrides path-level)
        let mut merged_params: Vec<&Parameter> = Vec::new();
        for p in path_level_params {
            if !operation
                .parameters
                .iter()
                .any(|op_p| op_p.name == p.name && op_p.location == p.location)
            {
                merged_params.push(p);
            }
        }
        merged_params.extend(operation.parameters.iter());

        // Extract path and query parameters
        let mut path_params = Vec::new();
        let mut query_params = Vec::new();

        for param in merged_params {
            let endpoint_param = convert_parameter(param);
            match param.location.as_str() {
                "path" => path_params.push(endpoint_param),
                "query" => query_params.push(endpoint_param),
                _ => {}
            }
        }

        // Ensure every `{param}` placeholder in the path template is present in path_params
        for placeholder in extract_path_params(path) {
            if !path_params.iter().any(|p| p.name == placeholder) {
                path_params.push(EndpointParameter {
                    name: placeholder,
                    param_type: ParameterType::String,
                    required: true,
                    description: None,
                    default_value: None,
                });
            }
        }

        // Extract request body schema
        let request_body = operation
            .request_body
            .as_ref()
            .and_then(extract_request_body_schema);

        Some(PangolinEndpoint {
            name,
            method,
            path: path.to_string(),
            description,
            tags: operation.tags.clone(),
            path_params,
            query_params,
            request_body,
        })
    }
}

/// Maximum tool name length generated by `mcp-pangolin` so standalone MCP clients
/// (Claude, ChatGPT, Cursor, etc. with a 64-char API cap) can always register tools.
const MAX_TOOL_NAME_LEN: usize = 52;

/// Deterministic 32-bit FNV-1a hash formatted as 6 lowercase hex characters.
fn short_stable_hash(input: &str) -> String {
    let mut hash: u32 = 0x811c9dc5;
    for byte in input.as_bytes() {
        hash ^= *byte as u32;
        hash = hash.wrapping_mul(0x01000193);
    }
    format!("{:06x}", hash & 0x00ff_ffff)
}

/// Generate a tool name from path and method
fn generate_tool_name(path: &str, method: HttpMethod) -> String {
    // Remove leading slash and replace special chars
    let clean_path = path.trim_start_matches('/').replace(['/', '-'], "_");

    // Replace path parameters like {orgId} with their names
    let param_re = Regex::new(r"\{([^}]+)\}").unwrap();
    let name_with_params = param_re.replace_all(&clean_path, "by_$1");

    // Sanitize to [a-zA-Z0-9_-]
    let invalid_re = Regex::new(r"[^a-zA-Z0-9_-]+").unwrap();
    let sanitized = invalid_re.replace_all(&name_with_params, "_");
    let collapsed = Regex::new(r"_+").unwrap().replace_all(&sanitized, "_");
    let trimmed = collapsed.trim_matches('_');

    // Add method prefix for non-GET methods
    let method_prefix = match method {
        HttpMethod::Get => "",
        HttpMethod::Post => "update_",
        HttpMethod::Put => "create_",
        HttpMethod::Delete => "delete_",
        HttpMethod::Patch => "patch_",
    };

    // Handle special case for root path
    if trimmed.is_empty() {
        return format!("{}health_check", method_prefix);
    }

    let full = format!("{}{}", method_prefix, trimmed);
    if full.len() <= MAX_TOOL_NAME_LEN {
        return full;
    }

    let suffix = format!(
        "_{}",
        short_stable_hash(&format!("{}:{}", method.as_str(), path))
    );
    let budget = MAX_TOOL_NAME_LEN.saturating_sub(suffix.len());

    // Compact verbose `_by_<param>` segments first for readability
    let by_re = Regex::new(r"_by_[a-zA-Z0-9]+").unwrap();
    let compacted_raw = by_re.replace_all(&full, "");
    let compacted = Regex::new(r"_+")
        .unwrap()
        .replace_all(&compacted_raw, "_")
        .trim_matches('_')
        .to_string();

    let source = if compacted.is_empty() {
        full.as_str()
    } else {
        compacted.as_str()
    };
    let base = source
        .chars()
        .take(budget)
        .collect::<String>()
        .trim_end_matches(['_', '-'])
        .to_string();

    format!("{}{}", base, suffix)
}

/// Convert OpenAPI parameter to our EndpointParameter type
fn convert_parameter(param: &Parameter) -> EndpointParameter {
    let schema = param.schema.as_ref();

    let param_type = schema
        .and_then(|s| s.schema_type.as_ref())
        .map(|t| ParameterType::from_openapi_type(t))
        .unwrap_or(ParameterType::String);

    let default_value = schema.and_then(|s| s.default.clone());

    EndpointParameter {
        name: param.name.clone(),
        param_type,
        required: param.required,
        description: param.description.clone(),
        default_value,
    }
}

/// Extract request body schema from OpenAPI request body
fn extract_request_body_schema(request_body: &RequestBody) -> Option<RequestBodySchema> {
    // Get JSON content type
    let media_type = request_body
        .content
        .get("application/json")
        .or_else(|| request_body.content.values().next())?;

    let schema = media_type.schema.as_ref()?;

    // Handle allOf, anyOf, oneOf by merging properties
    let mut all_properties = HashMap::new();
    let mut all_required = Vec::new();

    // Process direct properties
    if let Some(props) = &schema.properties {
        for (name, prop) in props {
            all_properties.insert(name.clone(), convert_schema_property(name, prop));
        }
    }
    if let Some(req) = &schema.required {
        all_required.extend(req.clone());
    }

    // Process allOf
    if let Some(all_of) = &schema.all_of {
        for sub_schema in all_of {
            if let Some(props) = &sub_schema.properties {
                for (name, prop) in props {
                    // props is HashMap<String, SchemaProperty>, so prop is already SchemaProperty
                    all_properties.insert(name.clone(), convert_schema_property(name, prop));
                }
            }
            if let Some(req) = &sub_schema.required {
                all_required.extend(req.clone());
            }
        }
    }

    // Process anyOf (take first one as example)
    if let Some(any_of) = &schema.any_of {
        if let Some(first) = any_of.first() {
            if let Some(props) = &first.properties {
                for (name, prop) in props {
                    // props is HashMap<String, SchemaProperty>, so prop is already SchemaProperty
                    all_properties.insert(name.clone(), convert_schema_property(name, prop));
                }
            }
            if let Some(req) = &first.required {
                all_required.extend(req.clone());
            }
        }
    }

    if all_properties.is_empty() {
        return None;
    }

    Some(RequestBodySchema {
        content_type: "application/json".to_string(),
        properties: all_properties,
        required: all_required,
    })
}

/// Convert OpenAPI SchemaProperty to our PropertySchema type
fn convert_schema_property(name: &str, prop: &SchemaProperty) -> PropertySchema {
    let param_type = prop
        .schema_type
        .as_ref()
        .map(|t| ParameterType::from_openapi_type(t))
        .unwrap_or(ParameterType::String);

    let items = prop
        .items
        .as_ref()
        .map(|i| Box::new(convert_schema_property("item", i)));

    let properties = prop.properties.as_ref().map(|props| {
        props
            .iter()
            .map(|(k, v)| (k.clone(), convert_schema_property(k, v)))
            .collect()
    });

    let mut has_null_enum = false;
    let enum_values = prop.enum_values.as_ref().and_then(|vals| {
        let converted: Vec<serde_json::Value> = vals
            .iter()
            .filter_map(|v| match v {
                serde_json::Value::Null => {
                    has_null_enum = true;
                    None
                }
                other => Some(other.clone()),
            })
            .collect();
        if converted.is_empty() {
            None
        } else {
            Some(converted)
        }
    });

    PropertySchema {
        name: name.to_string(),
        param_type,
        description: prop.description.clone(),
        default_value: prop.default.clone(),
        enum_values,
        nullable: prop.nullable.unwrap_or(false) || has_null_enum,
        min_length: prop.min_length,
        max_length: prop.max_length,
        minimum: prop.minimum,
        maximum: prop.maximum,
        pattern: prop.pattern.clone(),
        items,
        properties,
        required: prop.required.clone(),
    }
}

/// Extract path parameters from a path template
fn extract_path_params(path: &str) -> Vec<String> {
    let re = Regex::new(r"\{([^}]+)\}").unwrap();
    re.captures_iter(path)
        .map(|cap| cap[1].to_string())
        .collect()
}

/// Build the actual URL by substituting path parameters
pub fn build_url(base_url: &str, path: &str, path_params: &HashMap<String, String>) -> String {
    let mut url = format!("{}{}", base_url.trim_end_matches('/'), path);

    for (key, value) in path_params {
        url = url.replace(&format!("{{{}}}", key), value);
    }

    url
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_tool_name() {
        assert_eq!(
            generate_tool_name("/org/{orgId}/site", HttpMethod::Get),
            "org_by_orgId_site"
        );
        assert_eq!(
            generate_tool_name("/org/{orgId}/site", HttpMethod::Put),
            "create_org_by_orgId_site"
        );
        assert_eq!(
            generate_tool_name("/site/{siteId}", HttpMethod::Delete),
            "delete_site_by_siteId"
        );
        assert_eq!(generate_tool_name("/", HttpMethod::Get), "health_check");

        // Long names are deterministically compacted within MAX_TOOL_NAME_LEN
        let long_delete = generate_tool_name(
            "/public-resource/{resourceId}/access-token/{accessTokenId}",
            HttpMethod::Delete,
        );
        assert!(long_delete.len() <= MAX_TOOL_NAME_LEN);
        assert!(long_delete.starts_with("delete_public_resource_access_token_"));
        assert_eq!(
            long_delete,
            generate_tool_name(
                "/public-resource/{resourceId}/access-token/{accessTokenId}",
                HttpMethod::Delete,
            )
        );
    }

    #[test]
    fn test_extract_path_params() {
        let params = extract_path_params("/org/{orgId}/site/{siteId}/resource/{resourceId}");
        assert_eq!(params, vec!["orgId", "siteId", "resourceId"]);
    }

    #[test]
    fn test_build_url() {
        let mut params = HashMap::new();
        params.insert("orgId".to_string(), "org123".to_string());
        params.insert("siteId".to_string(), "site456".to_string());

        let url = build_url(
            "https://api.pangolin.example.com/v1",
            "/org/{orgId}/site/{siteId}",
            &params,
        );
        assert_eq!(
            url,
            "https://api.pangolin.example.com/v1/org/org123/site/site456"
        );
    }

    #[test]
    fn test_parse_nullable_enums_and_openapi31_fields() {
        let raw = r#"{
            "openapi": "3.1.0",
            "info": { "title": "Pangolin API", "version": "1.0.0" },
            "servers": null,
            "paths": {
                "/org/{orgId}/resource": {
                    "put": {
                        "description": "Create resource",
                        "tags": null,
                        "parameters": [
                            {
                                "name": "orgId",
                                "in": "path",
                                "required": true,
                                "schema": {
                                    "type": ["string", "null"],
                                    "enum": ["org1", null]
                                }
                            }
                        ],
                        "requestBody": {
                            "content": {
                                "application/json": {
                                    "schema": {
                                        "type": "object",
                                        "additionalProperties": { "type": "string" },
                                        "properties": {
                                            "protocol": {
                                                "type": ["string", "null"],
                                                "enum": ["http", "https", null]
                                            },
                                            "port": {
                                                "type": "integer",
                                                "exclusiveMinimum": 0,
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

        let spec = SwaggerSpec::from_json(raw).expect("should parse nullable enum & OpenAPI 3.1");
        let endpoints = spec.extract_endpoints();
        assert_eq!(endpoints.len(), 1);
        let body = endpoints[0].request_body.as_ref().unwrap();
        let proto = body.properties.get("protocol").unwrap();
        assert!(proto.nullable);
        assert_eq!(
            proto.enum_values,
            Some(vec![serde_json::json!("http"), serde_json::json!("https")])
        );
        let port = body.properties.get("port").unwrap();
        assert_eq!(
            port.enum_values,
            Some(vec![serde_json::json!(80), serde_json::json!(443)])
        );
    }

    #[test]
    fn test_path_level_and_implicit_path_parameters() {
        let raw = r#"{
            "openapi": "3.0.0",
            "info": { "title": "Pangolin API", "version": "1.0.0" },
            "paths": {
                "/org/{orgId}/logs/ssh/{sshSessionLogId}/commands": {
                    "parameters": [
                        {
                            "name": "orgId",
                            "in": "path",
                            "required": true,
                            "schema": { "type": "string" }
                        }
                    ],
                    "get": {
                        "description": "Get SSH session commands",
                        "parameters": []
                    }
                }
            }
        }"#;

        let spec = SwaggerSpec::from_json(raw).expect("valid spec");
        let endpoints = spec.extract_endpoints();
        assert_eq!(endpoints.len(), 1);
        let names: Vec<&str> = endpoints[0]
            .path_params
            .iter()
            .map(|p| p.name.as_str())
            .collect();
        assert!(names.contains(&"orgId"));
        assert!(names.contains(&"sshSessionLogId"));
    }
}
