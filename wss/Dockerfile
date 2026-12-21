# Build with the amd64/ and arm64/ Release archives extracted in the context.
FROM --platform=$BUILDPLATFORM debian:trixie-slim AS certificates
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates

FROM debian:trixie-slim
ARG TARGETARCH
COPY --from=certificates /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/
COPY --chmod=0755 ${TARGETARCH}/hbbs ${TARGETARCH}/hbbr /usr/local/bin/
WORKDIR /data
EXPOSE 21118/tcp 21119/tcp
CMD ["hbbs", "-k", "_"]
