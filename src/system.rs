use serde_json::json;
use std::collections::HashMap;
use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;
use anyhow::{anyhow, Result};

use crate::mcp::{CallToolResult, TextContent, Tool};

pub struct SystemOperations;

impl SystemOperations {
    pub fn new() -> Self {
        Self
    }

    pub fn get_available_tools() -> Vec<Tool> {
        vec![
            Tool {
                name: "list_directory".to_string(),
                description: "List files and directories in a given path".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "path": {
                            "type": "string",
                            "description": "The directory path to list"
                        }
                    },
                    "required": ["path"]
                }),
            },
            Tool {
                name: "read_file".to_string(),
                description: "Read the contents of a file".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "path": {
                            "type": "string",
                            "description": "The file path to read"
                        }
                    },
                    "required": ["path"]
                }),
            },
            Tool {
                name: "write_file".to_string(),
                description: "Write content to a file".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "path": {
                            "type": "string",
                            "description": "The file path to write to"
                        },
                        "content": {
                            "type": "string",
                            "description": "The content to write"
                        }
                    },
                    "required": ["path", "content"]
                }),
            },
            Tool {
                name: "create_directory".to_string(),
                description: "Create a new directory".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "path": {
                            "type": "string",
                            "description": "The directory path to create"
                        }
                    },
                    "required": ["path"]
                }),
            },
            Tool {
                name: "delete_path".to_string(),
                description: "Delete a file or directory".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "path": {
                            "type": "string",
                            "description": "The path to delete"
                        }
                    },
                    "required": ["path"]
                }),
            },
            Tool {
                name: "get_file_info".to_string(),
                description: "Get information about a file or directory".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "path": {
                            "type": "string",
                            "description": "The path to get information about"
                        }
                    },
                    "required": ["path"]
                }),
            },
            Tool {
                name: "execute_command".to_string(),
                description: "Execute a shell command".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "command": {
                            "type": "string",
                            "description": "The command to execute"
                        },
                        "args": {
                            "type": "array",
                            "items": {"type": "string"},
                            "description": "Command arguments"
                        },
                        "working_dir": {
                            "type": "string",
                            "description": "Working directory for the command"
                        }
                    },
                    "required": ["command"]
                }),
            },
            Tool {
                name: "get_environment_variables".to_string(),
                description: "Get system environment variables".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "filter": {
                            "type": "string",
                            "description": "Optional filter pattern for variable names"
                        }
                    }
                }),
            },
            Tool {
                name: "get_current_directory".to_string(),
                description: "Get the current working directory".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {}
                }),
            },
        ]
    }

    pub async fn execute_tool(&self, name: &str, arguments: &HashMap<String, serde_json::Value>) -> Result<CallToolResult> {
        match name {
            "list_directory" => self.list_directory(arguments).await,
            "read_file" => self.read_file(arguments).await,
            "write_file" => self.write_file(arguments).await,
            "create_directory" => self.create_directory(arguments).await,
            "delete_path" => self.delete_path(arguments).await,
            "get_file_info" => self.get_file_info(arguments).await,
            "execute_command" => self.execute_command(arguments).await,
            "get_environment_variables" => self.get_environment_variables(arguments).await,
            "get_current_directory" => self.get_current_directory(arguments).await,
            _ => Err(anyhow!("Unknown tool: {}", name)),
        }
    }

    async fn list_directory(&self, arguments: &HashMap<String, serde_json::Value>) -> Result<CallToolResult> {
        let path = arguments.get("path")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow!("Missing or invalid 'path' parameter"))?;

        let entries = fs::read_dir(path)?;
        let mut result = Vec::new();

        for entry in entries {
            let entry = entry?;
            let path = entry.path();
            let metadata = entry.metadata()?;

            let entry_info = format!(
                "{} {} {}",
                if metadata.is_dir() { "DIR" } else { "FILE" },
                path.file_name().unwrap_or_default().to_string_lossy(),
                if metadata.is_file() {
                    format!("({} bytes)", metadata.len())
                } else {
                    String::new()
                }
            );
            result.push(entry_info);
        }

        Ok(CallToolResult {
            content: vec![TextContent::new(result.join("\n"))],
            is_error: None,
        })
    }

    async fn read_file(&self, arguments: &HashMap<String, serde_json::Value>) -> Result<CallToolResult> {
        let path = arguments.get("path")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow!("Missing or invalid 'path' parameter"))?;

        let content = fs::read_to_string(path)?;

        Ok(CallToolResult {
            content: vec![TextContent::new(content)],
            is_error: None,
        })
    }

    async fn write_file(&self, arguments: &HashMap<String, serde_json::Value>) -> Result<CallToolResult> {
        let path = arguments.get("path")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow!("Missing or invalid 'path' parameter"))?;

        let content = arguments.get("content")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow!("Missing or invalid 'content' parameter"))?;

        fs::write(path, content)?;

        Ok(CallToolResult {
            content: vec![TextContent::new(format!("Successfully wrote {} bytes to {}", content.len(), path))],
            is_error: None,
        })
    }

    async fn create_directory(&self, arguments: &HashMap<String, serde_json::Value>) -> Result<CallToolResult> {
        let path = arguments.get("path")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow!("Missing or invalid 'path' parameter"))?;

        fs::create_dir_all(path)?;

        Ok(CallToolResult {
            content: vec![TextContent::new(format!("Successfully created directory: {}", path))],
            is_error: None,
        })
    }

    async fn delete_path(&self, arguments: &HashMap<String, serde_json::Value>) -> Result<CallToolResult> {
        let path = arguments.get("path")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow!("Missing or invalid 'path' parameter"))?;

        let path_obj = Path::new(path);

        if path_obj.is_file() {
            fs::remove_file(path)?;
            Ok(CallToolResult {
                content: vec![TextContent::new(format!("Successfully deleted file: {}", path))],
                is_error: None,
            })
        } else if path_obj.is_dir() {
            fs::remove_dir_all(path)?;
            Ok(CallToolResult {
                content: vec![TextContent::new(format!("Successfully deleted directory: {}", path))],
                is_error: None,
            })
        } else {
            Err(anyhow!("Path does not exist: {}", path))
        }
    }

    async fn get_file_info(&self, arguments: &HashMap<String, serde_json::Value>) -> Result<CallToolResult> {
        let path = arguments.get("path")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow!("Missing or invalid 'path' parameter"))?;

        let metadata = fs::metadata(path)?;
        let path_obj = Path::new(path);

        let mut info = Vec::new();
        info.push(format!("Path: {}", path));
        info.push(format!("Type: {}", if metadata.is_file() { "File" } else if metadata.is_dir() { "Directory" } else { "Other" }));
        info.push(format!("Size: {} bytes", metadata.len()));

        #[cfg(unix)]
        info.push(format!("Permissions: {:o}", metadata.permissions().mode() & 0o777));

        if let Ok(modified) = metadata.modified() {
            info.push(format!("Modified: {:?}", modified));
        }

        if let Some(name) = path_obj.file_name() {
            info.push(format!("Name: {}", name.to_string_lossy()));
        }

        if let Some(extension) = path_obj.extension() {
            info.push(format!("Extension: {}", extension.to_string_lossy()));
        }

        Ok(CallToolResult {
            content: vec![TextContent::new(info.join("\n"))],
            is_error: None,
        })
    }

    async fn execute_command(&self, arguments: &HashMap<String, serde_json::Value>) -> Result<CallToolResult> {
        let command = arguments.get("command")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow!("Missing or invalid 'command' parameter"))?;

        let args: Vec<String> = arguments.get("args")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str())
                    .map(|s| s.to_string())
                    .collect()
            })
            .unwrap_or_default();

        let working_dir = arguments.get("working_dir")
            .and_then(|v| v.as_str());

        let mut cmd = Command::new(command);
        cmd.args(&args);

        if let Some(dir) = working_dir {
            cmd.current_dir(dir);
        }

        let output = cmd.output()?;

        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);

        let mut result = Vec::new();
        result.push(format!("Exit code: {}", output.status.code().unwrap_or(-1)));

        if !stdout.is_empty() {
            result.push(format!("STDOUT:\n{}", stdout));
        }

        if !stderr.is_empty() {
            result.push(format!("STDERR:\n{}", stderr));
        }

        Ok(CallToolResult {
            content: vec![TextContent::new(result.join("\n"))],
            is_error: Some(!output.status.success()),
        })
    }

    async fn get_environment_variables(&self, arguments: &HashMap<String, serde_json::Value>) -> Result<CallToolResult> {
        let filter = arguments.get("filter")
            .and_then(|v| v.as_str());

        let vars: Vec<String> = env::vars()
            .filter(|(key, _)| {
                if let Some(f) = filter {
                    key.contains(f)
                } else {
                    true
                }
            })
            .map(|(key, value)| format!("{}={}", key, value))
            .collect();

        Ok(CallToolResult {
            content: vec![TextContent::new(vars.join("\n"))],
            is_error: None,
        })
    }

    async fn get_current_directory(&self, _arguments: &HashMap<String, serde_json::Value>) -> Result<CallToolResult> {
        let current_dir = env::current_dir()?;

        Ok(CallToolResult {
            content: vec![TextContent::new(current_dir.to_string_lossy().to_string())],
            is_error: None,
        })
    }
}
