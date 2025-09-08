use anyhow::{anyhow, Result};
use serde_json;

use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader as AsyncBufReader};
use tokio::sync::Mutex;
use tracing::{debug, error, info, warn};

use crate::mcp::{
    CallToolParams, InitializeParams, InitializeResult, McpError, McpMessage, ServerCapabilities,
    ServerInfo, ToolsCapability, ToolsListResult,
};
use crate::system::SystemOperations;

pub struct McpServer {
    system_ops: SystemOperations,
    initialized: Arc<Mutex<bool>>,
}

impl McpServer {
    pub fn new() -> Self {
        Self {
            system_ops: SystemOperations::new(),
            initialized: Arc::new(Mutex::new(false)),
        }
    }

    pub async fn run(&self) -> Result<()> {
        info!("Starting MCP System Server");

        let stdin = tokio::io::stdin();
        let stdout = tokio::io::stdout();
        let mut reader = AsyncBufReader::new(stdin);
        let mut writer = stdout;
        let mut line = String::new();

        loop {
            line.clear();
            match reader.read_line(&mut line).await {
                Ok(0) => {
                    debug!("Client disconnected, waiting for new connection...");
                    // Instead of breaking, we'll wait for new input
                    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                    continue;
                }
                Ok(_) => {
                    let line = line.trim();
                    if line.is_empty() {
                        continue;
                    }

                    debug!("Received message: {}", line);

                    match self.handle_message(line).await {
                        Ok(Some(response)) => {
                            let response_json = serde_json::to_string(&response)?;
                            debug!("Sending response: {}", response_json);
                            if let Err(e) = writer.write_all(response_json.as_bytes()).await {
                                debug!("Failed to write response: {}, continuing...", e);
                                continue;
                            }
                            if let Err(e) = writer.write_all(b"\n").await {
                                debug!("Failed to write newline: {}, continuing...", e);
                                continue;
                            }
                            if let Err(e) = writer.flush().await {
                                debug!("Failed to flush output: {}, continuing...", e);
                                continue;
                            }
                        }
                        Ok(None) => {
                            debug!("No response needed");
                        }
                        Err(e) => {
                            error!("Error handling message: {}", e);
                            let error_response = McpMessage::new_error(
                                None,
                                McpError::internal_error(format!("Internal server error: {}", e)),
                            );
                            if let Ok(error_json) = serde_json::to_string(&error_response) {
                                let _ = writer.write_all(error_json.as_bytes()).await;
                                let _ = writer.write_all(b"\n").await;
                                let _ = writer.flush().await;
                            }
                        }
                    }
                }
                Err(e) => {
                    error!("Error reading from stdin: {}", e);
                    break;
                }
            }
        }

        Ok(())
    }

    async fn handle_message(&self, message: &str) -> Result<Option<McpMessage>> {
        let parsed: McpMessage =
            serde_json::from_str(message).map_err(|e| anyhow!("Failed to parse JSON: {}", e))?;

        if let Some(method) = &parsed.method {
            match method.as_str() {
                "initialize" => self.handle_initialize(&parsed).await,
                "initialized" => {
                    info!("Client initialized");
                    Ok(None)
                }
                "tools/list" => self.handle_tools_list(&parsed).await,
                "tools/call" => self.handle_tools_call(&parsed).await,
                _ => {
                    warn!("Unknown method: {}", method);
                    Ok(Some(McpMessage::new_error(
                        parsed.id,
                        McpError::method_not_found(format!("Method not found: {}", method)),
                    )))
                }
            }
        } else if parsed.result.is_some() || parsed.error.is_some() {
            // This is a response to a request we sent
            debug!("Received response with id: {:?}", parsed.id);
            Ok(None)
        } else {
            warn!("Invalid message format");
            Ok(Some(McpMessage::new_error(
                parsed.id,
                McpError::invalid_request("Invalid message format".to_string()),
            )))
        }
    }

    async fn handle_initialize(&self, message: &McpMessage) -> Result<Option<McpMessage>> {
        let params: InitializeParams =
            serde_json::from_value(message.params.clone().unwrap_or(serde_json::Value::Null))
                .map_err(|e| anyhow!("Invalid initialize params: {}", e))?;

        info!(
            "Initialize request from client: {} {}",
            params.client_info.name, params.client_info.version
        );

        let mut initialized = self.initialized.lock().await;
        if *initialized {
            return Ok(Some(McpMessage::new_error(
                message.id.clone(),
                McpError::invalid_request("Already initialized".to_string()),
            )));
        }

        *initialized = true;

        let result = InitializeResult {
            protocol_version: "2024-11-05".to_string(),
            capabilities: ServerCapabilities {
                tools: Some(ToolsCapability {
                    list_changed: false,
                }),
                resources: None,
                prompts: None,
            },
            server_info: ServerInfo {
                name: "MCP System Server".to_string(),
                version: "0.1.0".to_string(),
            },
        };

        Ok(Some(McpMessage::new_response(
            message.id.clone(),
            Some(serde_json::to_value(result)?),
        )))
    }

    async fn handle_tools_list(&self, message: &McpMessage) -> Result<Option<McpMessage>> {
        let initialized = self.initialized.lock().await;
        if !*initialized {
            return Ok(Some(McpMessage::new_error(
                message.id.clone(),
                McpError::invalid_request("Server not initialized".to_string()),
            )));
        }

        let tools = SystemOperations::get_available_tools();
        let result = ToolsListResult { tools };

        Ok(Some(McpMessage::new_response(
            message.id.clone(),
            Some(serde_json::to_value(result)?),
        )))
    }

    async fn handle_tools_call(&self, message: &McpMessage) -> Result<Option<McpMessage>> {
        let initialized = self.initialized.lock().await;
        if !*initialized {
            return Ok(Some(McpMessage::new_error(
                message.id.clone(),
                McpError::invalid_request("Server not initialized".to_string()),
            )));
        }
        drop(initialized);

        let params: CallToolParams =
            serde_json::from_value(message.params.clone().unwrap_or(serde_json::Value::Null))
                .map_err(|e| anyhow!("Invalid tool call params: {}", e))?;

        info!("Tool call: {}", params.name);

        let arguments = params.arguments.unwrap_or_default();

        match self.system_ops.execute_tool(&params.name, &arguments).await {
            Ok(result) => Ok(Some(McpMessage::new_response(
                message.id.clone(),
                Some(serde_json::to_value(result)?),
            ))),
            Err(e) => {
                error!("Tool execution error: {}", e);
                Ok(Some(McpMessage::new_error(
                    message.id.clone(),
                    McpError::internal_error(format!("Tool execution failed: {}", e)),
                )))
            }
        }
    }
}

impl Default for McpServer {
    fn default() -> Self {
        Self::new()
    }
}

impl McpServer {
    pub async fn handle_message_tcp(&self, message: &str) -> Result<Option<McpMessage>> {
        self.handle_message(message).await
    }
}
