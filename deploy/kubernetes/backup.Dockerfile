FROM debian:bookworm-slim

ARG STELLAR_CLI_VERSION=26.0.0

RUN apt-get update && apt-get install -y --no-install-recommends \
    awscli \
    ca-certificates \
    curl \
    jq \
    && rm -rf /var/lib/apt/lists/* \
    && curl -fsSL "https://github.com/stellar/stellar-cli/releases/download/v${STELLAR_CLI_VERSION}/stellar-cli-${STELLAR_CLI_VERSION}-x86_64-unknown-linux-gnu.tar.gz" \
       | tar -xz -C /usr/local/bin stellar

COPY scripts/backup_contract.sh /usr/local/bin/backup_contract.sh

USER 10001:10001
ENV HOME=/tmp
ENTRYPOINT ["/usr/local/bin/backup_contract.sh"]
