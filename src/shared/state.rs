use std::sync::Arc;

use sqlx::PgPool;
use redis::aio::ConnectionManager;
use async_nats::Client;
use rust_decimal::Decimal;

use crate::shared::types::Money;

use crate::consorcio::domain::{
    ConsorcioRepository, PeriodRepository, PropietarioRepository, UnidadFuncionalRepository,
};
use crate::consorcio::repository::{
    PgConsorcioRepository, PgPeriodRepository, PgPropietarioRepository, PgUnidadFuncionalRepository,
};
use crate::consorcio::service::{ConsorcioService, PeriodService, PropietarioService};
use crate::debt::domain::{
    CertificadoDeudaRepository, CompensatoryInterestRepository, InterestTableRepository,
    LiquidacionRepository,
};
use crate::debt::repository::{
    PgCertificadoDeudaRepository, PgCompensatoryInterestRepository, PgInterestTableRepository,
    PgLiquidacionRepository,
};
use crate::debt::service::{CertificadoDeudaService, LiquidacionService};
use crate::expenses::domain::{
    CategoryRepository, ConceptRepository, ExpenseRepository, ProviderRepository,
};
use crate::expenses::repository::{
    PgCategoryRepository, PgConceptRepository, PgExpenseRepository, PgProviderRepository,
};
use crate::incomes_outputs::repository::PgIncomeOutputRepository;
use crate::incomes_outputs::service::IncomeOutputService;
use crate::invoices::domain::{InvoiceRepository, ReciboRepository};
use crate::invoices::repository::{PgInvoiceRepository, PgReciboRepository};
use crate::invoices::service::{InvoiceService, NotaService, ReciboService};
use crate::payments::repository::PgPaymentRepository;
use crate::payments::domain::PaymentRepository;
use crate::payments::service::PaymentService;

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
    pub redis: Option<ConnectionManager>,
    pub nats: Option<Client>,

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

    // ── Payments module ────────────────────────────────────────────
    pub payment_service: Option<Arc<PaymentService>>,

    // ── Consorcio module ───────────────────────────────────────────
    pub consorcio: Option<Arc<ConsorcioModule>>,
}

