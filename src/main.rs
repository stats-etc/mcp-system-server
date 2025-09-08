mod mcp;
mod server;
mod system;

use anyhow::Result;
use server::McpServer;
use std::env;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tracing::{info, Level};

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize tracing
    tracing_subscriber::fmt()
        .with_max_level(Level::INFO)
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive("mcp_system_server=debug".parse()?),
        )
        .init();

    // Check if we should run in TCP server mode
    let args: Vec<String> = env::args().collect();
    let tcp_mode = args.contains(&"--tcp".to_string())
        || env::var("MCP_TCP_MODE").is_ok()
        || args.contains(&"--server".to_string());

    if tcp_mode {
        run_tcp_server().await
    } else {
        // Create and run the MCP server in stdin/stdout mode
        let server = McpServer::new();
        server.run().await
    }
}

async fn run_tcp_server() -> Result<()> {
    let addr = env::var("MCP_BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".to_string());
    let listener = TcpListener::bind(&addr).await?;

    info!("MCP System Server listening on {}", addr);
    info!("Server running in TCP mode - waiting for connections...");

    loop {
        match listener.accept().await {
            Ok((socket, client_addr)) => {
                info!("New client connected: {}", client_addr);

                let server = McpServer::new();
                tokio::spawn(async move {
                    if let Err(e) = handle_tcp_client(server, socket).await {
                        tracing::error!("Error handling client {}: {}", client_addr, e);
                    }
                    info!("Client {} disconnected", client_addr);
                });
            }
            Err(e) => {
                tracing::error!("Failed to accept connection: {}", e);
                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            }
        }
    }
}

async fn handle_tcp_client(server: McpServer, socket: tokio::net::TcpStream) -> Result<()> {
    let (reader, mut writer) = socket.into_split();
    let mut reader = BufReader::new(reader);
    let mut line = String::new();

    loop {
        line.clear();
        match reader.read_line(&mut line).await {
            Ok(0) => break, // Client disconnected
            Ok(_) => {
                let line = line.trim();
                if line.is_empty() {
                    continue;
                }

                match server.handle_message_tcp(line).await {
                    Ok(Some(response)) => {
                        let response_json = serde_json::to_string(&response)?;
                        writer.write_all(response_json.as_bytes()).await?;
                        writer.write_all(b"\n").await?;
                        writer.flush().await?;
                    }
                    Ok(None) => {
                        // No response needed
                    }
                    Err(e) => {
                        tracing::error!("Error handling message: {}", e);
                        let error_json = format!(
                            r#"{{"jsonrpc":"2.0","error":{{"code":-32603,"message":"Internal error: {}"}}}}"#,
                            e
                        );
                        writer.write_all(error_json.as_bytes()).await?;
                        writer.write_all(b"\n").await?;
                        writer.flush().await?;
                    }
                }
            }
            Err(e) => {
                tracing::error!("Error reading from client: {}", e);
                break;
            }
        }
    }

    Ok(())
}
