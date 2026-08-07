use crate::consorcio::domain::*;
use crate::shared::error::AppError;
use crate::shared::types::{CUIT, EntityId, IvaCondition, Money, Percentage, TaxId, YYYYMM};
use chrono::{NaiveDate, Utc};
use rust_decimal::Decimal;
use std::sync::Arc;
use tracing::instrument;
use uuid::Uuid;

// ─── ConsorcioService ──────────────────────────────────────────────────────

pub struct ConsorcioService {
    consorcio_repo: Arc<dyn ConsorcioRepository>,
    uf_repo: Arc<dyn UnidadFuncionalRepository>,
}

impl ConsorcioService {
    pub fn new(
        consorcio_repo: Arc<dyn ConsorcioRepository>,
        uf_repo: Arc<dyn UnidadFuncionalRepository>,
    ) -> Self {
        Self {
            consorcio_repo,
            uf_repo,
        }
    }

    #[instrument(skip(self))]
    pub async fn create(
        &self,
        cuit: String,
        razon_social: String,
        domicilio: String,
        iva_condition: Option<String>,
        admin_matricula: Option<String>,
        fiscal_year_start: u8,
        late_interest_rate: Decimal,
        round_off_limit: Decimal,
    ) -> Result<Consorcio, AppError> {
        let cuit = CUIT::new(cuit)?;
        let razon_social = RazonSocial::new(razon_social)?;
        let domicilio = Domicilio::new(domicilio)?;
        let iva_condition = iva_condition
            .unwrap_or_else(|| "RI".into());
        let iva_condition = IvaCondition::from_code(&iva_condition)
            .map_err(|msg| AppError::Validation(msg))?;
        let admin_matricula = admin_matricula
            .map(Matricula::new)
            .transpose()?;
        let fiscal_year_start = Month::new(fiscal_year_start)?;
        let late_interest_rate = Percentage::new(late_interest_rate)?;
        let round_off_limit = Money::ars(round_off_limit);
        let now = Utc::now();

        if self.consorcio_repo.find_by_cuit(&cuit).await?.is_some() {
            return Err(ConsorcioError::DuplicateTaxId.into());
        }

        let id = Uuid::now_v7();
        let consorcio = Consorcio::new(
            id,
            cuit,
            razon_social,
            domicilio,
            iva_condition,
            admin_matricula,
            fiscal_year_start,
            late_interest_rate,
            round_off_limit,
            now,
        )?;

        self.consorcio_repo.save(&consorcio).await?;
        Ok(consorcio)
    }

    #[instrument(skip(self))]
    pub async fn get(&self, id: EntityId) -> Result<Consorcio, AppError> {
        self.consorcio_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| AppError::NotFound(format!("Consorcio {id} not found")))
    }

    #[instrument(skip(self))]
    pub async fn update(
        &self,
        id: EntityId,
        razon_social: Option<String>,
        domicilio: Option<String>,
        admin_matricula: Option<Option<String>>,
        fiscal_year_start: Option<u8>,
        late_interest_rate: Option<Decimal>,
        round_off_limit: Option<Decimal>,
    ) -> Result<Consorcio, AppError> {
        let mut consorcio = self.get(id).await?;

        if let Some(rs) = razon_social {
            consorcio.razon_social = RazonSocial::new(rs)?;
        }
        if let Some(d) = domicilio {
            consorcio.domicilio = Domicilio::new(d)?;
        }
        if let Some(mat) = admin_matricula {
            consorcio.admin_matricula = mat.map(Matricula::new).transpose()?;
        }
        if let Some(month) = fiscal_year_start {
            consorcio.fiscal_year_start = Month::new(month)?;
        }
        if let Some(rate) = late_interest_rate {
            consorcio.late_interest_rate = Percentage::new(rate)?;
        }
        if let Some(limit) = round_off_limit {
            if limit < Decimal::ZERO {
                return Err(ConsorcioError::NegativeRoundOffLimit { amount: limit }.into());
            }
            consorcio.round_off_limit = Money::ars(limit);
        }

        consorcio.updated_at = Utc::now();
        self.consorcio_repo.save(&consorcio).await?;
        Ok(consorcio)
    }

    #[instrument(skip(self))]
    pub async fn list_all(
        &self,
        limit: Option<i64>,
        offset: Option<i64>,
    ) -> Result<Vec<Consorcio>, AppError> {
        let limit = limit.unwrap_or(100);
        let offset = offset.unwrap_or(0);
        self.consorcio_repo.find_all(limit, offset).await
    }

    #[instrument(skip(self, ufs))]
    pub async fn configure_ufs(
        &self,
        consorcio_id: EntityId,
        ufs: Vec<UnidadFuncional>,
    ) -> Result<Vec<UnidadFuncional>, AppError> {
        let total: Decimal = ufs.iter().map(|uf| uf.percentage.value()).sum();

        if total != Decimal::ONE_HUNDRED {
            return Err(ConsorcioError::PercentageSumInvariantViolation.into());
        }

        self.uf_repo.save_bulk(&ufs).await?;
        Ok(ufs)
    }
}

