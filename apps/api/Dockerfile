FROM rust:1-bookworm AS builder
WORKDIR /workspace
COPY Cargo.toml Cargo.lock* ./
COPY apps ./apps
COPY crates ./crates
RUN cargo build --release --bin rescuemesh-api

FROM debian:bookworm-slim AS runtime
ARG TARGETARCH
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates curl libaio1 unzip \
    && rm -rf /var/lib/apt/lists/*

RUN mkdir -p /opt/oracle && cd /opt/oracle && \
    if [ "$TARGETARCH" = "arm64" ]; then \
      IC_URL="https://download.oracle.com/otn_software/linux/instantclient/2360000/instantclient-basiclite-linux.arm64-23.6.0.24.10.zip"; \
    else \
      IC_URL="https://download.oracle.com/otn_software/linux/instantclient/2360000/instantclient-basiclite-linux.x64-23.6.0.24.10.zip"; \
    fi && \
    curl -fsSL -o instantclient.zip "$IC_URL" && \
    unzip -q instantclient.zip && rm -f instantclient.zip && \
    sh -c 'echo /opt/oracle/instantclient_* > /etc/ld.so.conf.d/oracle-instantclient.conf' && ldconfig

RUN useradd -u 10001 -m -s /usr/sbin/nologin appuser
COPY --from=builder /workspace/target/release/rescuemesh-api /usr/local/bin/rescuemesh-api
USER 10001:10001
ENV API_HOST=0.0.0.0 API_PORT=8080 TNS_ADMIN=/opt/oracle/wallet
EXPOSE 8080
CMD ["rescuemesh-api"]
