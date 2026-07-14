use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use sqlx::{PgPool, QueryBuilder, Row};
use uuid::Uuid;

use crate::incomes_outputs::domain::{
    FinancialSummary, FlowDirection, FlowSubType, IncomeOutput, IncomeOutputError,
    IncomeOutputRepository, IncomeOutputStatus, ListFilters,
};
use crate::shared::types::{EntityId, Money, YYYYMM};

// ─── DB Row Types ───────────────────────────────────────────────────────────

#[derive(Debug, sqlx::FromRow)]
struct IncomeOutputRow {
    id: Uuid,
    version: i32,
    consorcio_id: Uuid,
    period_code: String,
    direction: String,
    sub_type: String,
    date: NaiveDate,
    amount_cents: i64,
    description: String,
    invoice_id: Option<Uuid>,
    recibo_id: Option<Uuid>,
    tags: serde_json::Value,
    status: String,
    hash: String,
    created_at: DateTime<Utc>,
    created_by: Uuid,
    tombstone: bool,
}

// ─── Money ↔ cents ─────────────────────────────────────────────────────────

fn cents_to_money(cents: i64) -> Money {
    Money::ars(Decimal::from(cents) / Decimal::from(100))
}

fn money_to_cents(money: &Money) -> i64 {
    let cents = (money.amount * Decimal::from(100)).round_dp(0);
    i64::try_from(cents).expect("Money amount should be convertible to i64 cents")
}

// ─── Enum Conversions ──────────────────────────────────────────────────────

fn direction_from_db(s: &str) -> FlowDirection {
    match s {
        "INCOME" => FlowDirection::Income,
        "OUTPUT" => FlowDirection::Output,
        other => panic!("invalid io_direction from DB: {other}"),
    }
}

fn direction_to_db(d: FlowDirection) -> &'static str {
    match d {
        FlowDirection::Income => "INCOME",
        FlowDirection::Output => "OUTPUT",
    }
}

fn sub_type_from_db(s: &str) -> FlowSubType {
    match s {
        "INCOME_RENT" => FlowSubType::IncomeRent,
        "INCOME_ON_DEMAND_SERVICE" => FlowSubType::IncomeOnDemandService,
        "INCOME_INSURANCE" => FlowSubType::IncomeInsurance,
        "INCOME_EXTRAORDINARY_CONTRIBUTION" => FlowSubType::IncomeExtraordinaryContribution,
        "INCOME_OTHER" => FlowSubType::IncomeOther,
        "OUTPUT_SALARY_TEMP" => FlowSubType::OutputSalaryTemp,
        "OUTPUT_INVESTMENT_TEMP" => FlowSubType::OutputInvestmentTemp,
        "OUTPUT_LEGAL_TEMP" => FlowSubType::OutputLegalTemp,
        "OUTPUT_OTHER" => FlowSubType::OutputOther,
        other => panic!("invalid io_subtype from DB: {other}"),
    }
}

fn sub_type_to_db(st: FlowSubType) -> &'static str {
    match st {
        FlowSubType::IncomeRent => "INCOME_RENT",
        FlowSubType::IncomeOnDemandService => "INCOME_ON_DEMAND_SERVICE",
        FlowSubType::IncomeInsurance => "INCOME_INSURANCE",
        FlowSubType::IncomeExtraordinaryContribution => "INCOME_EXTRAORDINARY_CONTRIBUTION",
        FlowSubType::IncomeOther => "INCOME_OTHER",
        FlowSubType::OutputSalaryTemp => "OUTPUT_SALARY_TEMP",
        FlowSubType::OutputInvestmentTemp => "OUTPUT_INVESTMENT_TEMP",
        FlowSubType::OutputLegalTemp => "OUTPUT_LEGAL_TEMP",
        FlowSubType::OutputOther => "OUTPUT_OTHER",
    }
}

fn status_from_db(s: &str) -> IncomeOutputStatus {
    match s {
        "ACTIVE" => IncomeOutputStatus::Active,
        "CANCELLED" => IncomeOutputStatus::Cancelled,
        other => panic!("invalid io_status from DB: {other}"),
    }
}

fn status_to_db(status: IncomeOutputStatus) -> &'static str {
    match status {
        IncomeOutputStatus::Active => "ACTIVE",
        IncomeOutputStatus::Cancelled => "CANCELLED",
    }
}