// ─── PropietarioService ────────────────────────────────────────────────────

pub struct PropietarioService {
    repo: Arc<dyn PropietarioRepository>,
}

impl PropietarioService {
    pub fn new(repo: Arc<dyn PropietarioRepository>) -> Self {
        Self { repo }
    }

    #[instrument(skip(self))]
    pub async fn register(
        &self,
        consorcio_id: EntityId,
        tax_id: TaxId,
        name: String,
        email: String,
        phone: Option<String>,
        iva_condition: IvaCondition,
        signature_hash: Option<String>,
    ) -> Result<Propietario, AppError> {
        if let Some(_existing) = self
            .repo
            .find_by_tax_id(consorcio_id, &tax_id)
            .await?
        {
            return Err(ConsorcioError::DuplicateTaxId.into());
        }

        let id = Uuid::now_v7();
        let now = Utc::now();

        let propietario = Propietario::new(
            id,
            tax_id,
            name,
            email,
            phone,
            iva_condition,
            signature_hash,
            now,
        )?;

        self.repo.save(&propietario).await?;
        Ok(propietario)
    }

    #[instrument(skip(self))]
    pub async fn list(
        &self,
        consorcio_id: EntityId,
    ) -> Result<Vec<Propietario>, AppError> {
        self.repo.find_by_consorcio(consorcio_id).await
    }

    #[instrument(skip(self))]
    pub async fn find_by_tax_id(
        &self,
        consorcio_id: EntityId,
        tax_id: &TaxId,
    ) -> Result<Propietario, AppError> {
        self.repo
            .find_by_tax_id(consorcio_id, tax_id)
            .await?
            .ok_or_else(|| AppError::NotFound(format!("Propietario {tax_id:?} not found")))
    }
}

// ─── PeriodService ─────────────────────────────────────────────────────────

pub struct PeriodService {
    repo: Arc<dyn PeriodRepository>,
}

impl PeriodService {
    pub fn new(repo: Arc<dyn PeriodRepository>) -> Self {
        Self { repo }
    }

    #[instrument(skip(self))]
    pub async fn open(
        &self,
        consorcio_id: EntityId,
        code: String,
        start_date: NaiveDate,
        end_date: NaiveDate,
        due_date: NaiveDate,
    ) -> Result<Period, AppError> {
        if self
            .repo
            .find_open_period(consorcio_id)
            .await?
            .is_some()
        {
            return Err(ConsorcioError::MultipleOpenPeriods.into());
        }

        let yyyymm = YYYYMM::new(code)?;
        let id = Uuid::now_v7();
        let now = Utc::now();

        let period = Period::new(id, consorcio_id, yyyymm, start_date, end_date, due_date, now)?;

        self.repo.save(&period).await?;
        Ok(period)
    }

    #[instrument(skip(self))]
    pub async fn close(&self, id: EntityId) -> Result<Period, AppError> {
        let period = self
            .repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| ConsorcioError::PeriodNotFound)?;

        let now = Utc::now();
        let closed = period.close(now)?;

        self.repo.save(&closed).await?;
        Ok(closed)
    }

    #[instrument(skip(self))]
    pub async fn archive(&self, id: EntityId) -> Result<Period, AppError> {
        let period = self
            .repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| ConsorcioError::PeriodNotFound)?;

        let now = Utc::now();
        let archived = period.archive(now)?;

        self.repo.save(&archived).await?;
        Ok(archived)
    }
}
