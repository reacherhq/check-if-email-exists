#!/bin/ash

# This is the Dockerfile's entrypoint script.
# https://docs.docker.com/config/containers/multi-service_container/

chromedriver &
# Use exec so that the backend receives the SIGTERM sent by `docker stop`.
exec ./reacher_backend