// ─── Tags JSON ─────────────────────────────────────────────────────────────

fn parse_tags(json: &serde_json::Value) -> Vec<String> {
    json.as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

fn tags_to_json(tags: &[String]) -> serde_json::Value {
    serde_json::to_value(tags).unwrap_or_default()
}

// ─── Row → Domain Conversions ──────────────────────────────────────────────

fn row_to_entry(row: &IncomeOutputRow) -> IncomeOutput {
    IncomeOutput {
        id: row.id,
        consorcio_id: row.consorcio_id,
        period_code: YYYYMM::new(row.period_code.clone())
            .expect("invalid period_code from DB"),
        direction: direction_from_db(&row.direction),
        sub_type: sub_type_from_db(&row.sub_type),
        date: row.date,
        amount: cents_to_money(row.amount_cents),
        description: row.description.clone(),
        invoice_id: row.invoice_id,
        recibo_id: row.recibo_id,
        tags: parse_tags(&row.tags),
        status: status_from_db(&row.status),
        hash: row.hash.clone(),
        version: row.version as u32,
        created_at: row.created_at,
        created_by: row.created_by,
        tombstone: row.tombstone,
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// PgIncomeOutputRepository
// ═══════════════════════════════════════════════════════════════════════════════

pub struct PgIncomeOutputRepository {
    pool: PgPool,
}

impl PgIncomeOutputRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    async fn insert_entry_row(&self, entry: &IncomeOutput) -> Result<(), IncomeOutputError> {
        sqlx::query(
            r#"INSERT INTO incomes_outputs (
                   id, version, consorcio_id, period_code, direction, sub_type,
                   date, amount_cents, description, invoice_id, recibo_id, tags,
                   status, hash, created_at, created_by, tombstone
               ) VALUES (
                   $1, $2, $3, $4, $5::io_direction, $6::io_subtype,
                   $7, $8, $9, $10, $11, $12,
                   $13::io_status, $14, $15, $16, $17
               )
               ON CONFLICT (id, version) DO NOTHING"#,
        )
        .bind(entry.id)
        .bind(entry.version as i32)
        .bind(entry.consorcio_id)
        .bind(entry.period_code.as_str())
        .bind(direction_to_db(entry.direction))
        .bind(sub_type_to_db(entry.sub_type))
        .bind(entry.date)
        .bind(money_to_cents(&entry.amount))
        .bind(&entry.description)
        .bind(entry.invoice_id)
        .bind(entry.recibo_id)
        .bind(tags_to_json(&entry.tags))
        .bind(status_to_db(entry.status))
        .bind(&entry.hash)
        .bind(entry.created_at)
        .bind(entry.created_by)
        .bind(entry.tombstone)
        .execute(&self.pool)
        .await
        .map_err(IncomeOutputError::Database)?;

        Ok(())
    }

    async fn period_totals(
        &self,
        consorcio_id: EntityId,
        period_code: &str,
    ) -> Result<(i64, i64), IncomeOutputError> {
        let row = sqlx::query(
            r#"SELECT
                   COALESCE(SUM(amount_cents) FILTER (WHERE direction = 'INCOME'), 0)::bigint,
                   COALESCE(SUM(amount_cents) FILTER (WHERE direction = 'OUTPUT'), 0)::bigint
               FROM (
                   SELECT DISTINCT ON (id) id, direction, amount_cents, status, tombstone
                   FROM incomes_outputs
                   WHERE consorcio_id = $1 AND period_code = $2
                   ORDER BY id, version DESC
               ) latest
               WHERE status = 'ACTIVE' AND tombstone = FALSE"#,
        )
        .bind(consorcio_id)
        .bind(period_code)
        .fetch_one(&self.pool)
        .await
        .map_err(IncomeOutputError::Database)?;

        let income_cents: i64 = row.get(0);
        let output_cents: i64 = row.get(1);
        Ok((income_cents, output_cents))
    }
}

#[async_trait]
impl IncomeOutputRepository for PgIncomeOutputRepository {
    async fn create(&self, entry: &IncomeOutput) -> Result<IncomeOutput, IncomeOutputError> {
        self.insert_entry_row(entry).await?;
        Ok(entry.clone())
    }

    async fn get(
        &self,
        consorcio_id: EntityId,
        entry_id: EntityId,
    ) -> Result<IncomeOutput, IncomeOutputError> {
        let row = sqlx::query_as::<_, IncomeOutputRow>(
            r#"SELECT id, version, consorcio_id, period_code, direction, sub_type,
                      date, amount_cents, description, invoice_id, recibo_id, tags,
                      status, hash, created_at, created_by, tombstone
               FROM incomes_outputs
               WHERE consorcio_id = $1 AND id = $2
               ORDER BY version DESC
               LIMIT 1"#,
        )
        .bind(consorcio_id)
        .bind(entry_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(IncomeOutputError::Database)?;

        row.as_ref()
            .map(row_to_entry)
            .ok_or(IncomeOutputError::EntryNotFound)
    }

    async fn get_versions(
        &self,
        consorcio_id: EntityId,
        entry_id: EntityId,
    ) -> Result<Vec<IncomeOutput>, IncomeOutputError> {
        let rows = sqlx::query_as::<_, IncomeOutputRow>(
            r#"SELECT id, version, consorcio_id, period_code, direction, sub_type,
                      date, amount_cents, description, invoice_id, recibo_id, tags,
                      status, hash, created_at, created_by, tombstone
               FROM incomes_outputs
               WHERE consorcio_id = $1 AND id = $2
               ORDER BY version ASC"#,
        )
        .bind(consorcio_id)
        .bind(entry_id)
        .fetch_all(&self.pool)
        .await
        .map_err(IncomeOutputError::Database)?;

        if rows.is_empty() {
            return Err(IncomeOutputError::EntryNotFound);
        }

        Ok(rows.iter().map(row_to_entry).collect())
    }

    async fn list(
        &self,
        consorcio_id: EntityId,
        filters: &ListFilters,
    ) -> Result<Vec<IncomeOutput>, IncomeOutputError> {
        let mut builder = QueryBuilder::new(
            "SELECT id, version, consorcio_id, period_code, direction, sub_type, \
             date, amount_cents, description, invoice_id, recibo_id, tags, \
             status, hash, created_at, created_by, tombstone \
             FROM ( \
                 SELECT DISTINCT ON (id) id, version, consorcio_id, period_code, direction, \
                        sub_type, date, amount_cents, description, invoice_id, recibo_id, tags, \
                        status, hash, created_at, created_by, tombstone \
                 FROM incomes_outputs WHERE consorcio_id = ",
        );
        builder.push_bind(consorcio_id);
        builder.push(" ORDER BY id, version DESC) latest WHERE 1=1");

        if !filters.include_tombstones {
            builder.push(" AND tombstone = FALSE");
        }

        if let Some(direction) = filters.direction {
            builder.push(" AND direction = ");
            builder.push_bind(direction_to_db(direction));
            builder.push("::io_direction");
        }

        if let Some(sub_type) = filters.sub_type {
            builder.push(" AND sub_type = ");
            builder.push_bind(sub_type_to_db(sub_type));
            builder.push("::io_subtype");
        }

        if let Some(ref period) = filters.period {
            builder.push(" AND period_code = ");
            builder.push_bind(period.as_str());
        }

        if let Some(ref periods) = filters.periods {
            let codes: Vec<&str> = periods.iter().map(|p| p.as_str()).collect();
            builder.push(" AND period_code = ANY(");
            builder.push_bind(codes);
            builder.push(")");
        }

        if let Some(date_from) = filters.date_from {
            builder.push(" AND date >= ");
            builder.push_bind(date_from);
        }

        if let Some(date_to) = filters.date_to {
            builder.push(" AND date <= ");
            builder.push_bind(date_to);
        }

        if let Some(status) = filters.status {
            builder.push(" AND status = ");
            builder.push_bind(status_to_db(status));
            builder.push("::io_status");
        }

        if let Some(ref tags) = filters.tags {
            builder.push(" AND tags ?| ");
            builder.push_bind(tags.clone());
        }

        builder.push(" ORDER BY date DESC, id");

        let rows = builder
            .build_query_as::<IncomeOutputRow>()
            .fetch_all(&self.pool)
            .await
            .map_err(IncomeOutputError::Database)?;

        Ok(rows.iter().map(row_to_entry).collect())
    }

    async fn update_version(
        &self,
        _previous: &IncomeOutput,
        new_version: &IncomeOutput,
    ) -> Result<IncomeOutput, IncomeOutputError> {
        self.insert_entry_row(new_version).await?;
        Ok(new_version.clone())
    }

    async fn get_financial_summary(
        &self,
        consorcio_id: EntityId,
        period_code: &YYYYMM,
    ) -> Result<FinancialSummary, IncomeOutputError> {
        let (income_cents, output_cents) =
            self.period_totals(consorcio_id, period_code.as_str()).await?;

        Ok(FinancialSummary {
            total_income: cents_to_money(income_cents),
            total_output: cents_to_money(output_cents),
            net_flow: cents_to_money(income_cents - output_cents),
            opening_balance: None,
            closing_balance: None,
        })
    }

    async fn get_cross_period_summary(
        &self,
        consorcio_id: EntityId,
        start_period: &YYYYMM,
        end_period: &YYYYMM,
    ) -> Result<HashMap<String, FinancialSummary>, IncomeOutputError> {
        let mut summaries = HashMap::new();
        let mut running_balance_cents: i64 = 0;
        let mut current = start_period.clone();

        loop {
            let (income_cents, output_cents) =
                self.period_totals(consorcio_id, current.as_str()).await?;
            let net_cents = income_cents - output_cents;
            let opening_cents = running_balance_cents;
            let closing_cents = opening_cents + net_cents;

            summaries.insert(
                current.as_str().to_string(),
                FinancialSummary {
                    total_income: cents_to_money(income_cents),
                    total_output: cents_to_money(output_cents),
                    net_flow: cents_to_money(net_cents),
                    opening_balance: Some(cents_to_money(opening_cents)),
                    closing_balance: Some(cents_to_money(closing_cents)),
                },
            );

            running_balance_cents = closing_cents;

            if current.as_str() >= end_period.as_str() {
                break;
            }
            current = current
                .next()
                .map_err(|e| IncomeOutputError::Database(sqlx::Error::Protocol(e.to_string())))?;
        }

        Ok(summaries)
    }
}

// ─── Unit Tests ────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    // ─── Money / cents roundtrip ──────────────────────────────────

    #[test]
    fn cents_to_money_positive() {
        let money = cents_to_money(15300_i64);
        assert_eq!(money.amount, dec!(153.00));
        assert_eq!(money.currency, "ARS");
    }

    #[test]
    fn cents_to_money_zero() {
        let money = cents_to_money(0);
        assert_eq!(money.amount, Decimal::ZERO);
    }

    #[test]
    fn cents_to_money_negative() {
        let money = cents_to_money(-500000);
        assert_eq!(money.amount, dec!(-5000.00));
        assert!(money.is_negative());
    }

    #[test]
    fn money_to_cents_whole() {
        let money = Money::ars(dec!(15000));
        assert_eq!(money_to_cents(&money), 1_500_000);
    }

    #[test]
    fn money_to_cents_fractional() {
        let money = Money::ars(dec!(15300.50));
        assert_eq!(money_to_cents(&money), 1_530_050);
    }

    #[test]
    fn money_cents_roundtrip() {
        let original = Money::ars(dec!(9999.99));
        let cents = money_to_cents(&original);
        let roundtripped = cents_to_money(cents);
        assert_eq!(original.amount, roundtripped.amount);
    }

    // ─── Enum roundtrip tests ─────────────────────────────────────

    #[test]
    fn direction_roundtrip() {
        let all = [FlowDirection::Income, FlowDirection::Output];
        for d in all {
            let db_val = direction_to_db(d);
            let parsed = direction_from_db(db_val);
            assert_eq!(parsed, d, "roundtrip failed for {:?}", d);
        }
    }

    #[test]
    #[should_panic(expected = "invalid io_direction from DB")]
    fn direction_from_db_invalid_panics() {
        direction_from_db("SIDEWAYS");
    }

    #[test]
    fn sub_type_roundtrip() {
        let all = [
            FlowSubType::IncomeRent,
            FlowSubType::IncomeOnDemandService,
            FlowSubType::IncomeInsurance,
            FlowSubType::IncomeExtraordinaryContribution,
            FlowSubType::IncomeOther,
            FlowSubType::OutputSalaryTemp,
            FlowSubType::OutputInvestmentTemp,
            FlowSubType::OutputLegalTemp,
            FlowSubType::OutputOther,
        ];
        for st in all {
            let db_val = sub_type_to_db(st);
            let parsed = sub_type_from_db(db_val);
            assert_eq!(parsed, st, "roundtrip failed for {:?}", st);
        }
    }

    #[test]
    #[should_panic(expected = "invalid io_subtype from DB")]
    fn sub_type_from_db_invalid_panics() {
        sub_type_from_db("INCOME_LOTTERY");
    }

    #[test]
    fn status_roundtrip() {
        assert_eq!(
            status_from_db(status_to_db(IncomeOutputStatus::Active)),
            IncomeOutputStatus::Active
        );
        assert_eq!(
            status_from_db(status_to_db(IncomeOutputStatus::Cancelled)),
            IncomeOutputStatus::Cancelled
        );
    }

    #[test]
    #[should_panic(expected = "invalid io_status from DB")]
    fn status_from_db_invalid_panics() {
        status_from_db("PENDING");
    }

    // ─── Tags JSON roundtrip ──────────────────────────────────────

    #[test]
    fn tags_json_roundtrip() {
        let tags = vec![
            "MIGRATE_TO_SALARY_MODULE".to_string(),
            "custom-tag".to_string(),
        ];
        let json = tags_to_json(&tags);
        let parsed = parse_tags(&json);
        assert_eq!(parsed, tags);
    }

    #[test]
    fn tags_empty() {
        let json = tags_to_json(&[]);
        let parsed = parse_tags(&json);
        assert!(parsed.is_empty());
    }

    #[test]
    fn parse_tags_non_array_returns_empty() {
        let json = serde_json::json!({"not": "an array"});
        let parsed = parse_tags(&json);
        assert!(parsed.is_empty());
    }

    // ─── Row → Domain conversions ─────────────────────────────────

    fn make_row(direction: &str, sub_type: &str, status: &str) -> IncomeOutputRow {
        IncomeOutputRow {
            id: Uuid::now_v7(),
            version: 1,
            consorcio_id: Uuid::now_v7(),
            period_code: "202603".to_string(),
            direction: direction.to_string(),
            sub_type: sub_type.to_string(),
            date: NaiveDate::from_ymd_opt(2026, 3, 15).unwrap(),
            amount_cents: 1_500_000,
            description: "Alquiler SUM marzo".to_string(),
            invoice_id: None,
            recibo_id: None,
            tags: serde_json::json!(["MIGRATE_TO_SALARY_MODULE"]),
            status: status.to_string(),
            hash: "a".repeat(64),
            created_at: Utc::now(),
            created_by: Uuid::now_v7(),
            tombstone: false,
        }
    }

    #[test]
    fn row_to_entry_maps_all_fields() {
        let row = make_row("INCOME", "INCOME_RENT", "ACTIVE");
        let entry = row_to_entry(&row);
        assert_eq!(entry.id, row.id);
        assert_eq!(entry.consorcio_id, row.consorcio_id);
        assert_eq!(entry.period_code.as_str(), "202603");
        assert_eq!(entry.direction, FlowDirection::Income);
        assert_eq!(entry.sub_type, FlowSubType::IncomeRent);
        assert_eq!(entry.date, NaiveDate::from_ymd_opt(2026, 3, 15).unwrap());
        assert_eq!(entry.amount.amount, dec!(15000.00));
        assert_eq!(entry.description, "Alquiler SUM marzo");
        assert_eq!(entry.tags, vec!["MIGRATE_TO_SALARY_MODULE".to_string()]);
        assert_eq!(entry.status, IncomeOutputStatus::Active);
        assert_eq!(entry.version, 1);
        assert!(!entry.tombstone);
    }

    #[test]
    fn row_to_entry_cancelled_output() {
        let row = make_row("OUTPUT", "OUTPUT_SALARY_TEMP", "CANCELLED");
        let entry = row_to_entry(&row);
        assert_eq!(entry.direction, FlowDirection::Output);
        assert_eq!(entry.sub_type, FlowSubType::OutputSalaryTemp);
        assert_eq!(entry.status, IncomeOutputStatus::Cancelled);
    }
}
