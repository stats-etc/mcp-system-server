#!/bin/bash

# Simple MCP System Server runner for Zed integration

set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
IMAGE_NAME="mcp-system-server:latest"

# Colors
GREEN='\033[0;32m'
BLUE='\033[0;34m'
RED='\033[0;31m'
NC='\033[0m'

log() {
    echo -e "${BLUE}[INFO]${NC} $1"
}

success() {
    echo -e "${GREEN}[OK]${NC} $1"
}

error() {
    echo -e "${RED}[ERROR]${NC} $1"
}

# Change to script directory
cd "$SCRIPT_DIR"

# Check Docker
if ! docker info >/dev/null 2>&1; then
    error "Docker is not running"
    exit 1
fi

# Create shared directory
if [ ! -d "shared" ]; then
    mkdir -p shared
    echo "Hello from MCP System Server!" > shared/README.txt
    success "Created shared directory"
else
    success "Shared directory exists"
fi

# Build if image doesn't exist
if ! docker image inspect "$IMAGE_NAME" >/dev/null 2>&1; then
    log "Building Docker image..."
    docker-compose build
    success "Image built"
else
    success "Docker image exists"
fi

# Show next steps
log "MCP System Server is ready!"
echo ""
echo "To use with Zed:"
echo "1. Copy content from zed-config.json to your Zed settings"
echo "2. Restart Zed"
echo "3. Test: 'List files in the shared directory'"
echo ""
echo "Manual commands:"
echo "  docker-compose up      # Start server"
echo "  docker-compose logs    # View logs"
echo "  docker-compose down    # Stop server"
