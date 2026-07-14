use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::debt::domain::{
    CertStatus, CertificadoDeuda, CertificadoDeudaRepository, CompensatoryInterest,
    CompensatoryInterestRepository, DebtError, DistributionType, ExpenseAllocation,
    InterestTable, InterestTableRepository, Liquidacion, LiquidacionRepository,
    LiquidacionStatus, PeriodBreakdownItem,
};
use crate::shared::types::{EntityId, Money, Percentage, YYYYMM};

// ─── DB Row Types ───────────────────────────────────────────────────────────

#[derive(Debug, sqlx::FromRow)]
#[allow(dead_code)]
struct LiquidacionRow {
    id: Uuid,
    version: i32,
    consorcio_id: Uuid,
    period_code: String,
    unit_id: Uuid,
    previous_balance_cents: i64,
    total_unit_expenses_cents: i64,
    compensatory_interest_cents: i64,
    punitive_interest_cents: i64,
    round_off_cents: i64,
    total_debt_cents: i64,
    payments_applied_cents: i64,
    current_balance_cents: i64,
    liquidacion_number: String,
    qr_code: String,
    status: String,
    hash: String,
    generated_at: DateTime<Utc>,
    issued_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    tombstone: bool,
}

#[derive(Debug, sqlx::FromRow)]
struct ExpenseAllocationRow {
    id: Uuid,
    liquidacion_id: Uuid,
    expense_id: Uuid,
    expense_group: String,
    description: String,
    total_cost_cents: i64,
    distribution_type: String,
    unit_percentage_applied: Decimal,
    unit_share_cents: i64,
}

#[derive(Debug, sqlx::FromRow)]
struct InterestTableRow {
    id: Uuid,
    consorcio_id: Uuid,
    period_code: String,
    annual_percentage: Decimal,
    created_at: DateTime<Utc>,
    created_by: Uuid,
}

#[derive(Debug, sqlx::FromRow)]
struct CompensatoryInterestRow {
    id: Uuid,
    consorcio_id: Uuid,
    period_code: String,
    unit_id: Uuid,
    percentage: Decimal,
    description: String,
    comments: Option<String>,
    created_at: DateTime<Utc>,
    created_by: Uuid,
}

#[derive(Debug, sqlx::FromRow)]
#[allow(dead_code)]
struct CertificadoDeudaRow {
    id: Uuid,
    consorcio_id: Uuid,
    unit_id: Uuid,
    total_debt_cents: i64,
    period_breakdown: serde_json::Value,
    issue_date: NaiveDate,
    expires_at: NaiveDate,
    administrator_signature: String,
    consejo_approval: Option<String>,
    status: String,
    is_executive_title: bool,
    consejo_required: bool,
    source_liquidacion_hashes: serde_json::Value,
    hash: String,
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

fn liquidacion_status_from_db(s: &str) -> LiquidacionStatus {
    match s {
        "DRAFT" => LiquidacionStatus::Draft,
        "ISSUED" => LiquidacionStatus::Issued,
        "SETTLED" => LiquidacionStatus::Settled,
        "CANCELLED" => LiquidacionStatus::Cancelled,
        other => panic!("invalid liquidacion_status from DB: {other}"),
    }
}

fn liquidacion_status_to_db(s: LiquidacionStatus) -> &'static str {
    match s {
        LiquidacionStatus::Draft => "DRAFT",
        LiquidacionStatus::Issued => "ISSUED",
        LiquidacionStatus::Settled => "SETTLED",
        LiquidacionStatus::Cancelled => "CANCELLED",
    }
}

fn distribution_type_from_db(s: &str) -> DistributionType {
    match s {
        "PERCENTAGE" => DistributionType::Percentage,
        "EQUAL" => DistributionType::Equal,
        "INDIVIDUAL" => DistributionType::Individual,
        other => panic!("invalid distribution_type from DB: {other}"),
    }
}

fn distribution_type_to_db(dt: DistributionType) -> &'static str {
    match dt {
        DistributionType::Percentage => "PERCENTAGE",
        DistributionType::Equal => "EQUAL",
        DistributionType::Individual => "INDIVIDUAL",
    }
}

fn cert_status_from_db(s: &str) -> CertStatus {
    match s {
        "VIGENTE" => CertStatus::Vigente,
        "VENCIDO" => CertStatus::Vencido,
        "EJECUTADO" => CertStatus::Ejecutado,
        other => panic!("invalid cert_status from DB: {other}"),
    }
}

