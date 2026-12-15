"""Exercise the live mTLS service started by NodeServiceTest with an independent driver."""
import sys
from pathlib import Path

import duckdb
import polars as pl
import pyarrow as pa
from adbc_driver_flightsql import DatabaseOptions, dbapi


def main(port: int, cert_dir: Path) -> None:
    cert = (cert_dir / "cert.pem").read_text(encoding="ascii")
    options = {
        DatabaseOptions.AUTHORIZATION_HEADER.value: "Bearer test-fixture",
        DatabaseOptions.TLS_ROOT_CERTS.value: cert,
        DatabaseOptions.MTLS_CERT_CHAIN.value: cert,
        DatabaseOptions.MTLS_PRIVATE_KEY.value: (cert_dir / "key.pem").read_text(encoding="ascii"),
    }
    uri = f"grpc+tls://127.0.0.1:{port}"
    with dbapi.connect(uri, db_kwargs=options, autocommit=True) as connection:
        with connection.cursor() as cursor:
            cursor.execute("SELECT price FROM t")
            result = cursor.fetch_arrow_table()
    expected = pa.table({"price": pa.array([9_000_000_001], type=pa.int64())})
    if not result.equals(expected):
        raise AssertionError(result)
    if pl.from_arrow(result)["price"].sum() != 9_000_000_001:
        raise AssertionError("Polars read a different value")
    with duckdb.connect(config={"threads": 1}) as db:
        db.register("prices", result)
        if db.execute("SELECT sum(price) FROM prices").fetchone() != (9_000_000_001,):
            raise AssertionError("DuckDB read a different value")
    print("ADBC Flight SQL, PyArrow, DuckDB and Polars passed")


if __name__ == "__main__":
    main(int(sys.argv[1]), Path(sys.argv[2]))
