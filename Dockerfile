# Multi-stage Dockerfile for MCP System Server
# Supports multiple architectures and includes better error handling

ARG RUST_VERSION=1.82
ARG UBUNTU_VERSION=22.04

# Builder stage
FROM rust:${RUST_VERSION}-slim as builder

# Install build dependencies
RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    ca-certificates \
    && rm -rf /var/lib/apt/lists/*

# Set the working directory
WORKDIR /usr/src/app

# Copy dependency files
COPY Cargo.toml Cargo.lock ./

# Copy the actual source code
COPY src/ ./src/

# Build the application with optimizations
RUN cargo build --release && \
    strip target/release/mcp-system-server

# Verify the binary was built correctly
RUN test -f target/release/mcp-system-server || (echo "Binary not found!" && exit 1)

# Runtime stage
FROM ubuntu:${UBUNTU_VERSION}

# Install runtime dependencies
RUN apt-get update && \
    apt-get install -y \
    ca-certificates \
    curl \
    && rm -rf /var/lib/apt/lists/* \
    && apt-get clean

# Create a non-root user for security
RUN groupadd -r mcpuser && \
    useradd -r -g mcpuser -s /bin/false -d /home/mcpuser mcpuser && \
    mkdir -p /home/mcpuser /app/shared && \
    chown -R mcpuser:mcpuser /home/mcpuser /app

# Copy the binary from the builder stage
COPY --from=builder /usr/src/app/target/release/mcp-system-server /usr/local/bin/mcp-system-server

# Set proper permissions
RUN chmod +x /usr/local/bin/mcp-system-server && \
    chown root:root /usr/local/bin/mcp-system-server

# Create necessary directories with proper permissions
RUN mkdir -p /tmp /var/tmp && \
    chmod 1777 /tmp /var/tmp

# Set environment variables
ENV RUST_LOG=info
ENV RUST_BACKTRACE=1

# Switch to non-root user
USER mcpuser

# Set working directory
WORKDIR /home/mcpuser

# Add health check
HEALTHCHECK --interval=30s --timeout=10s --start-period=5s --retries=3 \
    CMD echo '{"jsonrpc":"2.0","id":"health","method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"health","version":"1.0"}}}' | timeout 5s /usr/local/bin/mcp-system-server >/dev/null 2>&1 || exit 1

# Expose metadata
LABEL maintainer="MCP System Server Team"
LABEL version="0.1.0"
LABEL description="MCP server for system operations using std::os"
LABEL org.opencontainers.image.source="https://github.com/your-repo/mcp-system-server"

# Set the entrypoint with support for both modes
ENTRYPOINT ["/usr/local/bin/mcp-system-server"]

# Expose port for TCP mode
EXPOSE 8080

# Default command can be overridden for TCP mode
CMD []