fn cert_status_to_db(s: CertStatus) -> &'static str {
    match s {
        CertStatus::Vigente => "VIGENTE",
        CertStatus::Vencido => "VENCIDO",
        CertStatus::Ejecutado => "EJECUTADO",
    }
}

// ─── Row → Domain Conversions ──────────────────────────────────────────────

fn row_to_liquidacion(row: &LiquidacionRow, breakdown: Vec<ExpenseAllocation>) -> Liquidacion {
    Liquidacion {
        id: row.id,
        consorcio_id: row.consorcio_id,
        period_code: YYYYMM::new(row.period_code.clone())
            .expect("invalid period_code from DB"),
        unit_id: row.unit_id,
        previous_balance: cents_to_money(row.previous_balance_cents),
        expenses_breakdown: breakdown,
        total_unit_expenses: cents_to_money(row.total_unit_expenses_cents),
        compensatory_interest: cents_to_money(row.compensatory_interest_cents),
        punitive_interest: cents_to_money(row.punitive_interest_cents),
        round_off: cents_to_money(row.round_off_cents),
        total_debt: cents_to_money(row.total_debt_cents),
        payments_applied: cents_to_money(row.payments_applied_cents),
        current_balance: cents_to_money(row.current_balance_cents),
        liquidacion_number: row.liquidacion_number.clone(),
        qr_code: row.qr_code.clone(),
        status: liquidacion_status_from_db(&row.status),
        hash: row.hash.clone(),
        version: row.version as u32,
        generated_at: row.generated_at,
        issued_at: row.issued_at,
        created_at: row.created_at,
        tombstone: row.tombstone,
    }
}

fn row_to_expense_allocation(row: &ExpenseAllocationRow) -> ExpenseAllocation {
    ExpenseAllocation {
        expense_id: row.expense_id,
        expense_group: row.expense_group.clone(),
        description: row.description.clone(),
        total_cost: cents_to_money(row.total_cost_cents),
        distribution_type: distribution_type_from_db(&row.distribution_type),
        unit_percentage_applied: Percentage::new(row.unit_percentage_applied)
            .expect("invalid unit_percentage_applied from DB"),
        unit_share: cents_to_money(row.unit_share_cents),
    }
}

fn row_to_interest_table(row: &InterestTableRow) -> InterestTable {
    InterestTable {
        id: row.id,
        consorcio_id: row.consorcio_id,
        period_code: YYYYMM::new(row.period_code.clone())
            .expect("invalid period_code from DB"),
        annual_percentage: Percentage::new(row.annual_percentage)
            .expect("invalid annual_percentage from DB"),
        created_at: row.created_at,
        created_by: row.created_by,
    }
}

fn row_to_compensatory_interest(row: &CompensatoryInterestRow) -> CompensatoryInterest {
    CompensatoryInterest {
        id: row.id,
        consorcio_id: row.consorcio_id,
        period_code: YYYYMM::new(row.period_code.clone())
            .expect("invalid period_code from DB"),
        unit_id: row.unit_id,
        percentage: Percentage::new(row.percentage)
            .expect("invalid percentage from DB"),
        description: row.description.clone(),
        comments: row.comments.clone(),
        created_at: row.created_at,
        created_by: row.created_by,
    }
}

fn parse_period_breakdown(json: &serde_json::Value) -> Vec<PeriodBreakdownItem> {
    json.as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|v| {
            let period_code = v.get("period_code")?.as_str()?;
            let amount_cents = v.get("amount_cents")?.as_i64()?;
            Some(PeriodBreakdownItem {
                period_code: YYYYMM::new(period_code.to_string()).ok()?,
                amount: cents_to_money(amount_cents),
            })
        })
        .collect()
}

fn period_breakdown_to_json(items: &[PeriodBreakdownItem]) -> serde_json::Value {
    let arr: Vec<serde_json::Value> = items
        .iter()
        .map(|item| {
            serde_json::json!({
                "period_code": item.period_code.as_str(),
                "amount_cents": money_to_cents(&item.amount),
            })
        })
        .collect();
    serde_json::Value::Array(arr)
}

fn parse_string_array(json: &serde_json::Value) -> Vec<String> {
    json.as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|v| v.as_str().map(String::from))
        .collect()
}

fn string_array_to_json(strings: &[String]) -> serde_json::Value {
    serde_json::Value::Array(strings.iter().map(|s| serde_json::Value::String(s.clone())).collect())
}

