# 🔍 Rdfind Duplicate Planner

A modern web-based tool built with Rust and egui for managing duplicate files discovered by [rdfind](https://github.com/pauldreik/rdfind). Upload your rdfind output, select which duplicates to remove, and generate a portable Python 3 script to safely clean up your files.

![Rust](https://img.shields.io/badge/Rust-1.76+-orange)
![License](https://img.shields.io/badge/License-MIT-blue)
![Platform](https://img.shields.io/badge/Platform-Web%20%7C%20Desktop-green)

## ✨ Features

- **📁 File Upload**: Upload rdfind output files directly in the browser
- **🌲 Tree View**: Visual hierarchical display of duplicate groups
- **☑️ Selection**: Checkbox-based selection of files to remove
- **🔍 Search/Filter**: Filter duplicates by path or filename
- **📊 Statistics**: Real-time display of space savings
- **📜 Script Generation**: Generate portable Python 3 removal scripts
- **🔒 Safe by Default**: Scripts run in dry-run mode by default
- **🌐 Web & Desktop**: Runs as WASM in browsers or native desktop app
- **🔗 REST API**: Upload files via API and get shareable session links

## 🚀 Quick Start

### Prerequisites

```bash
# Install Rust (if not already installed)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Add WASM target
rustup target add wasm32-unknown-unknown

# Install Trunk (WASM bundler)
cargo install trunk
```

### Development

```bash
# Clone the repository
git clone https://github.com/yourusername/egui_rdfind_planner.git
cd egui_rdfind_planner

# Run in development mode (native GUI)
cargo run

# Run in development mode (web with hot reload)
trunk serve --open

# Run API server with WASM frontend
make serve
```

### Building for Production

```bash
# Build WASM for production
trunk build --release

# Build server binary
cargo build --release

# Run production server
./target/release/egui_rdfind_planner --serve --port 8080 --static dist
```

## 📡 REST API

The server provides a REST API for programmatic uploads, enabling automation and integration with other tools.

### API Endpoints

| Endpoint | Method | Description |
|----------|--------|-------------|
| `/api/upload` | POST | Upload via JSON body |
| `/api/upload/file` | POST | Upload via raw file content |
| `/api/upload/form` | POST | Upload via multipart form |
| `/api/session/:id` | GET | Get session data |
| `/api/health` | GET | Health check |
| `/api/stats` | GET | Server statistics |

### Upload Methods

#### 1. Multipart Form Upload (Recommended)

```bash
# Simple file upload
curl -F 'file=@results.txt' http://localhost:8080/api/upload/form

# With custom filename
curl -F 'file=@/path/to/results.txt' -F 'filename=my_scan.txt' http://localhost:8080/api/upload/form
```

#### 2. Raw File Upload

```bash
# Upload file directly (use --data-binary to preserve newlines)
curl -X POST --data-binary @results.txt http://localhost:8080/api/upload/file

# With filename in query parameter
curl -X POST --data-binary @results.txt "http://localhost:8080/api/upload/file?filename=results.txt"
```

#### 3. JSON Upload

```bash
curl -X POST -H "Content-Type: application/json" \
  -d '{"content":"...", "filename":"results.txt"}' \
  http://localhost:8080/api/upload
```

### API Response

All upload endpoints return the same JSON response:

```json
{
  "session_id": "a1b2c3d4-e5f6-7890-abcd-ef1234567890",
  "url": "/?session=a1b2c3d4-e5f6-7890-abcd-ef1234567890",
  "groups": 5,
  "total_files": 12,
  "wasted_space": 10485760
}
```

Open the full URL in a browser to view and manage the duplicates:
```
http://localhost:8080/?session=a1b2c3d4-e5f6-7890-abcd-ef1234567890
```

### Python Upload Script

A Python script is included for easy uploads:

```bash
# Basic usage
python scripts/upload.py results.txt

# Specify server
python scripts/upload.py results.txt --server http://myserver:8080

# Get only the URL (for scripting)
python scripts/upload.py results.txt --quiet

# Get JSON output
python scripts/upload.py results.txt --output json
```

**Example output:**
```
╔═══════════════════════════════════════════════════════════╗
║         🔍 Rdfind Duplicate Planner - Upload Complete     ║
╠═══════════════════════════════════════════════════════════╣
║  📁 File: results.txt                                     ║
║  📊 Duplicate Groups: 5                                   ║
║  📋 Total Files: 12                                       ║
║  💾 Wasted Space: 10.00 MB                                ║
╠═══════════════════════════════════════════════════════════╣
║  📋 Share this link:                                      ║
║  http://localhost:8080/?session=abc123...                 ║
╚═══════════════════════════════════════════════════════════╝
```

## 🐳 Deployment with Docker

### Build and Run

```bash
# Build Docker image
docker build -t rdfind-planner .

# Run container
docker run -p 8080:8080 rdfind-planner
```

### Docker Compose

```bash
# Start the service
docker-compose up -d

# View logs
docker-compose logs -f

# Stop
docker-compose down
```

### Behind a Reverse Proxy (Traefik)

The included `docker-compose.yml` has Traefik labels configured:

```yaml
labels:
  - "traefik.enable=true"
  - "traefik.http.routers.rdfind.rule=Host(`rdfind.yourdomain.com`)"
  - "traefik.http.routers.rdfind.entrypoints=websecure"
  - "traefik.http.routers.rdfind.tls.certresolver=letsencrypt"
  - "traefik.http.services.rdfind.loadbalancer.server.port=8080"
```

### Behind Nginx Reverse Proxy

```nginx
server {
    listen 80;
    server_name rdfind.yourdomain.com;

    location / {
        proxy_pass http://rdfind-planner:8080;
        proxy_http_version 1.1;
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
        
        # WebSocket support (if needed)
        proxy_set_header Upgrade $http_upgrade;
        proxy_set_header Connection "upgrade";
        
        # Timeouts for large uploads
        proxy_read_timeout 300s;
        proxy_send_timeout 300s;
        client_max_body_size 50M;
    }
}
```

## 📋 Usage

### Step 1: Generate rdfind Output

```bash
# Scan for duplicates
rdfind -outputname results.txt /path/to/scan

# Or with more options
rdfind -followsymlinks false -removeidentinode true -outputname results.txt /path1 /path2
```

### Step 2: Upload to Planner

**Option A: Web Interface**
1. Open the Rdfind Planner in your browser
2. Click "Open File" or drag & drop your `results.txt`
3. Browse the duplicate groups in the tree view

**Option B: API Upload**
```bash
# Upload and get shareable link
curl -F 'file=@results.txt' http://localhost:8080/api/upload/form

# Or use the Python script
python scripts/upload.py results.txt
```

### Step 3: Select Duplicates

- Expand groups to see original and duplicate files
- Check the boxes next to files you want to remove
- Use "Select All Duplicates" for quick selection
- Filter by path using the search box

### Step 4: Generate Removal Script

1. Click "Preview Script" to review the generated Python script
2. Click "Download Script" to save `remove_duplicates.py`

### Step 5: Execute Removal

```bash
# Preview what would be deleted (recommended first)
python3 remove_duplicates.py --dry-run

# Actually remove the files
python3 remove_duplicates.py
```

## 📁 rdfind Output Format

The tool parses standard rdfind output format:

```
# Automatically generated
# duptype id depth size device inode priority name
DUPTYPE_FIRST_OCCURRENCE 1 1 1024 66306 123456 1 /home/user/file.txt
DUPTYPE_WITHIN_SAME_TREE -1 1 1024 66306 123457 1 /home/user/backup/file.txt
```

## 🔐 Security Notes

- **Session expiration**: Sessions expire after 1 hour
- **In-memory storage**: Sessions are stored in memory (lost on restart)
- **No authentication**: Add authentication via reverse proxy if needed
- **Portable scripts**: Generated Python scripts have no dependencies
- **Dry-run default**: Scripts default to preview mode

## 🛠️ Development

### Project Structure

```
egui_rdfind_planner/
├── Cargo.toml              # Rust dependencies
├── Trunk.toml              # WASM build configuration
├── index.html              # Web entry point
├── src/
│   ├── main.rs             # Application entry point
│   ├── app.rs              # egui UI implementation
│   ├── server.rs           # REST API server
│   ├── rdfind_parser.rs    # rdfind output parser
│   └── script_generator.rs # Python script generator
├── scripts/
│   └── upload.py           # Python upload script
└── README.md
```

### Make Commands

```bash
make help           # Show all commands
make dev            # Run native desktop application
make dev-web        # Run web version with hot reload
make serve          # Run API server with WASM frontend
make build          # Build WASM for production
make build-server   # Build server binary for production
make test           # Run tests
make lint           # Run clippy linter
make docker         # Build Docker image
make docker-run     # Run Docker container
```

### Running Tests

```bash
cargo test
```

### Building Native App

```bash
cargo build --release
./target/release/egui_rdfind_planner
```

### Running Server Mode

```bash
# Build WASM first
trunk build

# Run server
cargo run -- --serve --port 8080 --static dist
```

## 📄 License

MIT License - see [LICENSE](LICENSE) for details.

## 🤝 Contributing

Contributions are welcome! Please feel free to submit a Pull Request.

## 📚 Related Projects

- [rdfind](https://github.com/pauldreik/rdfind) - Find duplicate files
- [egui](https://github.com/emilk/egui) - Immediate mode GUI library for Rust
- [eframe](https://github.com/emilk/egui/tree/master/crates/eframe) - egui framework for native and web
- [axum](https://github.com/tokio-rs/axum) - Web framework for Rust