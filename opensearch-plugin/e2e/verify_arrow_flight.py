#!/usr/bin/env python3
"""Flight against a disposable Security-enabled node. Never uses an existing cluster."""
import base64
import contextlib
import json
import os
from pathlib import Path
import secrets
import shutil
import socket
import ssl
import subprocess
import tempfile
import time
import urllib.error
import urllib.request
import zipfile

import pyarrow as pa
from adbc_driver_flightsql import DatabaseOptions as Option, dbapi

import nodectl

ROOT = Path(nodectl.REPO)
TABLES = ("flight_plain", "flight_java", "flight_native")
ROTATION = ("rotation_first", "rotation_second")


def port():
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]


def auth(user, password):
    return "Basic " + base64.b64encode(f"{user}:{password}".encode()).decode()


def rest(origin, context, password):
    def call(method, path, body=None, user="admin", *, ipc=False):
        payload = body if body is None or isinstance(body, bytes) else json.dumps(body).encode()
        media = "application/x-ndjson" if isinstance(body, bytes) else "application/json"
        headers = {"Content-Type": media, "Authorization": auth(user, password)}
        request = urllib.request.Request(origin + "/" + path, payload, headers, method=method)
        with urllib.request.urlopen(request, context=context, timeout=60) as response:
            if ipc:
                return response.headers.get("X-Arrow-Lease"), response.read()
            return json.load(response)
    return call


def configure(home, password):
    subprocess.run(["bash", "plugins/opensearch-security/tools/install_demo_configuration.sh",
                    "-y", "-i", "-s"], cwd=home, check=True, stdout=subprocess.DEVNULL,
                   env=dict(os.environ, OPENSEARCH_INITIAL_ADMIN_PASSWORD=password,
                            OPENSEARCH_JAVA_HOME=str(home / "jdk")))
    config = home / "config"
    subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1",
                    "-subj", "/CN=localhost", "-addext", "subjectAltName=IP:127.0.0.1,DNS:localhost",
                    "-keyout", "flight-key.pem", "-out", "flight.pem"], cwd=config,
                   stderr=subprocess.DEVNULL, check=True)
    return config / "flight.pem", config / "flight-key.pem"


def reader_role(call, team, *, hide_price=False):
    call("PUT", "_plugins/_security/api/roles/flight_reader", {"index_permissions": [{
        "index_patterns": [*TABLES, *ROTATION],
        "allowed_actions": ["read", "indices:data/read/accelerated_arrow*"],
        "dls": json.dumps({"term": {"team": team}}),
        "fls": ["team", "label"] if hide_price else ["team", "price", "label"],
        "masked_fields": ["label"],
    }]})


def seed(call, password, *, benchmark_provider=False):
    api = "_plugins/_security/api/"
    call("PUT", api + "internalusers/flight_reader", {"password": password})
    reader_role(call, "blue")
    call("PUT", api + "rolesmapping/flight_reader", {"users": ["flight_reader"]})
    tables = [*TABLES, "flight_private"]
    if benchmark_provider:
        tables.append(ROTATION[0])
    for table in tables:
        settings = {"number_of_shards": 1, "number_of_replicas": 0,
                    "index.engine.accelerated": table == "flight_native"}
        if table == ROTATION[0]:
            settings.update(key_settings())
            settings["index.engine.accelerated"] = True
        if table in ("flight_java", "flight_native"):
            settings.update({"index.store.type": "encrypted",
                             "index.store.encrypted.key_provider_type": "local_keystore"})
        fields = {key: {"type": "keyword"} for key in ("team", "label", "private_value")}
        fields["price"] = {"type": "long"}
        call("PUT", table, {"settings": settings, "mappings": {"properties": fields}})
        for i, team in enumerate(("blue", "red", "blue")):
            call("PUT", f"{table}/_doc/{i}?refresh=true", {
                "team": team, "price": 100 + i, "label": f"raw-{i}", "private_value": "restricted",
            })
        call("POST", f"{table}/_flush")


