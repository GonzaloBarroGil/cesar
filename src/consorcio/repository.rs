use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::consorcio::domain::{
    Consorcio, ConsorcioRepository, ConsorcioStatus, Exemption, Period, PeriodRepository,
    PeriodStatus, Propietario, PropietarioRepository, UfStatus, UnidadFuncional,
    UnidadFuncionalRepository,
};
use crate::shared::error::AppError;
use crate::shared::types::{
    CUIT, EntityId, IvaCondition, Money, Percentage, TaxId, YYYYMM,
};

// ─── DB Row Types ───────────────────────────────────────────────────────────

#[derive(Debug, sqlx::FromRow)]
struct ConsorcioRow {
    id: Uuid,
    cuit: String,
    razon_social: String,
    domicilio: String,
    admin_matricula: Option<String>,
    fiscal_year_start: i16,
    late_interest_rate: Decimal,
    round_off_limit: Decimal,
    status: String,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(Debug, sqlx::FromRow)]
#[allow(dead_code)]
struct UnidadFuncionalRow {
    id: Uuid,
    consorcio_id: Uuid,
    code: String,
    percentage: Decimal,
    floor: Option<i16>,
    apartment: Option<String>,
    current_owner_id: Option<Uuid>,
    current_tenant_id: Option<Uuid>,
    expense_exemptions: serde_json::Value,
    status: String,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(Debug, sqlx::FromRow)]
struct PropietarioRow {
    id: Uuid,
    tax_id: String,
    name: String,
    email: String,
    phone: Option<String>,
    iva_condition: String,
    signature_hash: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(Debug, sqlx::FromRow)]
#[allow(dead_code)]
struct PropietarioWithConsorcioRow {
    id: Uuid,
    consorcio_id: Uuid,
    tax_id: String,
    name: String,
    email: String,
    phone: Option<String>,
    iva_condition: String,
    signature_hash: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(Debug, sqlx::FromRow)]
