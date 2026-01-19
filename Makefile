# Makefile for Rdfind Duplicate Planner
# Provides convenient commands for building and running the application

.PHONY: help install dev dev-web serve build build-release clean test lint docker docker-run

# Default target
help:
	@echo "Rdfind Duplicate Planner - Build Commands"
	@echo ""
	@echo "Setup:"
	@echo "  make install      - Install required tools (trunk, wasm target)"
	@echo ""
	@echo "Development:"
	@echo "  make dev          - Run native desktop application"
	@echo "  make dev-web      - Run web version with hot reload (port 8080)"
	@echo "  make serve        - Run API server with WASM frontend (port 8080)"
	@echo ""
	@echo "Building:"
	@echo "  make build        - Build WASM for production"
	@echo "  make build-release - Build optimized WASM for production"
	@echo "  make build-server - Build server binary for production"
	@echo ""
	@echo "Testing:"
	@echo "  make test         - Run tests"
	@echo "  make lint         - Run clippy linter"
	@echo ""
	@echo "Docker:"
	@echo "  make docker       - Build Docker image"
	@echo "  make docker-run   - Run Docker container (port 8080)"
	@echo ""
	@echo "Cleanup:"
	@echo "  make clean        - Remove build artifacts"

# Install required tools
install:
	@echo "Installing Rust WASM target..."
	rustup target add wasm32-unknown-unknown
	@echo "Installing Trunk..."
	cargo install trunk --locked
	@echo "Done! You can now run 'make dev' or 'make dev-web'"

# Run native desktop application
dev:
	cargo run

# Run web version with hot reload
dev-web:
	trunk serve --open

# Run API server with WASM frontend (build first if needed)
serve: build
	@echo "Starting API server on http://localhost:8080"
	@echo "API endpoints available:"
	@echo "  POST /api/upload       - Upload rdfind output"
	@echo "  GET  /api/session/:id  - Get session data"
	cargo run -- --serve --port 8080 --static dist

# Build WASM for production
build:
	trunk build

# Build server binary for production
build-server: build
	cargo build --release
	@echo ""
	@echo "Server binary built at: target/release/egui_rdfind_planner"
	@echo "Run with: ./target/release/egui_rdfind_planner --serve --static dist"

# Build optimized WASM for production
build-release:
	trunk build --release
	@echo ""
	@echo "Build complete! Files are in the 'dist' directory."
	@echo "To deploy, copy the contents of 'dist' to your web server."

# Clean build artifacts
clean:
	cargo clean
	rm -rf dist

# Run tests
test:
	cargo test

# Run clippy linter
lint:
	cargo clippy -- -W clippy::all

# Build Docker image
docker:
	docker build -t rdfind-planner .

# Run Docker container
docker-run: docker
	@echo "Starting Rdfind Planner on http://localhost:8080"
	docker run -p 8080:80 --rm rdfind-planner