def pinned_read(call, sql, change):
    # ADBC drivers can read ahead. Hold the schema alone across a merge to prove
    # the worker still owns the same reader at the first explicit batch demand.
    def page(operation, lease="", sequence=0):
        return call("POST", "_plugins/accelerated/sql/arrow", {
            "operation": operation, "query": sql, "lease": lease, "sequence": sequence,
        }, user="flight_reader", ipc=True)

    lease, schema = page("OPEN")
    assert lease and schema
    try:
        change()
        chunks = [schema]
        for sequence in range(1, 10):
            token, data = page("NEXT", lease, sequence)
            assert token == lease and data
            chunks.append(data)
            if data == b"\xff" * 4 + bytes(4):
                break
        else:
            raise AssertionError("missing IPC end marker")
        with pa.ipc.open_stream(b"".join(chunks)) as reader:
            return reader.read_all()
    finally:
        page("CLOSE", lease)


def snapshot_check(call, table, sql, expected):
    def change():
        call("PUT", f"{table}/_doc/3?refresh=true", {"team": "blue", "price": 103, "label": "raw-3"})
        call("POST", f"{table}/_forcemerge?max_num_segments=1&wait_for_completion=true")
        assert call("GET", f"{table}/_count", user="flight_reader")["count"] == 3

    assert pinned_read(call, sql, change).equals(expected)


def check_policy_change(call):
    """A policy update can retain the same role name and user."""
    path = "_plugins/accelerated/sql/arrow"
    sql = "SELECT price FROM flight_java ORDER BY price"

    def page(operation, token="", sequence=0):
        return call("POST", path, {"query": sql, "operation": operation, "lease": token,
                                   "sequence": sequence}, user="flight_reader", ipc=True)

    token, schema = page("OPEN")
    assert token and schema
    try:
        reader_role(call, "red")
        assert call("GET", "flight_java/_count", user="flight_reader")["count"] == 1
        try:
            page("NEXT", token, 1)
        except urllib.error.HTTPError as e:
            if e.code not in (403, 404):
                raise
        else:
            raise AssertionError("previous reader survived a change of document policy")
    finally:
        reader_role(call, "blue")
        try:
            page("CLOSE", token)
        except urllib.error.HTTPError as e:
            if e.code != 404:
                raise
    print("An updated role invalidated the prior authorized reader", flush=True)


def check_schema_change(call, uri, options):
    """Separate planning and DoGet to change field visibility between the two RPCs."""
    import pyarrow.flight as flight

    # A protobuf Any wrapping CommandStatementQuery. Both fields have one-byte lengths.
    def field(number, data):
        assert len(data) < 128
        return bytes([(number << 3) | 2, len(data)]) + data

    name = b"type.googleapis.com/arrow.flight.protocol.sql.CommandStatementQuery"
    query = field(1, b"SELECT price FROM flight_native")
    descriptor = flight.FlightDescriptor.for_command(field(1, name) + field(2, query))
    rpc = flight.FlightCallOptions(timeout=15, headers=[
        (b"authorization", options[Option.AUTHORIZATION_HEADER.value].encode())
    ])
    with flight.FlightClient(uri, tls_root_certs=options[Option.TLS_ROOT_CERTS.value].encode(),
                             cert_chain=options[Option.MTLS_CERT_CHAIN.value].encode(),
                             private_key=options[Option.MTLS_PRIVATE_KEY.value].encode()) as client:
        info = client.get_flight_info(descriptor, rpc)
        assert info.schema.names == ["price"]
        try:
            reader_role(call, "blue", hide_price=True)
            try:
                reader = client.do_get(info.endpoints[0].ticket, rpc)
                schema = reader.schema
            except (flight.FlightUnauthorizedError, pa.ArrowKeyError):
                pass
            else:
                raise AssertionError(f"published a schema after field access changed: {schema}")
        finally:
            reader_role(call, "blue")
    print("Field policy change refused DoGet before schema delivery", flush=True)