fn row_to_certificado(row: &CertificadoDeudaRow) -> CertificadoDeuda {
    CertificadoDeuda {
        id: row.id,
        consorcio_id: row.consorcio_id,
        unit_id: row.unit_id,
        total_debt: cents_to_money(row.total_debt_cents),
        period_breakdown: parse_period_breakdown(&row.period_breakdown),
        issue_date: row.issue_date,
        expires_at: row.expires_at,
        administrator_signature: row.administrator_signature.clone(),
        consejo_approval: row.consejo_approval.clone(),
        status: cert_status_from_db(&row.status),
        is_executive_title: row.is_executive_title,
        consejo_required: row.consejo_required,
        source_liquidacion_hashes: parse_string_array(&row.source_liquidacion_hashes),
        hash: row.hash.clone(),
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// PgLiquidacionRepository
// ═══════════════════════════════════════════════════════════════════════════════

pub struct PgLiquidacionRepository {
    pool: PgPool,
}

impl PgLiquidacionRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    async fn fetch_allocations(
        &self,
        liquidacion_id: Uuid,
    ) -> Result<Vec<ExpenseAllocation>, DebtError> {
        let rows = sqlx::query_as::<_, ExpenseAllocationRow>(
            r#"SELECT id, liquidacion_id, expense_id, expense_group, description,
                       total_cost_cents, distribution_type, unit_percentage_applied,
                       unit_share_cents
               FROM expense_allocations
               WHERE liquidacion_id = $1
               ORDER BY created_at"#,
        )
        .bind(liquidacion_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| DebtError::Database(e.to_string()))?;

        Ok(rows.iter().map(row_to_expense_allocation).collect())
    }

    async fn delete_allocations(&self, liquidacion_id: Uuid) -> Result<(), DebtError> {
        sqlx::query("DELETE FROM expense_allocations WHERE liquidacion_id = $1")
            .bind(liquidacion_id)
            .execute(&self.pool)
            .await
            .map_err(|e| DebtError::Database(e.to_string()))?;
        Ok(())
    }

    async fn insert_allocations(
        &self,
        liquidacion_id: Uuid,
        allocations: &[ExpenseAllocation],
    ) -> Result<(), DebtError> {
        for alloc in allocations {
            sqlx::query(
                r#"INSERT INTO expense_allocations (
                       id, liquidacion_id, expense_id, expense_group, description,
                       total_cost_cents, distribution_type, unit_percentage_applied,
                       unit_share_cents
                   ) VALUES (
                       $1, $2, $3, $4, $5, $6, $7::distribution_type, $8, $9
                   )
                   ON CONFLICT (id) DO NOTHING"#,
            )
            .bind(Uuid::now_v7())
            .bind(liquidacion_id)
            .bind(alloc.expense_id)
            .bind(&alloc.expense_group)
            .bind(&alloc.description)
            .bind(money_to_cents(&alloc.total_cost))
            .bind(distribution_type_to_db(alloc.distribution_type))
            .bind(alloc.unit_percentage_applied.value())
            .bind(money_to_cents(&alloc.unit_share))
            .execute(&self.pool)
            .await
            .map_err(|e| DebtError::Database(e.to_string()))?;
        }
        Ok(())
    }
}

