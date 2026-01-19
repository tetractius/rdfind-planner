# Multi-stage Dockerfile for Rdfind Duplicate Planner
# Builds the WASM application and runs the Rust API server

# =============================================================================
# Stage 1: Build the WASM application and server binary
# =============================================================================
FROM rust:1.76-bookworm as builder

# Install build dependencies
RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    && rm -rf /var/lib/apt/lists/*

# Add WASM target
RUN rustup target add wasm32-unknown-unknown

# Install trunk for WASM bundling
RUN cargo install trunk --locked

# Create app directory
WORKDIR /app

# Copy dependency files first for better layer caching
COPY Cargo.toml Cargo.lock* ./

# Create a dummy main.rs to build dependencies
RUN mkdir -p src && \
    echo 'fn main() { println!("Dummy"); }' > src/main.rs && \
    cargo build --release || true && \
    rm -rf src

# Copy the actual source code
COPY . .

# Build the WASM application
RUN trunk build --release

# Build the server binary
RUN cargo build --release

# =============================================================================
# Stage 2: Production image with the Rust server
# =============================================================================
FROM debian:bookworm-slim

# Install runtime dependencies
RUN apt-get update && apt-get install -y \
    ca-certificates \
    libssl3 \
    curl \
    && rm -rf /var/lib/apt/lists/*

# Create non-root user
RUN useradd -m -u 1000 app

# Create app directory
WORKDIR /app

# Copy the server binary from builder stage
COPY --from=builder /app/target/release/egui_rdfind_planner /app/server

# Copy built WASM application from builder stage
COPY --from=builder /app/dist /app/dist

# Set proper permissions
RUN chown -R app:app /app

# Switch to non-root user
USER app

# Expose port 8080
EXPOSE 8080

# Health check
HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
    CMD curl -f http://localhost:8080/api/health || exit 1

# Start the server
CMD ["/app/server", "--serve", "--port", "8080", "--static", "/app/dist"]