def check_queries(call, uri, options):
    def query(connection, text):
        with connection.cursor() as cursor:
            cursor.execute(text)
            return cursor.fetch_arrow_table()

    with dbapi.connect(uri, db_kwargs=options, autocommit=True) as connection:
        for table in TABLES:
            expected = call("POST", f"{table}/_search", {
                "query": {"match_all": {}}, "size": 20, "sort": [{"price": "asc"}],
            }, user="flight_reader")["hits"]["hits"]
            docs = [h["_source"] for h in expected]
            assert [d["price"] for d in docs] == [100, 102], docs
            assert all("private_value" not in d and not d["label"].startswith("raw-") for d in docs)
            sql = f"SELECT price, label FROM {table} ORDER BY price"
            result = query(connection, sql)
            assert result.to_pylist() == [{"price": d["price"], "label": d["label"]} for d in docs], result
            assert "private_value" not in query(connection, f"SELECT * FROM {table}").column_names
            assert query(connection, f"SELECT COUNT(*) AS n FROM {table}").column(0).to_pylist() == [2]
            # Separate refreshes create multiple segment generations. Aggregation
            # and ordered LIMIT must operate on the complete authorized result.
            grouped = query(connection, f"SELECT team, COUNT(*) AS n, SUM(price) AS total "
                                        f"FROM {table} GROUP BY team ORDER BY team")
            assert grouped.to_pylist() == [{"team": "blue", "n": 2, "total": 202}]
            top = query(connection, f"SELECT price FROM {table} ORDER BY price DESC LIMIT 1")
            assert top.column(0).to_pylist() == [102]
            snapshot_check(call, table, sql, result)
            assert query(connection, sql).column("price").to_pylist() == [100, 102, 103]
            print(table, "authorized rows, masking, aggregation and snapshot checks passed", flush=True)
        pools = call("GET", "_cat/thread_pool?format=json&h=name,completed,rejected")
        pool = next(row for row in pools if row["name"] == "accelerated_arrow")
        assert int(pool["completed"]) > 16 and int(pool["rejected"]) == 0, pool
        for denied in ("SELECT private_value FROM flight_plain", "SELECT price FROM flight_private"):
            try:
                query(connection, denied)
            except dbapi.DatabaseError:
                continue
            raise AssertionError("unexpected result for a denied statement")
        check_denial_audit(call)
        check_policy_change(call)
        check_schema_change(call, uri, options)


def check_denial_audit(call):
    # Audit indexing is asynchronous. Restrict retrieved fields to the decision.
    fields = ["audit_category", "audit_request_privilege", "audit_request_effective_user"]
    for _ in range(30):
        result = call("POST", "security-auditlog-*/_search", {
            "size": 100, "_source": fields,
            "query": {"match": {"audit_category": "MISSING_PRIVILEGES"}},
        })
        for hit in result["hits"]["hits"]:
            event = hit["_source"]
            if (event.get("audit_category") == "MISSING_PRIVILEGES"
                    and event.get("audit_request_effective_user") == "flight_reader"
                    and event.get("audit_request_privilege") == "indices:data/read/accelerated_arrow"):
                print("Security audit recorded the denied Arrow action", flush=True)
                return
        time.sleep(1)
    raise AssertionError("missing Security audit decision for denied Arrow action")

def build_key_fixture(tmp):
    """Package a throwaway CryptoKeyProviderPlugin outside the production plugin."""
    home = Path(nodectl.pristine())
    jdk = home / "jdk/bin"
    classes = tmp / "classes"
    source = Path(__file__).with_name("FlightKeyFixture.java")
    subprocess.run([jdk / "javac", "-J-Xmx256m", "-J-XX:ActiveProcessorCount=2",
                    "--release", "25", "-cp", str(home / "lib/*"), "-d", classes, source], check=True)
    jar = tmp / "flight-key-fixture.jar"
    subprocess.run([jdk / "jar", "cf", jar, "-C", classes, "."], check=True)
    archive = tmp / "flight-key-fixture.zip"
    with zipfile.ZipFile(archive, "w") as package:
        package.write(jar, jar.name)
        package.writestr("plugin-descriptor.properties", """description=Disposable Flight key provider
version=1.0.0
name=flight-key-fixture
classname=fixture.flight.FlightKeyFixture
java.version=25
opensearch.version=3.9.0
""")
    return str(archive)


def key_settings():
    return {"index.store.type": "encrypted", "index.store.encrypted.key_provider_type": "flight-fixture",
            "index.store.encrypted.key_provider": "flight-rotation",
            "index.store.encrypted.key_cache_ttl": "0s", "index.store.encrypted.data_key_ttl": "0s"}


