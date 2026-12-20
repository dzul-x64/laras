FROM ubuntu:24.04
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends python3 gcc libc6-dev binutils && rm -rf /var/lib/apt/lists/*
COPY frozen /observer/frozen
COPY replay.py /observer/replay.py
WORKDIR /src
ENTRYPOINT ["/usr/bin/python3","-IB","/observer/replay.py"]
