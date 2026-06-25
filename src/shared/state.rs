use std::sync::Arc;

use sqlx::PgPool;
use redis::aio::ConnectionManager;
use async_nats::Client;

use crate::consorcio::service::{ConsorcioService, PeriodService, PropietarioService};
use crate::debt::domain::{CertificadoDeudaRepository, LiquidacionRepository};
use crate::debt::service::{CertificadoDeudaService, LiquidacionService};
use crate::expenses::domain::{
    CategoryRepository, ConceptRepository, ExpenseRepository, ProviderRepository,
};
use crate::incomes_outputs::repository::PgIncomeOutputRepository;
use crate::incomes_outputs::service::IncomeOutputService;
use crate::invoices::service::{InvoiceService, NotaService, ReciboService};

/// Groups consorcio sub-domain services for injection into handlers.
#[derive(Clone)]
pub struct ConsorcioModule {
    pub consorcio_service: Arc<ConsorcioService>,
    pub propietario_service: Arc<PropietarioService>,
    pub period_service: Arc<PeriodService>,
}

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub redis: ConnectionManager,
    pub nats: Client,

    // ── Debt module ────────────────────────────────────────────────
    pub liquidacion_service: Option<Arc<LiquidacionService>>,
    pub certificado_service: Option<Arc<CertificadoDeudaService>>,
    pub liquidacion_repo: Option<Arc<dyn LiquidacionRepository>>,
    pub certificado_repo: Option<Arc<dyn CertificadoDeudaRepository>>,

    // ── Expenses module ────────────────────────────────────────────
    pub expense_repo: Option<Arc<dyn ExpenseRepository>>,
    pub concept_repo: Option<Arc<dyn ConceptRepository>>,
    pub category_repo: Option<Arc<dyn CategoryRepository>>,
    pub provider_repo: Option<Arc<dyn ProviderRepository>>,

    // ── Invoices module ────────────────────────────────────────────
    pub invoice_service: Option<Arc<InvoiceService>>,
    pub nota_service: Option<Arc<NotaService>>,
    pub recibo_service: Option<Arc<ReciboService>>,

    // ── Incomes/outputs module ─────────────────────────────────────
    pub income_output_service:
        Option<Arc<IncomeOutputService<PgIncomeOutputRepository>>>,

    // ── Consorcio module ───────────────────────────────────────────
    pub consorcio: Option<Arc<ConsorcioModule>>,
}

impl AppState {
    #[allow(clippy::too_many_arguments)]
    pub async fn new(
        liquidacion_service: Option<Arc<LiquidacionService>>,
        certificado_service: Option<Arc<CertificadoDeudaService>>,
        liquidacion_repo: Option<Arc<dyn LiquidacionRepository>>,
        certificado_repo: Option<Arc<dyn CertificadoDeudaRepository>>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let db_url = std::env::var("DATABASE_URL")
            .unwrap_or_else(|_| "postgres://cesar:cesar_dev@localhost:5432/cesar".into());
        let db = sqlx::PgPool::connect(&db_url).await?;

        let redis_url = std::env::var("REDIS_URL")
            .unwrap_or_else(|_| "redis://localhost:6379".into());
        let redis = redis::aio::ConnectionManager::new(redis::Client::open(redis_url)?).await?;

        let nats_url = std::env::var("NATS_URL")
            .unwrap_or_else(|_| "nats://localhost:4222".into());
        let nats = async_nats::connect(nats_url).await?;

        Ok(Self {
            db,
            redis,
            nats,
            liquidacion_service,
            certificado_service,
            liquidacion_repo,
            certificado_repo,
            expense_repo: None,
            concept_repo: None,
            category_repo: None,
            provider_repo: None,
            invoice_service: None,
            nota_service: None,
            recibo_service: None,
            income_output_service: None,
            consorcio: None,
        })
    }
}