#[async_trait]
impl LiquidacionRepository for PgLiquidacionRepository {
    async fn find_by_id(&self, id: EntityId) -> Result<Option<Liquidacion>, DebtError> {
        let row = sqlx::query_as::<_, LiquidacionRow>(
            r#"SELECT id, version, consorcio_id, period_code, unit_id,
                       previous_balance_cents, total_unit_expenses_cents,
                       compensatory_interest_cents, punitive_interest_cents,
                       round_off_cents, total_debt_cents, payments_applied_cents,
                       current_balance_cents, liquidacion_number, qr_code, status, hash,
                       generated_at, issued_at, created_at, tombstone
               FROM liquidaciones
               WHERE id = $1
               ORDER BY version DESC
               LIMIT 1"#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| DebtError::Database(e.to_string()))?;

        match row {
            Some(r) => {
                let breakdown = self.fetch_allocations(r.id).await?;
                Ok(Some(row_to_liquidacion(&r, breakdown)))
            }
            None => Ok(None),
        }
    }

    async fn find_by_consorcio(
        &self,
        consorcio_id: EntityId,
        period_code: Option<&YYYYMM>,
        unit_id: Option<EntityId>,
        status: Option<LiquidacionStatus>,
    ) -> Result<Vec<Liquidacion>, DebtError> {
        let mut sql = String::from(
            r#"SELECT DISTINCT ON (id)
                   id, version, consorcio_id, period_code, unit_id,
                   previous_balance_cents, total_unit_expenses_cents,
                   compensatory_interest_cents, punitive_interest_cents,
                   round_off_cents, total_debt_cents, payments_applied_cents,
                   current_balance_cents, liquidacion_number, qr_code, status, hash,
                   generated_at, issued_at, created_at, tombstone
               FROM liquidaciones
               WHERE consorcio_id = $1
                 AND tombstone = FALSE"#,
        );

        // We'll use parameter numbering manually: start at $1
        // consorcio_id = $1, then increment for each optional filter

        let mut param_idx: u32 = 2;
        let mut params: Vec<String> = Vec::new();

        if period_code.is_some() {
            params.push(format!(" AND period_code = ${param_idx}",));
            param_idx += 1;
        }
        if unit_id.is_some() {
            params.push(format!(" AND unit_id = ${param_idx}"));
            param_idx += 1;
        }
        if status.is_some() {
            params.push(format!(" AND status = ${param_idx}::liquidacion_status"));
            param_idx += 1;
        }

        for p in &params {
            sql.push_str(p);
        }

        sql.push_str(" ORDER BY id, version DESC");

        let mut query = sqlx::query_as::<_, LiquidacionRow>(&sql).bind(consorcio_id);

        if let Some(ref pc) = period_code {
            query = query.bind(pc.as_str());
        }
        if let Some(ref uid) = unit_id {
            query = query.bind(uid);
        }
        if let Some(ref s) = status {
            query = query.bind(liquidacion_status_to_db(*s));
        }

        let rows = query
            .fetch_all(&self.pool)
            .await
            .map_err(|e| DebtError::Database(e.to_string()))?;

        let mut results = Vec::with_capacity(rows.len());
        for row in &rows {
            let breakdown = self.fetch_allocations(row.id).await?;
            results.push(row_to_liquidacion(row, breakdown));
        }
        Ok(results)
    }

    async fn find_previous_balance(
        &self,
        consorcio_id: EntityId,
        unit_id: EntityId,
        before_period: &YYYYMM,
    ) -> Result<Option<Money>, DebtError> {
        let row = sqlx::query(
            r#"SELECT current_balance_cents
               FROM (
                   SELECT DISTINCT ON (id) current_balance_cents, period_code
                   FROM liquidaciones
                   WHERE consorcio_id = $1
                     AND unit_id = $2
                     AND status = 'ISSUED'::liquidacion_status
                     AND period_code < $3
                     AND tombstone = FALSE
                   ORDER BY id, version DESC
               ) latest_versions
               ORDER BY period_code DESC
               LIMIT 1"#,
        )
        .bind(consorcio_id)
        .bind(unit_id)
        .bind(before_period.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| DebtError::Database(e.to_string()))?;

        match row {
            Some(r) => {
                let cents: i64 = r.get(0);
                Ok(Some(cents_to_money(cents)))
            }
            None => Ok(None),
        }
    }

    async fn find_by_period_and_unit(
        &self,
        consorcio_id: EntityId,
        period_code: &YYYYMM,
        unit_id: EntityId,
    ) -> Result<Option<Liquidacion>, DebtError> {
        let row = sqlx::query_as::<_, LiquidacionRow>(
            r#"SELECT id, version, consorcio_id, period_code, unit_id,
                       previous_balance_cents, total_unit_expenses_cents,
                       compensatory_interest_cents, punitive_interest_cents,
                       round_off_cents, total_debt_cents, payments_applied_cents,
                       current_balance_cents, liquidacion_number, qr_code, status, hash,
                       generated_at, issued_at, created_at, tombstone
               FROM liquidaciones
               WHERE consorcio_id = $1
                 AND period_code = $2
                 AND unit_id = $3
                 AND tombstone = FALSE
               ORDER BY version DESC
               LIMIT 1"#,
        )
        .bind(consorcio_id)
        .bind(period_code.as_str())
        .bind(unit_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| DebtError::Database(e.to_string()))?;

        match row {
            Some(r) => {
                let breakdown = self.fetch_allocations(r.id).await?;
                Ok(Some(row_to_liquidacion(&r, breakdown)))
            }
            None => Ok(None),
        }
    }

    async fn find_by_period(
        &self,
        consorcio_id: EntityId,
        period_code: &YYYYMM,
    ) -> Result<Vec<Liquidacion>, DebtError> {
        let rows = sqlx::query_as::<_, LiquidacionRow>(
            r#"SELECT DISTINCT ON (id)
                   id, version, consorcio_id, period_code, unit_id,
                   previous_balance_cents, total_unit_expenses_cents,
                   compensatory_interest_cents, punitive_interest_cents,
                   round_off_cents, total_debt_cents, payments_applied_cents,
                   current_balance_cents, liquidacion_number, qr_code, status, hash,
                   generated_at, issued_at, created_at, tombstone
               FROM liquidaciones
               WHERE consorcio_id = $1
                 AND period_code = $2
                 AND tombstone = FALSE
               ORDER BY id, version DESC"#,
        )
        .bind(consorcio_id)
        .bind(period_code.as_str())
        .fetch_all(&self.pool)
        .await
        .map_err(|e| DebtError::Database(e.to_string()))?;

        let mut results = Vec::with_capacity(rows.len());
        for row in &rows {
            let breakdown = self.fetch_allocations(row.id).await?;
            results.push(row_to_liquidacion(row, breakdown));
        }
        Ok(results)
    }

    async fn save(&self, liquidacion: &Liquidacion) -> Result<Liquidacion, DebtError> {
        sqlx::query(
            r#"INSERT INTO liquidaciones (
                   id, version, consorcio_id, period_code, unit_id,
                   previous_balance_cents, total_unit_expenses_cents,
                   compensatory_interest_cents, punitive_interest_cents,
                   round_off_cents, total_debt_cents, payments_applied_cents,
                   current_balance_cents, liquidacion_number, qr_code, status, hash,
                   generated_at, issued_at, created_at, tombstone
               ) VALUES (
                   $1, $2, $3, $4, $5,
                   $6, $7,
                   $8, $9,
                   $10, $11, $12,
                   $13, $14, $15, $16::liquidacion_status, $17,
                   $18, $19, $20, $21
               )
               ON CONFLICT (id, version) DO NOTHING"#,
        )
        .bind(liquidacion.id)
        .bind(liquidacion.version as i32)
        .bind(liquidacion.consorcio_id)
        .bind(liquidacion.period_code.as_str())
        .bind(liquidacion.unit_id)
        .bind(money_to_cents(&liquidacion.previous_balance))
        .bind(money_to_cents(&liquidacion.total_unit_expenses))
        .bind(money_to_cents(&liquidacion.compensatory_interest))
        .bind(money_to_cents(&liquidacion.punitive_interest))
        .bind(money_to_cents(&liquidacion.round_off))
        .bind(money_to_cents(&liquidacion.total_debt))
        .bind(money_to_cents(&liquidacion.payments_applied))
        .bind(money_to_cents(&liquidacion.current_balance))
        .bind(&liquidacion.liquidacion_number)
        .bind(&liquidacion.qr_code)
        .bind(liquidacion_status_to_db(liquidacion.status))
        .bind(&liquidacion.hash)
        .bind(liquidacion.generated_at)
        .bind(liquidacion.issued_at)
        .bind(liquidacion.created_at)
        .bind(liquidacion.tombstone)
        .execute(&self.pool)
        .await
        .map_err(|e| DebtError::Database(e.to_string()))?;

        self.delete_allocations(liquidacion.id).await?;
        self.insert_allocations(liquidacion.id, &liquidacion.expenses_breakdown)
            .await?;

        Ok(liquidacion.clone())
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// PgInterestTableRepository
// ═══════════════════════════════════════════════════════════════════════════════

pub struct PgInterestTableRepository {
    pool: PgPool,
}

impl PgInterestTableRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl InterestTableRepository for PgInterestTableRepository {
    async fn find_by_id(&self, id: EntityId) -> Result<Option<InterestTable>, DebtError> {
        let row = sqlx::query_as::<_, InterestTableRow>(
            r#"SELECT id, consorcio_id, period_code, annual_percentage, created_at, created_by
               FROM interest_tables
               WHERE id = $1"#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| DebtError::Database(e.to_string()))?;

        Ok(row.as_ref().map(row_to_interest_table))
    }

    async fn find_by_consorcio_and_period(
        &self,
        consorcio_id: EntityId,
        period_code: &YYYYMM,
    ) -> Result<Option<InterestTable>, DebtError> {
        let row = sqlx::query_as::<_, InterestTableRow>(
            r#"SELECT id, consorcio_id, period_code, annual_percentage, created_at, created_by
               FROM interest_tables
               WHERE consorcio_id = $1 AND period_code = $2"#,
        )
        .bind(consorcio_id)
        .bind(period_code.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| DebtError::Database(e.to_string()))?;

        Ok(row.as_ref().map(row_to_interest_table))
    }

    async fn find_effective_rate(
        &self,
        consorcio_id: EntityId,
        period_code: &YYYYMM,
    ) -> Result<Option<InterestTable>, DebtError> {
        let row = sqlx::query_as::<_, InterestTableRow>(
            r#"SELECT id, consorcio_id, period_code, annual_percentage, created_at, created_by
               FROM interest_tables
               WHERE consorcio_id = $1
                 AND period_code <= $2
               ORDER BY period_code DESC
               LIMIT 1"#,
        )
        .bind(consorcio_id)
        .bind(period_code.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| DebtError::Database(e.to_string()))?;

        Ok(row.as_ref().map(row_to_interest_table))
    }

    async fn list_by_consorcio(
        &self,
        consorcio_id: EntityId,
    ) -> Result<Vec<InterestTable>, DebtError> {
        let rows = sqlx::query_as::<_, InterestTableRow>(
            r#"SELECT id, consorcio_id, period_code, annual_percentage, created_at, created_by
               FROM interest_tables
               WHERE consorcio_id = $1
               ORDER BY period_code DESC"#,
        )
        .bind(consorcio_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| DebtError::Database(e.to_string()))?;

        Ok(rows.iter().map(row_to_interest_table).collect())
    }

    async fn save(&self, table: &InterestTable) -> Result<InterestTable, DebtError> {
        sqlx::query(
            r#"INSERT INTO interest_tables (
                   id, consorcio_id, period_code, annual_percentage, created_at, created_by
               ) VALUES (
                   $1, $2, $3, $4, $5, $6
               )
               ON CONFLICT (consorcio_id, period_code) DO UPDATE SET
                   annual_percentage = EXCLUDED.annual_percentage,
                   created_by = EXCLUDED.created_by,
                   created_at = EXCLUDED.created_at"#,
        )
        .bind(table.id)
        .bind(table.consorcio_id)
        .bind(table.period_code.as_str())
        .bind(table.annual_percentage.value())
        .bind(table.created_at)
        .bind(table.created_by)
        .execute(&self.pool)
        .await
        .map_err(|e| DebtError::Database(e.to_string()))?;

        Ok(table.clone())
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// PgCompensatoryInterestRepository
// ═══════════════════════════════════════════════════════════════════════════════

pub struct PgCompensatoryInterestRepository {
    pool: PgPool,
}

impl PgCompensatoryInterestRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl CompensatoryInterestRepository for PgCompensatoryInterestRepository {
    async fn find_by_id(&self, id: EntityId) -> Result<Option<CompensatoryInterest>, DebtError> {
        let row = sqlx::query_as::<_, CompensatoryInterestRow>(
            r#"SELECT id, consorcio_id, period_code, unit_id, percentage,
                       description, comments, created_at, created_by
               FROM compensatory_interests
               WHERE id = $1"#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| DebtError::Database(e.to_string()))?;

        Ok(row.as_ref().map(row_to_compensatory_interest))
    }

    async fn find_by_unit_and_period(
        &self,
        consorcio_id: EntityId,
        unit_id: EntityId,
        period_code: &YYYYMM,
    ) -> Result<Option<CompensatoryInterest>, DebtError> {
        let row = sqlx::query_as::<_, CompensatoryInterestRow>(
            r#"SELECT id, consorcio_id, period_code, unit_id, percentage,
                       description, comments, created_at, created_by
               FROM compensatory_interests
               WHERE consorcio_id = $1 AND unit_id = $2 AND period_code = $3"#,
        )
        .bind(consorcio_id)
        .bind(unit_id)
        .bind(period_code.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| DebtError::Database(e.to_string()))?;

        Ok(row.as_ref().map(row_to_compensatory_interest))
    }

    async fn find_by_consorcio_and_period(
        &self,
        consorcio_id: EntityId,
        period_code: &YYYYMM,
    ) -> Result<Vec<CompensatoryInterest>, DebtError> {
        let rows = sqlx::query_as::<_, CompensatoryInterestRow>(
            r#"SELECT id, consorcio_id, period_code, unit_id, percentage,
                       description, comments, created_at, created_by
               FROM compensatory_interests
               WHERE consorcio_id = $1 AND period_code = $2
               ORDER BY unit_id"#,
        )
        .bind(consorcio_id)
        .bind(period_code.as_str())
        .fetch_all(&self.pool)
        .await
        .map_err(|e| DebtError::Database(e.to_string()))?;

        Ok(rows.iter().map(row_to_compensatory_interest).collect())
    }

    async fn save(&self, comp: &CompensatoryInterest) -> Result<CompensatoryInterest, DebtError> {
        sqlx::query(
            r#"INSERT INTO compensatory_interests (
                   id, consorcio_id, period_code, unit_id, percentage,
                   description, comments, created_at, created_by
               ) VALUES (
                   $1, $2, $3, $4, $5,
                   $6, $7, $8, $9
               )
               ON CONFLICT (consorcio_id, period_code, unit_id) DO UPDATE SET
                   percentage = EXCLUDED.percentage,
                   description = EXCLUDED.description,
                   comments = EXCLUDED.comments,
                   created_by = EXCLUDED.created_by,
                   created_at = EXCLUDED.created_at"#,
        )
        .bind(comp.id)
        .bind(comp.consorcio_id)
        .bind(comp.period_code.as_str())
        .bind(comp.unit_id)
        .bind(comp.percentage.value())
        .bind(&comp.description)
        .bind(&comp.comments)
        .bind(comp.created_at)
        .bind(comp.created_by)
        .execute(&self.pool)
        .await
        .map_err(|e| DebtError::Database(e.to_string()))?;

        Ok(comp.clone())
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// PgCertificadoDeudaRepository
// ═══════════════════════════════════════════════════════════════════════════════

pub struct PgCertificadoDeudaRepository {
    pool: PgPool,
}

impl PgCertificadoDeudaRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl CertificadoDeudaRepository for PgCertificadoDeudaRepository {
    async fn find_by_id(&self, id: EntityId) -> Result<Option<CertificadoDeuda>, DebtError> {
        let row = sqlx::query_as::<_, CertificadoDeudaRow>(
            r#"SELECT id, consorcio_id, unit_id, total_debt_cents, period_breakdown,
                       issue_date, expires_at, administrator_signature, consejo_approval,
                       status, is_executive_title, consejo_required,
                       source_liquidacion_hashes, hash
               FROM certificados_deuda
               WHERE id = $1"#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| DebtError::Database(e.to_string()))?;

        Ok(row.as_ref().map(row_to_certificado))
    }

    async fn find_by_unit(
        &self,
        consorcio_id: EntityId,
        unit_id: EntityId,
    ) -> Result<Vec<CertificadoDeuda>, DebtError> {
        let rows = sqlx::query_as::<_, CertificadoDeudaRow>(
            r#"SELECT id, consorcio_id, unit_id, total_debt_cents, period_breakdown,
                       issue_date, expires_at, administrator_signature, consejo_approval,
                       status, is_executive_title, consejo_required,
                       source_liquidacion_hashes, hash
               FROM certificados_deuda
               WHERE consorcio_id = $1 AND unit_id = $2
               ORDER BY created_at DESC"#,
        )
        .bind(consorcio_id)
        .bind(unit_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| DebtError::Database(e.to_string()))?;

        Ok(rows.iter().map(row_to_certificado).collect())
    }

    async fn find_latest_vigente(
        &self,
        consorcio_id: EntityId,
        unit_id: EntityId,
    ) -> Result<Option<CertificadoDeuda>, DebtError> {
        let row = sqlx::query_as::<_, CertificadoDeudaRow>(
            r#"SELECT id, consorcio_id, unit_id, total_debt_cents, period_breakdown,
                       issue_date, expires_at, administrator_signature, consejo_approval,
                       status, is_executive_title, consejo_required,
                       source_liquidacion_hashes, hash
               FROM certificados_deuda
               WHERE consorcio_id = $1
                 AND unit_id = $2
                 AND status = 'VIGENTE'::cert_status
               ORDER BY created_at DESC
               LIMIT 1"#,
        )
        .bind(consorcio_id)
        .bind(unit_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| DebtError::Database(e.to_string()))?;

        Ok(row.as_ref().map(row_to_certificado))
    }

    async fn save(&self, cert: &CertificadoDeuda) -> Result<CertificadoDeuda, DebtError> {
        sqlx::query(
            r#"INSERT INTO certificados_deuda (
                   id, consorcio_id, unit_id, total_debt_cents, period_breakdown,
                   issue_date, expires_at, administrator_signature, consejo_approval,
                   status, is_executive_title, consejo_required,
                   source_liquidacion_hashes, hash, created_at, updated_at
               ) VALUES (
                   $1, $2, $3, $4, $5,
                   $6, $7, $8, $9,
                   $10::cert_status, $11, $12,
                   $13, $14, $15, $16
               )
               ON CONFLICT (id) DO UPDATE SET
                   total_debt_cents = EXCLUDED.total_debt_cents,
                   period_breakdown = EXCLUDED.period_breakdown,
                   issue_date = EXCLUDED.issue_date,
                   expires_at = EXCLUDED.expires_at,
                   administrator_signature = EXCLUDED.administrator_signature,
                   consejo_approval = EXCLUDED.consejo_approval,
                   status = EXCLUDED.status,
                   is_executive_title = EXCLUDED.is_executive_title,
                   consejo_required = EXCLUDED.consejo_required,
                   source_liquidacion_hashes = EXCLUDED.source_liquidacion_hashes,
                   hash = EXCLUDED.hash,
                   updated_at = EXCLUDED.updated_at"#,
        )
        .bind(cert.id)
        .bind(cert.consorcio_id)
        .bind(cert.unit_id)
        .bind(money_to_cents(&cert.total_debt))
        .bind(period_breakdown_to_json(&cert.period_breakdown))
        .bind(cert.issue_date)
        .bind(cert.expires_at)
        .bind(&cert.administrator_signature)
        .bind(&cert.consejo_approval)
        .bind(cert_status_to_db(cert.status))
        .bind(cert.is_executive_title)
        .bind(cert.consejo_required)
        .bind(string_array_to_json(&cert.source_liquidacion_hashes))
        .bind(&cert.hash)
        .bind(Utc::now())
        .bind(Utc::now())
        .execute(&self.pool)
        .await
        .map_err(|e| DebtError::Database(e.to_string()))?;

        Ok(cert.clone())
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
        let money = cents_to_money(15300);
        assert_eq!(money.amount, dec!(153.00));
        assert_eq!(money.currency, "ARS");
    }

    #[test]
    fn cents_to_money_negative() {
        let money = cents_to_money(-500);
        assert_eq!(money.amount, dec!(-5.00));
    }

    #[test]
    fn cents_to_money_zero() {
        let money = cents_to_money(0);
        assert_eq!(money.amount, Decimal::ZERO);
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

    #[test]
    fn money_to_cents_negative() {
        let money = Money::ars(dec!(-0.50));
        assert_eq!(money_to_cents(&money), -50);
    }

    // ─── Enum roundtrip tests ─────────────────────────────────────

    #[test]
    fn liquidacion_status_roundtrip() {
        let all = [
            LiquidacionStatus::Draft,
            LiquidacionStatus::Issued,
            LiquidacionStatus::Settled,
            LiquidacionStatus::Cancelled,
        ];
        for s in all {
            let db = liquidacion_status_to_db(s);
            let parsed = liquidacion_status_from_db(db);
            assert_eq!(parsed, s, "roundtrip failed for {:?}", s);
        }
    }

    #[test]
    fn distribution_type_roundtrip() {
        let all = [
            DistributionType::Percentage,
            DistributionType::Equal,
            DistributionType::Individual,
        ];
        for dt in all {
            let db = distribution_type_to_db(dt);
            let parsed = distribution_type_from_db(db);
            assert_eq!(parsed, dt, "roundtrip failed for {:?}", dt);
        }
    }

    #[test]
    fn cert_status_roundtrip() {
        let all = [CertStatus::Vigente, CertStatus::Vencido, CertStatus::Ejecutado];
        for s in all {
            let db = cert_status_to_db(s);
            let parsed = cert_status_from_db(db);
            assert_eq!(parsed, s, "roundtrip failed for {:?}", s);
        }
    }

    // ─── JSON conversion roundtrip tests ──────────────────────────

    #[test]
    fn period_breakdown_json_roundtrip() {
        let items = vec![
            PeriodBreakdownItem {
                period_code: YYYYMM::new("202601".into()).unwrap(),
                amount: Money::ars(dec!(5000.00)),
            },
            PeriodBreakdownItem {
                period_code: YYYYMM::new("202602".into()).unwrap(),
                amount: Money::ars(dec!(7500.50)),
            },
        ];
        let json = period_breakdown_to_json(&items);
        let parsed = parse_period_breakdown(&json);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].period_code.as_str(), "202601");
        assert_eq!(parsed[0].amount.amount, dec!(5000.00));
        assert_eq!(parsed[1].period_code.as_str(), "202602");
        assert_eq!(parsed[1].amount.amount, dec!(7500.50));
    }

    #[test]
    fn period_breakdown_json_empty() {
        let json = period_breakdown_to_json(&[]);
        let parsed = parse_period_breakdown(&json);
        assert!(parsed.is_empty());
    }

    #[test]
    fn string_array_json_roundtrip() {
        let strings = vec!["abc123".to_string(), "def456".to_string()];
        let json = string_array_to_json(&strings);
        let parsed = parse_string_array(&json);
        assert_eq!(parsed, strings);
    }

    #[test]
    fn string_array_json_empty() {
        let json = string_array_to_json(&[]);
        let parsed = parse_string_array(&json);
        assert!(parsed.is_empty());
    }
}
