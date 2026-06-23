use super::domain::*;
use crate::shared::types::{EntityId, YYYYMM};
use std::collections::HashMap;

/// Placeholder PostgreSQL repository for `IncomeOutput` aggregates.
///
/// All methods panic with `todo!()` until the full sqlx implementation
/// is written (see W6 repository ticket).
pub struct PgIncomeOutputRepository;

#[async_trait::async_trait]
impl IncomeOutputRepository for PgIncomeOutputRepository {
    async fn create(&self, _entry: &IncomeOutput) -> Result<IncomeOutput, IncomeOutputError> {
        todo!("PgIncomeOutputRepository::create")
    }

    async fn get(
        &self,
        _consorcio_id: EntityId,
        _entry_id: EntityId,
    ) -> Result<IncomeOutput, IncomeOutputError> {
        todo!("PgIncomeOutputRepository::get")
    }

    async fn get_versions(
        &self,
        _consorcio_id: EntityId,
        _entry_id: EntityId,
    ) -> Result<Vec<IncomeOutput>, IncomeOutputError> {
        todo!("PgIncomeOutputRepository::get_versions")
    }

    async fn list(
        &self,
        _consorcio_id: EntityId,
        _filters: &ListFilters,
    ) -> Result<Vec<IncomeOutput>, IncomeOutputError> {
        todo!("PgIncomeOutputRepository::list")
    }

    async fn update_version(
        &self,
        _previous: &IncomeOutput,
        _new_version: &IncomeOutput,
    ) -> Result<IncomeOutput, IncomeOutputError> {
        todo!("PgIncomeOutputRepository::update_version")
    }

    async fn get_financial_summary(
        &self,
        _consorcio_id: EntityId,
        _period_code: &YYYYMM,
    ) -> Result<FinancialSummary, IncomeOutputError> {
        todo!("PgIncomeOutputRepository::get_financial_summary")
    }

    async fn get_cross_period_summary(
        &self,
        _consorcio_id: EntityId,
        _start_period: &YYYYMM,
        _end_period: &YYYYMM,
    ) -> Result<HashMap<String, FinancialSummary>, IncomeOutputError> {
        todo!("PgIncomeOutputRepository::get_cross_period_summary")
    }
}