impl AppState {
    pub async fn new() -> Result<Self, Box<dyn std::error::Error>> {
        // Connect to infrastructure
        let db_url = std::env::var("DATABASE_URL")
            .unwrap_or_else(|_| "postgres://cesar:cesar_dev@localhost:5432/cesar".into());
        let db = sqlx::PgPool::connect(&db_url).await?;

        let redis_url = std::env::var("REDIS_URL").ok();
        let redis = match redis_url {
            Some(url) => match redis::aio::ConnectionManager::new(
                redis::Client::open(url.clone())?,
            )
            .await
            {
                Ok(cm) => {
                    tracing::info!("Connected to Redis at {url}");
                    Some(cm)
                }
                Err(e) => {
                    tracing::warn!("Failed to connect to Redis at {url}: {e}. Running without Redis.");
                    None
                }
            },
            None => {
                tracing::info!("REDIS_URL not set, running without Redis");
                None
            }
        };

        let nats_url = std::env::var("NATS_URL").ok();
        let nats = match nats_url {
            Some(url) => match async_nats::connect(&url).await {
                Ok(client) => {
                    tracing::info!("Connected to NATS at {url}");
                    Some(client)
                }
                Err(e) => {
                    tracing::warn!("Failed to connect to NATS at {url}: {e}. Running without NATS.");
                    None
                }
            },
            None => {
                tracing::info!("NATS_URL not set, running without NATS");
                None
            }
        };

        // ── Layer 1: All PG repos ───────────────────────────────────
        // Consorcio
        let consorcio_repo = Arc::new(PgConsorcioRepository::new(db.clone()))
            as Arc<dyn ConsorcioRepository>;
        let uf_repo = Arc::new(PgUnidadFuncionalRepository::new(db.clone()))
            as Arc<dyn UnidadFuncionalRepository>;
        let propietario_repo = Arc::new(PgPropietarioRepository::new(db.clone()))
            as Arc<dyn PropietarioRepository>;
        let period_repo = Arc::new(PgPeriodRepository::new(db.clone()))
            as Arc<dyn PeriodRepository>;

        // Expenses
        let concept_repo = Arc::new(PgConceptRepository::new(db.clone()))
            as Arc<dyn ConceptRepository>;
        let category_repo = Arc::new(PgCategoryRepository::new(db.clone()))
            as Arc<dyn CategoryRepository>;
        let provider_repo = Arc::new(PgProviderRepository::new(db.clone()))
            as Arc<dyn ProviderRepository>;
        let expense_repo = Arc::new(PgExpenseRepository::new(db.clone()))
            as Arc<dyn ExpenseRepository>;

        // Invoices
        let invoice_repo = Arc::new(PgInvoiceRepository::new(db.clone()))
            as Arc<dyn InvoiceRepository>;
        let recibo_repo = Arc::new(PgReciboRepository::new(db.clone()))
            as Arc<dyn ReciboRepository>;

        // Debt
        let liquidacion_repo = Arc::new(PgLiquidacionRepository::new(db.clone()))
            as Arc<dyn LiquidacionRepository>;
        let interest_table_repo = Arc::new(PgInterestTableRepository::new(db.clone()))
            as Arc<dyn InterestTableRepository>;
        let compensatory_interest_repo = Arc::new(PgCompensatoryInterestRepository::new(db.clone()))
            as Arc<dyn CompensatoryInterestRepository>;
        let certificado_repo = Arc::new(PgCertificadoDeudaRepository::new(db.clone()))
            as Arc<dyn CertificadoDeudaRepository>;

        // Payments
        let payment_repo = Arc::new(PgPaymentRepository::new(db.clone()))
            as Arc<dyn PaymentRepository>;
        // recibo_repo from invoices is shared with PaymentService

        // Incomes/Outputs (kept concrete for the generic service)
        let income_output_repo = Arc::new(PgIncomeOutputRepository::new(db.clone()));

        // ── Layer 2: Services ───────────────────────────────────────
        // Consorcio
        let consorcio_service = Arc::new(ConsorcioService::new(
            consorcio_repo.clone(),
            uf_repo.clone(),
        ));
        let propietario_service = Arc::new(PropietarioService::new(propietario_repo.clone()));
        let period_service = Arc::new(PeriodService::new(period_repo.clone()));

        // Invoices
        let invoice_service = Arc::new(InvoiceService::new(invoice_repo.clone()));
        let nota_service = Arc::new(NotaService::new(invoice_repo.clone()));
        let recibo_service = Arc::new(ReciboService::new(recibo_repo.clone()));

        // Debt
        let liquidacion_service = Arc::new(LiquidacionService::new(
            expense_repo.clone(),
            concept_repo.clone(),
            uf_repo.clone(),
            liquidacion_repo.clone(),
            interest_table_repo.clone(),
            compensatory_interest_repo.clone(),
            Money::ars(Decimal::new(1, 2)), // round_off_limit: 1 centavo (ARS)
        ));
        let certificado_service = Arc::new(CertificadoDeudaService::new(
            liquidacion_repo.clone(),
            certificado_repo.clone(),
            Money::ars(Decimal::new(0, 0)), // min_executive_amount: $0
        ));

        // Incomes/Outputs
        let income_output_service = Arc::new(IncomeOutputService::new(
            income_output_repo,
            period_repo.clone(),
            invoice_repo.clone(),
        ));

        // Payments
        let payment_service = Arc::new(PaymentService::new(
            payment_repo,
            recibo_repo.clone(), // shared with ReciboService
            1, // punto_venta: default 1
            period_repo.clone(),
            uf_repo.clone(),
        ));

        Ok(Self {
            db,
            redis,
            nats,

            // Debt module
            liquidacion_service: Some(liquidacion_service),
            certificado_service: Some(certificado_service),
            liquidacion_repo: Some(liquidacion_repo),
            certificado_repo: Some(certificado_repo),

            // Expenses module (repos only — handler builds services per-request)
            expense_repo: Some(expense_repo),
            concept_repo: Some(concept_repo),
            category_repo: Some(category_repo),
            provider_repo: Some(provider_repo),

            // Invoices module
            invoice_service: Some(invoice_service),
            nota_service: Some(nota_service),
            recibo_service: Some(recibo_service),

            // Incomes/outputs module
            income_output_service: Some(income_output_service),

            // Payments module
            payment_service: Some(payment_service),

            // Consorcio module
            consorcio: Some(Arc::new(ConsorcioModule {
                consorcio_service,
                propietario_service,
                period_service,
            })),
        })
    }
}
