# 🔧 Installation Guide

Get mt2mx v3.1.1 up and running quickly with these comprehensive installation instructions.

## Table of Contents

- [Quick Start](#quick-start)
- [Docker Installation](#docker-installation)
- [From Source](#from-source)
- [Configuration](#configuration)
- [Production Deployment](#production-deployment)
- [Troubleshooting](#troubleshooting)

---

## Quick Start

Ready to dive in? Here's the quickest way to get mt2mx working:

### 🐳 Docker (Recommended)

Docker provides the easiest and fastest setup:

```bash
# Pull and run the latest mt2mx image
docker run -p 3000:3000 plasmatic/mt2mx:latest

# Open mt2mx in your browser
open http://localhost:3000/swagger-ui
```

### 🔍 Verify Installation

To ensure mt2mx is working correctly, run these commands:

```bash
# Check health status
curl http://localhost:3000/health

# Test unified transformation endpoint (auto-detects direction)
curl -X POST http://localhost:3000/api/transform \
  -H "Content-Type: application/json" \
  -d '{
    "message": "{1:F01BNPAFRPPXXX0000000000}{2:O1031234240101DEUTDEFFXXXX12345678952401011234N}{4::20:TEST123:32A:240101USD100,00:50K:SENDER:59:RECEIVER:71A:OUR-}",
    "validation": true
  }'
```

---

## Docker Installation

### Prerequisites

Before installing, ensure your system meets these requirements:

- Docker 20.10+ or Docker Desktop
- 2GB available RAM
- 1GB available disk space

### Standard Installation

For most users, this is the recommended installation method:

```bash
# Create a dedicated directory for mt2mx
mkdir ~/mt2mx && cd ~/mt2mx

# Download and run the latest mt2mx container
docker run -d \
  --name mt2mx \
  -p 3000:3000 \
  --restart unless-stopped \
  plasmatic/mt2mx:latest
```

### Development Installation

If you're developing custom workflows or using external packages, use this setup:

```bash
# Run mt2mx with your local package and configuration
docker run -d \
  --name mt2mx-dev \
  -p 3000:3000 \
  -v $(pwd)/mt2mx-package-swift-cbpr:/packages/swift-cbpr:ro \
  -v $(pwd)/mt2mx.config.json:/app/mt2mx.config.json:ro \
  -v $(pwd)/logs:/var/log/mt2mx \
  -e MT2MX_PACKAGE_PATH=/packages/swift-cbpr \
  plasmatic/mt2mx:latest
```

### Docker Compose

For easier management of your Docker containers, use Docker Compose. First, create a `docker-compose.yml` file:

```yaml
version: '3.8'

services:
  mt2mx:
    image: plasmatic/mt2mx:latest
    container_name: mt2mx
    ports:
      - "3000:3000"
    volumes:
      # Mount workflow package
      - ./mt2mx-package-swift-cbpr:/packages/swift-cbpr:ro
      # Mount configuration file
      - ./mt2mx.config.json:/app/mt2mx.config.json:ro
      # Mount logs directory
      - ./logs:/var/log/mt2mx
    environment:
      - MT2MX_PACKAGE_PATH=/packages/swift-cbpr
      - RUST_LOG=info
      - TOKIO_WORKER_THREADS=auto
    restart: unless-stopped
    healthcheck:
      test: ["CMD", "curl", "-f", "http://localhost:3000/health"]
      interval: 30s
      timeout: 10s
      retries: 3
      start_period: 40s
```

Then, use these commands to manage your mt2mx services:

```bash
# Start all services defined in docker-compose.yml
docker-compose up -d

# View real-time logs for the mt2mx service
docker-compose logs -f mt2mx

# Stop and remove all services
docker-compose down

# Reload workflows without restart
curl -X POST http://localhost:3000/admin/reload-workflows
```

---

## From Source

### Prerequisites

For those who want to build mt2mx from source, ensure you have the following installed:

- **Rust**: 1.75 or later
- **Cargo**: Latest version
- **Git**: For cloning the repository
- **Workflow Package**: mt2mx-package-swift-cbpr (separate repository)

### Installation Steps

Follow these steps to install mt2mx from source:

1. **Install Rust**:
   ```bash
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   source $HOME/.cargo/env
   ```

2. **Clone Repository**:
   ```bash
   git clone https://github.com/yistabraq/mt2mx.git
   cd mt2mx
   ```

3. **Clone Workflow Package**:
   ```bash
   # Clone the workflow package to parent directory
   cd ..
   git clone https://github.com/yistabraq/mt2mx-package-swift-cbpr.git
   cd mt2mx
   ```

4. **Build Application**:
   Choose between a debug or release build:
   ```bash
   # Debug build (faster compilation, for development)
   cargo build

   # Release build (optimized for performance)
   cargo build --release
   ```

5. **Run Application**:
   Start mt2mx in your preferred mode:
   ```bash
   # Debug mode with info logging
   RUST_LOG=info cargo run

   # Release mode
   ./target/release/mt2mx

   # With custom configuration
   RUST_LOG=debug cargo run
   ```

### Directory Structure

After installation, your directory structure should look like:

```
parent-directory/
├── mt2mx/                       # Main application
│   ├── src/                       # Source code
│   ├── Cargo.toml                 # Rust dependencies
│   ├── mt2mx.config.json        # Optional: Runtime configuration
│   └── docs/                      # Documentation
└── mt2mx-package-swift-cbpr/    # Workflow package (external)
    ├── mt2mx-package.json       # Package configuration
    ├── transform/                 # Transformation workflows
    ├── generate/                  # Generation workflows
    ├── validate/                  # Validation workflows
    └── scenarios/                 # Test scenarios
```

---

## Configuration

### Creating mt2mx.config.json

Create an optional configuration file in the mt2mx root directory:

```bash
cd mt2mx
cat > mt2mx.config.json << 'EOF'
{
  "packages": [
    {
      "path": "../mt2mx-package-swift-cbpr",
      "enabled": true
    }
  ],
  "server": {
    "host": "0.0.0.0",
    "port": 3000,
    "runtime": {
      "tokio_worker_threads": "auto",
      "thread_name_prefix": "mt2mx-worker"
    }
  },
  "logging": {
    "format": "compact",
    "level": "info",
    "show_target": false,
    "file_output": {
      "enabled": false
    }
  },
  "api_docs": {
    "enabled": true,
    "title": "mt2mx API",
    "server_url": "http://localhost:3000"
  },
  "defaults": {
    "package_path": "../mt2mx-package-swift-cbpr"
  }
}
EOF
```

**Note**: If no `mt2mx.config.json` is present, mt2mx uses built-in defaults and looks for the package at `../mt2mx-package-swift-cbpr`.

### Environment Variables

Configure these environment variables for your setup:

```bash
# Path to workflow package (overrides config file)
export MT2MX_PACKAGE_PATH=../mt2mx-package-swift-cbpr

# Logging level (error, warn, info, debug, trace)
export RUST_LOG=info

# Number of Tokio worker threads (auto = CPU count)
export TOKIO_WORKER_THREADS=auto

# OpenAPI server URL override
export API_SERVER_URL=http://localhost:3000
```

### Logging Configuration

mt2mx offers flexible logging configurations:

```bash
# Available log levels
export RUST_LOG=error    # Errors only
export RUST_LOG=warn     # Warnings and errors
export RUST_LOG=info     # General information (recommended)
export RUST_LOG=debug    # Detailed debugging
export RUST_LOG=trace    # Extremely verbose

# Module-specific logging
export RUST_LOG=info,mt2mx::handlers=debug,dataflow_rs=trace
```

---

## Production Deployment

### System Requirements

For optimal performance in a production environment, ensure your system meets these requirements:

| Component | Minimum | Recommended |
|-----------|---------|-------------|
| **CPU** | 2 cores | 4+ cores |
| **RAM** | 1GB | 4GB+ |
| **Storage** | 2GB | 10GB+ |
| **Network** | 100Mbps | 1Gbps+ |

### Production Configuration

Create a production-ready configuration:

**mt2mx.config.json**:
```json
{
  "packages": [
    {
      "path": "/opt/mt2mx/packages/swift-cbpr-v2.0",
      "enabled": true
    }
  ],
  "server": {
    "host": "0.0.0.0",
    "port": 3000,
    "runtime": {
      "tokio_worker_threads": "16"
    }
  },
  "logging": {
    "format": "json",
    "level": "info",
    "show_target": false,
    "file_output": {
      "enabled": true,
      "directory": "/var/log/mt2mx",
      "file_prefix": "mt2mx-prod",
      "rotation": "daily"
    }
  },
  "api_docs": {
    "enabled": true,
    "title": "Production Transformation API",
    "server_url": "https://api.production.com"
  }
}
```

### Systemd Service (Linux)

Create a systemd service for automatic startup:

```bash
sudo tee /etc/systemd/system/mt2mx.service << 'EOF'
[Unit]
Description=mt2mx SWIFT MT ↔ ISO 20022 Transformation Service
After=network.target

[Service]
Type=simple
User=mt2mx
Group=mt2mx
WorkingDirectory=/opt/mt2mx
Environment="RUST_LOG=info"
Environment="MT2MX_PACKAGE_PATH=/opt/mt2mx/packages/swift-cbpr"
ExecStart=/opt/mt2mx/mt2mx
Restart=always
RestartSec=10

[Install]
WantedBy=multi-user.target
EOF

# Enable and start service
sudo systemctl daemon-reload
sudo systemctl enable mt2mx
sudo systemctl start mt2mx

# Check status
sudo systemctl status mt2mx
```

### Kubernetes Deployment

Example Kubernetes deployment configuration:

**deployment.yaml**:
```yaml
apiVersion: apps/v1
kind: Deployment
metadata:
  name: mt2mx
  namespace: financial-services
spec:
  replicas: 3
  selector:
    matchLabels:
      app: mt2mx
  template:
    metadata:
      labels:
        app: mt2mx
    spec:
      containers:
      - name: mt2mx
        image: plasmatic/mt2mx:3.1.1
        ports:
        - containerPort: 3000
          name: http
        env:
        - name: RUST_LOG
          value: "info"
        - name: TOKIO_WORKER_THREADS
          value: "8"
        - name: MT2MX_PACKAGE_PATH
          value: "/packages/swift-cbpr"
        volumeMounts:
        - name: package-volume
          mountPath: /packages
          readOnly: true
        - name: config-volume
          mountPath: /app/config
          readOnly: true
        resources:
          requests:
            memory: "1Gi"
            cpu: "500m"
          limits:
            memory: "4Gi"
            cpu: "2000m"
        livenessProbe:
          httpGet:
            path: /health
            port: 3000
          initialDelaySeconds: 30
          periodSeconds: 10
        readinessProbe:
          httpGet:
            path: /health
            port: 3000
          initialDelaySeconds: 10
          periodSeconds: 5
      volumes:
      - name: package-volume
        configMap:
          name: mt2mx-package
      - name: config-volume
        configMap:
          name: mt2mx-config
---
apiVersion: v1
kind: Service
metadata:
  name: mt2mx
  namespace: financial-services
spec:
  selector:
    app: mt2mx
  ports:
  - protocol: TCP
    port: 80
    targetPort: 3000
  type: LoadBalancer
```

### Performance Tuning

Optimize for your workload:

```bash
# High-throughput configuration
export TOKIO_WORKER_THREADS=16
export RUST_LOG=warn  # Reduce logging overhead
./target/release/mt2mx

# Low-latency configuration
export TOKIO_WORKER_THREADS=8
export RUST_LOG=info
./target/release/mt2mx

# Resource-constrained environment
export TOKIO_WORKER_THREADS=2
export RUST_LOG=error
./target/release/mt2mx
```

---

## Troubleshooting

### Common Issues

#### 1. Package Not Found

**Error**:
```
Error: Package configuration not found: ../mt2mx-package-swift-cbpr/mt2mx-package.json
```

**Solution**:
```bash
# Clone the workflow package
cd ..
git clone https://github.com/yistabraq/mt2mx-package-swift-cbpr.git
cd mt2mx

# Or set custom path
export MT2MX_PACKAGE_PATH=/path/to/package
cargo run
```

#### 2. Port Already in Use

**Error**:
```
Error: Address already in use (os error 48)
```

**Solution**:
```bash
# Check what's using port 3000
lsof -i :3000

# Kill the process or use a different port
export PORT=8080
cargo run
```

Or in `mt2mx.config.json`:
```json
{
  "server": {
    "port": 8080
  }
}
```

#### 3. Permission Denied (Linux)

**Error**:
```
Error: Permission denied (os error 13)
```

**Solution**:
```bash
# Option 1: Use port > 1024
export PORT=3000

# Option 2: Run with sudo (not recommended)
sudo -E cargo run

# Option 3: Grant capabilities (recommended)
sudo setcap 'cap_net_bind_service=+ep' ./target/release/mt2mx
```

#### 4. Workflow Reload Fails

**Error**:
```
Failed to reload workflows: Invalid workflow syntax
```

**Solution**:
```bash
# Check workflow JSON syntax
cd ../mt2mx-package-swift-cbpr
find . -name "*.json" -exec jsonlint {} \;

# View detailed error
RUST_LOG=debug cargo run
```

### Getting Help

#### Check Logs

```bash
# View all logs
RUST_LOG=debug cargo run 2>&1 | tee mt2mx.log

# View specific module
RUST_LOG=mt2mx::handlers=trace cargo run

# Production logs (if file output enabled)
tail -f /var/log/mt2mx/mt2mx-prod.log
```

#### Health Check

```bash
# Basic health check
curl http://localhost:3000/health | jq

# Expected response
{
  "status": "healthy",
  "timestamp": "2025-10-14T10:00:00Z",
  "engines": {
    "transform": "ready",
    "generation": "ready",
    "validation": "ready"
  },
  "capabilities": [
    "bidirectional_transformation",
    "sample_generation",
    "message_validation",
    "workflow_reload"
  ]
}
```

#### Test API Endpoints

```bash
# Test transformation
curl -X POST http://localhost:3000/api/transform \
  -H "Content-Type: application/json" \
  -d '{"message": "..."}' | jq

# Test generation
curl -X POST http://localhost:3000/api/generate \
  -H "Content-Type: application/json" \
  -d '{"message_type": "MT103", "scenario": "standard"}' | jq

# Test validation
curl -X POST http://localhost:3000/api/validate \
  -H "Content-Type: application/json" \
  -d '{"message": "..."}' | jq
```

### Documentation

- [Configuration Guide](configuration.md) - Detailed configuration options
- [Architecture Guide](architecture.md) - Technical architecture details
- [Message Formats](message-formats.md) - Supported message types

### Community Support

- [GitHub Issues](https://github.com/yistabraq/mt2mx/issues)
- [GitHub Discussions](https://github.com/yistabraq/mt2mx/discussions)

---

## Next Steps

After installation, explore these resources to get the most out of mt2mx:

1. **[Configuration Guide](configuration.md)** - Learn about all configuration options
2. **[Architecture Guide](architecture.md)** - Understand the technical architecture
3. **[Message Formats](message-formats.md)** - Complete list of supported message types
4. **[Swagger UI](http://localhost:3000/swagger-ui)** - Interactive API documentation

---

## Quick Reference

### Common Commands

```bash
# Development
cargo run                           # Run in debug mode
RUST_LOG=debug cargo run           # Run with debug logging

# Production
cargo build --release              # Build optimized binary
./target/release/mt2mx           # Run release binary

# Docker
docker run -p 3000:3000 plasmatic/mt2mx:latest
docker-compose up -d

# Administration
curl -X POST http://localhost:3000/admin/reload-workflows
curl http://localhost:3000/health
curl http://localhost:3000/api/packages
```

### Environment Variables Quick Reference

| Variable | Purpose | Example |
|----------|---------|---------|
| `MT2MX_PACKAGE_PATH` | Workflow package path | `../mt2mx-package-swift-cbpr` |
| `RUST_LOG` | Logging level | `info` |
| `TOKIO_WORKER_THREADS` | Worker threads | `auto` or `8` |
| `API_SERVER_URL` | API server URL | `https://api.example.com` |

---