def check_key_lifecycle(call, uri, options, home, node):
    """Prove key changes through the managed store, with both key caches disabled."""
    def mode(value):
        path = home / "config/flight-fixture-mode"
        staging = path.with_suffix(".new")
        staging.write_text(value, encoding="ascii")
        staging.replace(path)

    def create(table):
        settings = {"number_of_shards": 1, "number_of_replicas": 0, **key_settings()}
        fields = {k: {"type": "keyword"} for k in ("team", "label", "private_value")}
        fields["price"] = {"type": "long"}
        call("PUT", table, {"settings": settings, "mappings": {"properties": fields}})
        for i, team in enumerate(("blue", "red")):
            call("PUT", f"{table}/_doc/{i}", {"team": team, "label": "raw", "price": i + 41,
                                             "private_value": "restricted"})
        call("POST", f"{table}/_refresh")
        call("POST", f"{table}/_flush")

    def reopen(table):
        call("POST", f"{table}/_close")
        call("POST", f"{table}/_open?wait_for_active_shards=1&timeout=20s")

    with dbapi.connect(uri, db_kwargs=options, autocommit=True) as connection:
        def read(table):
            with connection.cursor() as cursor:
                cursor.execute(f"SELECT price, label FROM {table}")
                return cursor.fetch_arrow_table().to_pylist()

        old, new = ROTATION
        mode("initial")
        create(old)
        expected = read(old)
        assert len(expected) == 1 and expected[0]["price"] == 41 and expected[0]["label"] != "raw"
        sql = f"SELECT price, label FROM {old}"
        assert pinned_read(call, sql, lambda: mode("rotated")).to_pylist() == expected
        create(new)
        reopen(old)
        assert read(old) == expected and read(new) == expected
        # The open reader already holds the decrypted segment. Revocation
        # denies new unwraps, without retroactively erasing pinned data.
        assert pinned_read(call, sql, lambda: mode("revoked")).to_pylist() == expected
        assert "flight fixture revoked version zero" not in nodectl._tail_errors(node, 2000)
        print("Pinned reader retained its authorized view across key rotation and revocation", flush=True)
        # Restore the provider while closing so any final commit can finish.
        mode("rotated")
        call("POST", f"{old}/_close")
        mode("revoked")
        call("POST", f"{old}/_open?wait_for_active_shards=0&timeout=5s")
        for _ in range(60):
            if "flight fixture revoked version zero" in nodectl._tail_errors(node, 2000):
                break
            time.sleep(0.5)
        else:
            raise AssertionError("no explicit denial from the test key provider")
        try:
            read(old)
        except dbapi.DatabaseError:
            pass
        else:
            raise AssertionError("revoked index returned data")
        reopen(new)
        assert read(new) == expected
        print("Key rotation, cold-open revocation and unaffected new key passed", flush=True)