struct PeriodRow {
    id: Uuid,
    consorcio_id: Uuid,
    code: String,
    start_date: NaiveDate,
    end_date: NaiveDate,
    due_date: NaiveDate,
    status: String,
    closed_at: Option<DateTime<Utc>>,
    cuentas_rendidas_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

// ─── Row → Domain Conversions ──────────────────────────────────────────────

fn row_to_consorcio(row: &ConsorcioRow) -> Consorcio {
    Consorcio {
        id: row.id,
        cuit: CUIT::new(row.cuit.clone()).expect("invalid CUIT from DB"),
        razon_social: crate::consorcio::domain::RazonSocial::new(row.razon_social.clone())
            .expect("invalid razon_social from DB"),
        domicilio: crate::consorcio::domain::Domicilio::new(row.domicilio.clone())
            .expect("invalid domicilio from DB"),
        iva_condition: IvaCondition::ResponsableInscripto,
        admin_matricula: row
            .admin_matricula
            .as_ref()
            .map(|m| {
                crate::consorcio::domain::Matricula::new(m.clone())
                    .expect("invalid matricula from DB")
            }),
        fiscal_year_start: crate::consorcio::domain::Month::new(row.fiscal_year_start as u8)
            .expect("invalid fiscal_year_start from DB"),
        late_interest_rate: Percentage::new(row.late_interest_rate)
            .expect("invalid late_interest_rate from DB"),
        round_off_limit: Money::ars(row.round_off_limit),
        status: match row.status.as_str() {
            "ACTIVE" => ConsorcioStatus::Active,
            "INACTIVE" => ConsorcioStatus::Inactive,
            _ => ConsorcioStatus::Active,
        },
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}

fn row_to_uf(row: &UnidadFuncionalRow) -> UnidadFuncional {
    let exemptions: Vec<Exemption> =
        serde_json::from_value(row.expense_exemptions.clone()).unwrap_or_default();
    UnidadFuncional {
        id: row.id,
        consorcio_id: row.consorcio_id,
        code: crate::consorcio::domain::UfCode::new(row.code.clone())
            .expect("invalid uf code from DB"),
        percentage: Percentage::new(row.percentage).expect("invalid percentage from DB"),
        floor: row.floor.map(|f| f as u16),
        apartment: row.apartment.clone(),
        current_owner_id: row.current_owner_id,
        current_tenant_id: row.current_tenant_id,
        expense_exemptions: exemptions,
        status: match row.status.as_str() {
            "ACTIVE" => UfStatus::Active,
            "INACTIVE" => UfStatus::Inactive,
            _ => UfStatus::Active,
        },
    }
}

fn row_to_propietario(row: &PropietarioWithConsorcioRow) -> Propietario {
    Propietario {
        id: row.id,
        tax_id: parse_tax_id_from_db(&row.tax_id),
        name: row.name.clone(),
        email: row.email.clone(),
        phone: row.phone.clone(),
        iva_condition: IvaCondition::from_code(&row.iva_condition)
            .expect("invalid iva_condition from DB"),
        signature_hash: row.signature_hash.clone(),
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}

fn row_to_propietario_simple(row: &PropietarioRow) -> Propietario {
    Propietario {
        id: row.id,
        tax_id: parse_tax_id_from_db(&row.tax_id),
        name: row.name.clone(),
        email: row.email.clone(),
        phone: row.phone.clone(),
        iva_condition: IvaCondition::from_code(&row.iva_condition)
            .expect("invalid iva_condition from DB"),
        signature_hash: row.signature_hash.clone(),
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}

fn row_to_period(row: &PeriodRow) -> Period {
    Period {
        id: row.id,
        consorcio_id: row.consorcio_id,
        code: YYYYMM::new(row.code.clone()).expect("invalid period code from DB"),
        start_date: row.start_date,
        end_date: row.end_date,
        due_date: row.due_date,
        status: match row.status.as_str() {
            "OPEN" => PeriodStatus::Open,
            "CLOSED" => PeriodStatus::Closed,
            "ARCHIVED" => PeriodStatus::Archived,
            _ => PeriodStatus::Open,
        },
        closed_at: row.closed_at,
        cuentas_rendidas_at: row.cuentas_rendidas_at,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}

// ─── TaxId DB serialization ────────────────────────────────────────────────

fn tax_id_to_db(tax_id: &TaxId) -> String {
    match tax_id {
        TaxId::CUIT(v) => format!("CUIT:{}", v),
        TaxId::CUIL(v) => format!("CUIL:{}", v),
        TaxId::DNI(v) => format!("DNI:{}", v),
    }
}

fn parse_tax_id_from_db(raw: &str) -> TaxId {
    if let Some(v) = raw.strip_prefix("CUIT:") {
        TaxId::CUIT(v.to_string())
    } else if let Some(v) = raw.strip_prefix("CUIL:") {
        TaxId::CUIL(v.to_string())
    } else {
        TaxId::DNI(raw.to_string())
    }
}

#[allow(dead_code)]
fn tax_id_value(tax_id: &TaxId) -> &str {
    match tax_id {
        TaxId::CUIT(v) | TaxId::CUIL(v) | TaxId::DNI(v) => v.as_str(),
    }
}

// ─── Status serialization ──────────────────────────────────────────────────

fn consorcio_status_to_db(status: ConsorcioStatus) -> &'static str {
    match status {
        ConsorcioStatus::Active => "ACTIVE",
        ConsorcioStatus::Inactive => "INACTIVE",
    }
}

fn uf_status_to_db(status: UfStatus) -> &'static str {
    match status {
        UfStatus::Active => "ACTIVE",
        UfStatus::Inactive => "INACTIVE",
    }
}

fn period_status_to_db(status: PeriodStatus) -> &'static str {
    match status {
        PeriodStatus::Open => "OPEN",
        PeriodStatus::Closed => "CLOSED",
        PeriodStatus::Archived => "ARCHIVED",
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// PgConsorcioRepository
// ═══════════════════════════════════════════════════════════════════════════════

pub struct PgConsorcioRepository {
    pool: PgPool,
}

impl PgConsorcioRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ConsorcioRepository for PgConsorcioRepository {
    async fn save(&self, consorcio: &Consorcio) -> Result<(), AppError> {
        sqlx::query(
            r#"INSERT INTO consorcios (id, cuit, razon_social, domicilio, admin_matricula,
                  fiscal_year_start, late_interest_rate, round_off_limit, status, created_at, updated_at)
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
               ON CONFLICT (id) DO UPDATE SET
                  razon_social = EXCLUDED.razon_social,
                  domicilio = EXCLUDED.domicilio,
                  admin_matricula = EXCLUDED.admin_matricula,
                  fiscal_year_start = EXCLUDED.fiscal_year_start,
                  late_interest_rate = EXCLUDED.late_interest_rate,
                  round_off_limit = EXCLUDED.round_off_limit,
                  status = EXCLUDED.status,
                  updated_at = EXCLUDED.updated_at"#,
        )
        .bind(consorcio.id)
        .bind(consorcio.cuit.as_str())
        .bind(consorcio.razon_social.as_str())
        .bind(consorcio.domicilio.as_str())
        .bind(consorcio.admin_matricula.as_ref().map(|m| m.as_str().to_string()))
        .bind(consorcio.fiscal_year_start.value() as i16)
        .bind(consorcio.late_interest_rate.value())
        .bind(consorcio.round_off_limit.amount)
        .bind(consorcio_status_to_db(consorcio.status))
        .bind(consorcio.created_at)
        .bind(consorcio.updated_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn find_by_id(&self, id: EntityId) -> Result<Option<Consorcio>, AppError> {
        let row = sqlx::query_as::<_, ConsorcioRow>(
            r#"SELECT id, cuit, razon_social, domicilio, admin_matricula,
                      fiscal_year_start, late_interest_rate, round_off_limit, status,
                      created_at, updated_at
               FROM consorcios WHERE id = $1"#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.as_ref().map(row_to_consorcio))
    }

    async fn find_by_cuit(&self, cuit: &CUIT) -> Result<Option<Consorcio>, AppError> {
        let row = sqlx::query_as::<_, ConsorcioRow>(
            r#"SELECT id, cuit, razon_social, domicilio, admin_matricula,
                      fiscal_year_start, late_interest_rate, round_off_limit, status,
                      created_at, updated_at
               FROM consorcios WHERE cuit = $1"#,
        )
        .bind(cuit.as_str())
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.as_ref().map(row_to_consorcio))
    }

    async fn delete(&self, id: EntityId) -> Result<(), AppError> {
        sqlx::query("DELETE FROM consorcios WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn has_liquidaciones(&self, id: EntityId) -> Result<bool, AppError> {
        let row = sqlx::query(
            r#"SELECT EXISTS(
                  SELECT 1 FROM debt_liquidaciones WHERE consorcio_id = $1
               ) AS has_liq"#,
        )
        .bind(id)
        .fetch_one(&self.pool)
        .await?;
        Ok(row.get::<bool, _>(0))
    }

    async fn find_all(&self, limit: i64, offset: i64) -> Result<Vec<Consorcio>, AppError> {
        let rows = sqlx::query_as::<_, ConsorcioRow>(
            r#"SELECT id, cuit, razon_social, domicilio, admin_matricula,
                       fiscal_year_start, late_interest_rate, round_off_limit, status,
                       created_at, updated_at
               FROM consorcios
               ORDER BY razon_social
               LIMIT $1 OFFSET $2"#,
        )
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.iter().map(row_to_consorcio).collect())
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// PgUnidadFuncionalRepository
// ═══════════════════════════════════════════════════════════════════════════════

pub struct PgUnidadFuncionalRepository {
    pool: PgPool,
}

impl PgUnidadFuncionalRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl UnidadFuncionalRepository for PgUnidadFuncionalRepository {
    async fn save(&self, uf: &UnidadFuncional) -> Result<(), AppError> {
        let exemptions_json =
            serde_json::to_value(&uf.expense_exemptions).unwrap_or_default();
        sqlx::query(
            r#"INSERT INTO unidades_funcionales
                  (id, consorcio_id, code, percentage, floor, apartment,
                   current_owner_id, current_tenant_id, expense_exemptions, status,
                   created_at, updated_at)
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
               ON CONFLICT (id) DO UPDATE SET
                  code = EXCLUDED.code,
                  percentage = EXCLUDED.percentage,
                  floor = EXCLUDED.floor,
                  apartment = EXCLUDED.apartment,
                  current_owner_id = EXCLUDED.current_owner_id,
                  current_tenant_id = EXCLUDED.current_tenant_id,
                  expense_exemptions = EXCLUDED.expense_exemptions,
                  status = EXCLUDED.status,
                  updated_at = EXCLUDED.updated_at"#,
        )
        .bind(uf.id)
        .bind(uf.consorcio_id)
        .bind(uf.code.as_str())
        .bind(uf.percentage.value())
        .bind(uf.floor.map(|f| f as i16))
        .bind(&uf.apartment)
        .bind(uf.current_owner_id)
        .bind(uf.current_tenant_id)
        .bind(&exemptions_json)
        .bind(uf_status_to_db(uf.status))
        .bind(Utc::now())
        .bind(Utc::now())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn save_bulk(&self, ufs: &[UnidadFuncional]) -> Result<(), AppError> {
        for uf in ufs {
            self.save(uf).await?;
        }
        Ok(())
    }

    async fn find_by_id(&self, id: EntityId) -> Result<Option<UnidadFuncional>, AppError> {
        let row = sqlx::query_as::<_, UnidadFuncionalRow>(
            r#"SELECT id, consorcio_id, code, percentage, floor, apartment,
                      current_owner_id, current_tenant_id, expense_exemptions, status,
                      created_at, updated_at
               FROM unidades_funcionales WHERE id = $1"#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.as_ref().map(row_to_uf))
    }

    async fn find_by_consorcio(
        &self,
        consorcio_id: EntityId,
    ) -> Result<Vec<UnidadFuncional>, AppError> {
        let rows = sqlx::query_as::<_, UnidadFuncionalRow>(
            r#"SELECT id, consorcio_id, code, percentage, floor, apartment,
                      current_owner_id, current_tenant_id, expense_exemptions, status,
                      created_at, updated_at
               FROM unidades_funcionales
               WHERE consorcio_id = $1
               ORDER BY code"#,
        )
        .bind(consorcio_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.iter().map(row_to_uf).collect())
    }

    async fn find_by_code(
        &self,
        consorcio_id: EntityId,
        code: &str,
    ) -> Result<Option<UnidadFuncional>, AppError> {
        let row = sqlx::query_as::<_, UnidadFuncionalRow>(
            r#"SELECT id, consorcio_id, code, percentage, floor, apartment,
                      current_owner_id, current_tenant_id, expense_exemptions, status,
                      created_at, updated_at
               FROM unidades_funcionales
               WHERE consorcio_id = $1 AND code = $2"#,
        )
        .bind(consorcio_id)
        .bind(code)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.as_ref().map(row_to_uf))
    }

    async fn delete(&self, id: EntityId) -> Result<(), AppError> {
        sqlx::query("DELETE FROM unidades_funcionales WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn has_liquidaciones(&self, id: EntityId) -> Result<bool, AppError> {
        let row = sqlx::query(
            r#"SELECT EXISTS(
                  SELECT 1 FROM debt_liquidaciones WHERE uf_id = $1
               ) AS has_liq"#,
        )
        .bind(id)
        .fetch_one(&self.pool)
        .await?;
        Ok(row.get::<bool, _>(0))
    }

    async fn sum_percentages(
        &self,
        consorcio_id: EntityId,
    ) -> Result<Decimal, AppError> {
        let row = sqlx::query(
            r#"SELECT COALESCE(SUM(percentage), 0)
               FROM unidades_funcionales
               WHERE consorcio_id = $1 AND status = 'ACTIVE'"#,
        )
        .bind(consorcio_id)
        .fetch_one(&self.pool)
        .await?;
        Ok(row.get::<Decimal, _>(0))
    }

    async fn count_active(
        &self,
        consorcio_id: EntityId,
    ) -> Result<usize, AppError> {
        let row = sqlx::query(
            r#"SELECT COUNT(*)::int8
               FROM unidades_funcionales
               WHERE consorcio_id = $1 AND status = 'ACTIVE'"#,
        )
        .bind(consorcio_id)
        .fetch_one(&self.pool)
        .await?;
        let count: i64 = row.get(0);
        Ok(count as usize)
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// PgPropietarioRepository
// ═══════════════════════════════════════════════════════════════════════════════

pub struct PgPropietarioRepository {
    pool: PgPool,
    current_consorcio_id: std::sync::Mutex<Option<EntityId>>,
}

impl PgPropietarioRepository {
    pub fn new(pool: PgPool) -> Self {
        Self {
            pool,
            current_consorcio_id: std::sync::Mutex::new(None),
        }
    }

    /// Set the consorcio context for the next `save` operation.
    /// Must be called before `save` when persisting a new `Propietario`.
    pub fn set_consorcio_context(&self, consorcio_id: EntityId) {
        *self.current_consorcio_id.lock().unwrap() = Some(consorcio_id);
    }
}

#[async_trait]
impl PropietarioRepository for PgPropietarioRepository {
    async fn save(&self, propietario: &Propietario) -> Result<(), AppError> {
        let consorcio_id = {
            *self.current_consorcio_id.lock().unwrap()
        };
        let consorcio_id = match consorcio_id {
            Some(cid) => cid,
            None => {
                return Err(AppError::Internal(
                    "consorcio context not set for PropietarioRepository::save".into(),
                ));
            }
        };

        sqlx::query(
            r#"INSERT INTO propietarios
                  (id, consorcio_id, tax_id, name, email, phone, iva_condition,
                   signature_hash, created_at, updated_at)
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
               ON CONFLICT (id) DO UPDATE SET
                  name = EXCLUDED.name,
                  email = EXCLUDED.email,
                  phone = EXCLUDED.phone,
                  iva_condition = EXCLUDED.iva_condition,
                  signature_hash = EXCLUDED.signature_hash,
                  updated_at = EXCLUDED.updated_at"#,
        )
        .bind(propietario.id)
        .bind(consorcio_id)
        .bind(tax_id_to_db(&propietario.tax_id))
        .bind(&propietario.name)
        .bind(&propietario.email)
        .bind(&propietario.phone)
        .bind(propietario.iva_condition.to_string())
        .bind(&propietario.signature_hash)
        .bind(propietario.created_at)
        .bind(propietario.updated_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn find_by_id(
        &self,
        id: EntityId,
    ) -> Result<Option<Propietario>, AppError> {
        let row = sqlx::query_as::<_, PropietarioRow>(
            r#"SELECT id, tax_id, name, email, phone, iva_condition,
                      signature_hash, created_at, updated_at
               FROM propietarios WHERE id = $1"#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.as_ref().map(row_to_propietario_simple))
    }

    async fn find_by_tax_id(
        &self,
        consorcio_id: EntityId,
        tax_id: &TaxId,
    ) -> Result<Option<Propietario>, AppError> {
        let row = sqlx::query_as::<_, PropietarioWithConsorcioRow>(
            r#"SELECT id, consorcio_id, tax_id, name, email, phone, iva_condition,
                      signature_hash, created_at, updated_at
               FROM propietarios
               WHERE consorcio_id = $1 AND tax_id = $2"#,
        )
        .bind(consorcio_id)
        .bind(tax_id_to_db(tax_id))
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.as_ref().map(row_to_propietario))
    }

    async fn find_by_consorcio(
        &self,
        consorcio_id: EntityId,
    ) -> Result<Vec<Propietario>, AppError> {
        let rows = sqlx::query_as::<_, PropietarioWithConsorcioRow>(
            r#"SELECT id, consorcio_id, tax_id, name, email, phone, iva_condition,
                      signature_hash, created_at, updated_at
               FROM propietarios
               WHERE consorcio_id = $1
               ORDER BY name"#,
        )
        .bind(consorcio_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.iter().map(row_to_propietario).collect())
    }

    async fn find_by_iva_condition(
        &self,
        consorcio_id: EntityId,
        iva: IvaCondition,
    ) -> Result<Vec<Propietario>, AppError> {
        let rows = sqlx::query_as::<_, PropietarioWithConsorcioRow>(
            r#"SELECT id, consorcio_id, tax_id, name, email, phone, iva_condition,
                      signature_hash, created_at, updated_at
               FROM propietarios
               WHERE consorcio_id = $1 AND iva_condition = $2
               ORDER BY name"#,
        )
        .bind(consorcio_id)
        .bind(iva.to_string())
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.iter().map(row_to_propietario).collect())
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// PgPeriodRepository
// ═══════════════════════════════════════════════════════════════════════════════

pub struct PgPeriodRepository {
    pool: PgPool,
}

impl PgPeriodRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl PeriodRepository for PgPeriodRepository {
    async fn save(&self, period: &Period) -> Result<(), AppError> {
        sqlx::query(
            r#"INSERT INTO periodos
                  (id, consorcio_id, code, start_date, end_date, due_date, status,
                   closed_at, cuentas_rendidas_at, created_at, updated_at)
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
               ON CONFLICT (id) DO UPDATE SET
                  code = EXCLUDED.code,
                  start_date = EXCLUDED.start_date,
                  end_date = EXCLUDED.end_date,
                  due_date = EXCLUDED.due_date,
                  status = EXCLUDED.status,
                  closed_at = EXCLUDED.closed_at,
                  cuentas_rendidas_at = EXCLUDED.cuentas_rendidas_at,
                  updated_at = EXCLUDED.updated_at"#,
        )
        .bind(period.id)
        .bind(period.consorcio_id)
        .bind(period.code.as_str())
        .bind(period.start_date)
        .bind(period.end_date)
        .bind(period.due_date)
        .bind(period_status_to_db(period.status))
        .bind(period.closed_at)
        .bind(period.cuentas_rendidas_at)
        .bind(period.created_at)
        .bind(period.updated_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn find_by_id(&self, id: EntityId) -> Result<Option<Period>, AppError> {
        let row = sqlx::query_as::<_, PeriodRow>(
            r#"SELECT id, consorcio_id, code, start_date, end_date, due_date, status,
                      closed_at, cuentas_rendidas_at, created_at, updated_at
               FROM periodos WHERE id = $1"#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.as_ref().map(row_to_period))
    }

    async fn find_by_code(
        &self,
        consorcio_id: EntityId,
        code: &str,
    ) -> Result<Option<Period>, AppError> {
        let row = sqlx::query_as::<_, PeriodRow>(
            r#"SELECT id, consorcio_id, code, start_date, end_date, due_date, status,
                      closed_at, cuentas_rendidas_at, created_at, updated_at
               FROM periodos
               WHERE consorcio_id = $1 AND code = $2"#,
        )
        .bind(consorcio_id)
        .bind(code)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.as_ref().map(row_to_period))
    }

    async fn find_open_period(
        &self,
        consorcio_id: EntityId,
    ) -> Result<Option<Period>, AppError> {
        let row = sqlx::query_as::<_, PeriodRow>(
            r#"SELECT id, consorcio_id, code, start_date, end_date, due_date, status,
                      closed_at, cuentas_rendidas_at, created_at, updated_at
               FROM periodos
               WHERE consorcio_id = $1 AND status = 'OPEN'
               LIMIT 1"#,
        )
        .bind(consorcio_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.as_ref().map(row_to_period))
    }

    async fn find_by_consorcio(
        &self,
        consorcio_id: EntityId,
    ) -> Result<Vec<Period>, AppError> {
        let rows = sqlx::query_as::<_, PeriodRow>(
            r#"SELECT id, consorcio_id, code, start_date, end_date, due_date, status,
                      closed_at, cuentas_rendidas_at, created_at, updated_at
               FROM periodos
               WHERE consorcio_id = $1
               ORDER BY start_date DESC"#,
        )
        .bind(consorcio_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.iter().map(row_to_period).collect())
    }

    async fn find_by_status(
        &self,
        consorcio_id: EntityId,
        status: PeriodStatus,
    ) -> Result<Vec<Period>, AppError> {
        let rows = sqlx::query_as::<_, PeriodRow>(
            r#"SELECT id, consorcio_id, code, start_date, end_date, due_date, status,
                      closed_at, cuentas_rendidas_at, created_at, updated_at
               FROM periodos
               WHERE consorcio_id = $1 AND status = $2
               ORDER BY start_date DESC"#,
        )
        .bind(consorcio_id)
        .bind(period_status_to_db(status))
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.iter().map(row_to_period).collect())
    }

    async fn delete(&self, id: EntityId) -> Result<(), AppError> {
        sqlx::query("DELETE FROM periodos WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}

// ─── Unit Tests ────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tax_id_to_db_cuit() {
        let tid = TaxId::CUIT("20123456783".into());
        assert_eq!(tax_id_to_db(&tid), "CUIT:20123456783");
    }

    #[test]
    fn tax_id_to_db_cuil() {
        let tid = TaxId::CUIL("20123456783".into());
        assert_eq!(tax_id_to_db(&tid), "CUIL:20123456783");
    }

    #[test]
    fn tax_id_to_db_dni() {
        let tid = TaxId::DNI("12345678".into());
        assert_eq!(tax_id_to_db(&tid), "DNI:12345678");
    }

    #[test]
    fn parse_tax_id_from_db_cuit() {
        let tid = parse_tax_id_from_db("CUIT:20123456783");
        assert_eq!(tid, TaxId::CUIT("20123456783".into()));
    }

    #[test]
    fn parse_tax_id_from_db_cuil() {
        let tid = parse_tax_id_from_db("CUIL:20123456783");
        assert_eq!(tid, TaxId::CUIL("20123456783".into()));
    }

    #[test]
    fn parse_tax_id_from_db_dni_plain() {
        let tid = parse_tax_id_from_db("12345678");
        assert_eq!(tid, TaxId::DNI("12345678".into()));
    }

    #[test]
    fn tax_id_value_extracts_raw() {
        assert_eq!(tax_id_value(&TaxId::CUIT("20123456783".into())), "20123456783");
        assert_eq!(tax_id_value(&TaxId::CUIL("20123456783".into())), "20123456783");
        assert_eq!(tax_id_value(&TaxId::DNI("12345678".into())), "12345678");
    }

    #[test]
    fn status_serialization_roundtrip_consorcio() {
        assert_eq!(consorcio_status_to_db(ConsorcioStatus::Active), "ACTIVE");
        assert_eq!(
            consorcio_status_to_db(ConsorcioStatus::Inactive),
            "INACTIVE"
        );
    }

    #[test]
    fn status_serialization_roundtrip_uf() {
        assert_eq!(uf_status_to_db(UfStatus::Active), "ACTIVE");
        assert_eq!(uf_status_to_db(UfStatus::Inactive), "INACTIVE");
    }

    #[test]
    fn status_serialization_roundtrip_period() {
        assert_eq!(period_status_to_db(PeriodStatus::Open), "OPEN");
        assert_eq!(period_status_to_db(PeriodStatus::Closed), "CLOSED");
        assert_eq!(period_status_to_db(PeriodStatus::Archived), "ARCHIVED");
    }
}
