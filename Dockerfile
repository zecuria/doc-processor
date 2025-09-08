FROM  --platform=linux/amd64 node:20-bullseye

# Install system dependencies and Rust
RUN apt-get update && apt-get install -y \
    build-essential \
    curl \
    pkg-config \
    libssl-dev \
    clang \
    libclang-dev \
    && rm -rf /var/lib/apt/lists/*

# Install Rust
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
ENV PATH="/root/.cargo/bin:${PATH}"

# Enable corepack and set up yarn
RUN corepack enable
RUN corepack prepare yarn@4.9.2 --activate

# Set working directory
WORKDIR /app

# Copy package files for better Docker layer caching
COPY package.json yarn.lock ./

# Create a minimal .yarnrc.yml without the yarnPath (since we installed yarn globally)
RUN echo "nodeLinker: node-modules" > .yarnrc.yml

# Install yarn dependencies (including dev dependencies needed for server)
# Temporarily set NODE_ENV to development to ensure dev dependencies are installed
RUN NODE_ENV=development yarn install --immutable

# Install PDFium to global library path
ENV PDFIUM_VERSION=7269
RUN curl -L "https://github.com/bblanchon/pdfium-binaries/releases/download/chromium%2F${PDFIUM_VERSION}/pdfium-linux-x64.tgz" -o /tmp/pdfium.tgz \
    && mkdir -p /tmp/pdfium \
    && tar -xzf /tmp/pdfium.tgz -C /tmp/pdfium \
    && cp -r /tmp/pdfium/lib/* /usr/local/lib/ 2>/dev/null || true \
    && ldconfig \
    && rm -rf /tmp/pdfium /tmp/pdfium.tgz

# Copy source files and build configuration
COPY Cargo.toml build.rs rustfmt.toml ./
COPY src/ ./src/

# Build the worker binary
RUN yarn build:worker

# Build the main package
RUN yarn build

# Copy server files
COPY server/ ./server/

# Expose port
EXPOSE 8080

# Set environment variable for port (can be overridden)
ENV PORT=8080

# Add all possible library paths for debugging - remove one by one to isolate which works
ENV LD_LIBRARY_PATH="/usr/local/lib:/usr/lib:/lib:/usr/lib64:/lib64:/app:/app/lib:${LD_LIBRARY_PATH}"


# Update library cache after all copies
RUN ldconfig


# Run the server
CMD ["yarn", "server"]