@contextlib.contextmanager
def cluster(*, java_client=False, key_fixture=False, benchmark_provider=False):
    """Use a randomly named disposable distribution, never a shared node or index."""
    name = "flight-test-" + secrets.token_hex(8)
    password = "Ab7!" + secrets.token_hex(20)
    with tempfile.TemporaryDirectory(prefix="flight-provider-") as tmp:
        zips = [nodectl.latest_zip()]
        if key_fixture and benchmark_provider:
            raise ValueError("use a dedicated node for key lifecycle tests")
        if key_fixture or benchmark_provider:
            zips.append(build_key_fixture(Path(tmp)))
        home = Path(nodectl.dist(name, keep=["opensearch-security", "opensearch-custom-codecs"],
                                zips=zips, store_key=True))
    if home.resolve() != (Path(nodectl.NODE_HOME) / "dist" / name).resolve():
        raise RuntimeError("unexpected node home")
    try:
        cert, key = configure(home, password)
        http_port = port()
        origin = f"https://127.0.0.1:{http_port}"
        os.environ["NODECTL_SECURITY"] = "1"
        java_opts = ["-XX:ActiveProcessorCount=2"]
        # WSL's non-systemd cgroup path is outside the node's JVM metrics policy.
        # nodectl already fixes the heap at 1 GiB and we fix the CPU count above.
        if "microsoft" in os.uname().release.lower():
            java_opts.append("-XX:-UseContainerSupport")
        nodectl.run(name, name, http_port, transport=port(), wait=False,
                    java_opts=java_opts,
                    settings=["plugins.accelerated.sql.arrow.enabled=true",
                              "plugins.security.ssl.http.pemcert_filepath=flight.pem",
                              "plugins.security.ssl.http.pemkey_filepath=flight-key.pem",
                              "plugins.security.ssl.http.pemtrustedcas_filepath=flight.pem",
                              "plugins.accelerated.sql.max_rows=10000000"])
        call = rest(origin, ssl.create_default_context(cafile=str(cert)), password)
        for _ in range(180):
            if not nodectl.pid(name):
                raise RuntimeError(nodectl._tail_errors(name))
            try:
                call("GET", "")
                break
            except urllib.error.URLError:
                time.sleep(1)
        else:
            raise RuntimeError(nodectl._tail_errors(name))
        if benchmark_provider:
            (home / "config/flight-fixture-mode").write_text("initial", encoding="ascii")
        seed(call, password, benchmark_provider=benchmark_provider)
        with tempfile.TemporaryDirectory(prefix="flight-proof-") as tmp:
            trust = Path(tmp) / "trust.p12"
            jdk = home / "jdk/bin"
            subprocess.run([jdk / "keytool", "-importcert", "-noprompt", "-alias", "node", "-file", cert,
                            "-keystore", trust, "-storepass", "fixture"], check=True)
            gateway_port = port()
            uri = f"grpc+tls://127.0.0.1:{gateway_port}"
            classpath = os.environ["FLIGHT_CLASSPATH"]
            command = [jdk / "java", "-Xmx512m", "-XX:ActiveProcessorCount=2", "-Dio.netty.tryUnsafe=true",
                       "--sun-misc-unsafe-memory-access=allow", "--add-opens=java.base/java.nio=ALL-UNNAMED",
                       "--enable-native-access=ALL-UNNAMED", f"-Djavax.net.ssl.trustStore={trust}",
                       "-Djavax.net.ssl.trustStorePassword=fixture", "-cp", classpath,
                       "org.accelerated.lucene.flight.Gateway", origin, cert, key, "127.0.0.1", str(gateway_port), cert]
            gateway = subprocess.Popen(command, env=dict(os.environ, FLIGHT_TABLES=",".join((*TABLES, "flight_private"))))
            try:
                for _ in range(120):
                    if gateway.poll() is not None:
                        raise RuntimeError("Flight gateway exited before accepting connections")
                    try:
                        with socket.create_connection(("127.0.0.1", gateway_port), timeout=1):
                            break
                    except OSError:
                        time.sleep(0.25)
                else:
                    raise RuntimeError("Flight gateway startup timed out")
                options = {Option.AUTHORIZATION_HEADER.value: auth("flight_reader", password),
                           Option.TLS_ROOT_CERTS.value: cert.read_text(),
                           Option.MTLS_CERT_CHAIN.value: cert.read_text(),
                           Option.MTLS_PRIVATE_KEY.value: key.read_text()}
                if java_client:
                    client = command[:command.index("org.accelerated.lucene.flight.Gateway")]
                    subprocess.run([*client, "org.accelerated.lucene.flight.ManagedClientTest",
                                    str(gateway_port), cert, key], timeout=90, check=True, text=True,
                                   input=auth("flight_reader", password) + "\n")
                yield call, uri, options
                if key_fixture:
                    check_key_lifecycle(call, uri, options, home, name)
            finally:
                gateway.terminate()
                try:
                    gateway.wait(timeout=15)
                except subprocess.TimeoutExpired:
                    gateway.kill()
                    gateway.wait()
    finally:
        nodectl.rm(name)
        shutil.rmtree(home)


if __name__ == "__main__":
    with cluster(java_client=True, key_fixture=True) as fixture:
        check_queries(*fixture)
    print("OpenSearch Flight SQL Security plugin and local encrypted-store proof passed")
