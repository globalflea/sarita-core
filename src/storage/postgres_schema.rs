// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! PostgreSQL and TimescaleDB schema contract and SQL generation definitions for WAL persistence.

/// Canonical table name used for WAL record persistence.
pub const DEFAULT_POSTGRES_WAL_TABLE: &str = "sarita_wal_records";

/// PostgreSQL and TimescaleDB schema contract and SQL generation definitions for WAL persistence.
pub struct PostgresSchemaContract;

impl PostgresSchemaContract {
    /// Generates the canonical `CREATE TABLE` DDL statement.
    #[must_use]
    pub fn create_table_sql(table_name: &str, include_node_id: bool, as_timescale_hypertable: bool) -> String {
        let pk_clause = if include_node_id {
            "PRIMARY KEY (node_id, sequence_number)"
        } else {
            "PRIMARY KEY (sequence_number)"
        };
        let node_id_column = if include_node_id {
            "    node_id               VARCHAR(64) NOT NULL,\n"
        } else {
            ""
        };

        let mut sql = format!(
            "CREATE TABLE IF NOT EXISTS {table_name} (\n\
            {node_id_column}\
                sequence_number       BIGINT NOT NULL,\n\
                timestamp_millis      BIGINT NOT NULL,\n\
                offset_bytes          BIGINT NOT NULL,\n\
                byte_size             INTEGER NOT NULL,\n\
                crc64                 BIGINT NOT NULL,\n\
                magic                 INTEGER NOT NULL,\n\
                payload               BYTEA NOT NULL,\n\
                {pk_clause}\n\
            );"
        );

        if as_timescale_hypertable {
            sql.push_str(&format!(
                "\nSELECT create_hypertable('{table_name}', 'timestamp_millis', if_not_exists => TRUE);"
            ));
        }

        sql
    }

    /// Generates secondary index DDL statements for efficient time-series seeking and multi-node filtering.
    #[must_use]
    pub fn create_indexes_sql(table_name: &str, include_node_id: bool) -> Vec<String> {
        let mut indexes = Vec::new();
        if include_node_id {
            indexes.push(format!(
                "CREATE INDEX IF NOT EXISTS idx_{table_name}_node_timestamp ON {table_name} (node_id, timestamp_millis);"
            ));
            indexes.push(format!(
                "CREATE INDEX IF NOT EXISTS idx_{table_name}_node_seq ON {table_name} (node_id, sequence_number DESC);"
            ));
        } else {
            indexes.push(format!(
                "CREATE INDEX IF NOT EXISTS idx_{table_name}_timestamp ON {table_name} (timestamp_millis);"
            ));
            indexes.push(format!(
                "CREATE INDEX IF NOT EXISTS idx_{table_name}_seq ON {table_name} (sequence_number DESC);"
            ));
        }
        indexes
    }

    /// Generates a parameterized `INSERT INTO ... ON CONFLICT DO NOTHING` statement for idempotent writes.
    #[must_use]
    pub fn insert_sql(table_name: &str, include_node_id: bool) -> String {
        if include_node_id {
            format!(
                "INSERT INTO {table_name} (node_id, sequence_number, timestamp_millis, offset_bytes, byte_size, crc64, magic, payload) \
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8) \
                ON CONFLICT (node_id, sequence_number) DO NOTHING;"
            )
        } else {
            format!(
                "INSERT INTO {table_name} (sequence_number, timestamp_millis, offset_bytes, byte_size, crc64, magic, payload) \
                VALUES ($1, $2, $3, $4, $5, $6, $7) \
                ON CONFLICT (sequence_number) DO NOTHING;"
            )
        }
    }

    /// Generates a `COPY FROM STDIN` streaming template for bulk ingestion into PostgreSQL.
    #[must_use]
    pub fn copy_stdin_sql(table_name: &str, include_node_id: bool) -> String {
        if include_node_id {
            format!(
                "COPY {table_name} (node_id, sequence_number, timestamp_millis, offset_bytes, byte_size, crc64, magic, payload) \
                FROM STDIN WITH (FORMAT binary);"
            )
        } else {
            format!(
                "COPY {table_name} (sequence_number, timestamp_millis, offset_bytes, byte_size, crc64, magic, payload) \
                FROM STDIN WITH (FORMAT binary);"
            )
        }
    }
}
