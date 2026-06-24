use std::collections::HashMap;
use std::sync::Arc;

use chrono::Utc;
use rust_decimal::Decimal;
use tracing::instrument;
use uuid::Uuid;

use crate::consorcio::domain::{UfStatus, UnidadFuncional, UnidadFuncionalRepository};
use crate::debt::domain::{
    CertStatus, CertificadoDeuda, CertificadoDeudaRepository, CompensatoryInterest,
    CompensatoryInterestRepository, DebtError, DistributionType, ExpenseAllocation,
    InterestTable, InterestTableRepository, Liquidacion, LiquidacionRepository,
    LiquidacionStatus, PeriodBreakdownItem, compute_current_balance, compute_equal_share,
    compute_percentage_share, compute_total_debt, effective_percentage_factor,
};
use crate::expenses::domain::{
    ApprovalStatus, ConceptRepository, Expense, ExpenseFilters, ExpenseRepository,
};
use crate::shared::types::{EntityId, Money, Percentage, YYYYMM};

// ─── ProrrateoEngine ─────────────────────────────────────────────────────────

/// The core prorrateo (allocation) algorithm.
///
/// Distributes a single expense's total cost across active unidades funcionales,
/// respecting exemptions for the given expense group.
pub struct ProrrateoEngine;

impl ProrrateoEngine {
    /// Distribute `total_cost` across active `units`, respecting exemptions for
    /// the given `expense_group`. When `expense_group` is `None`, no exemption
    /// logic is applied — every active unit participates proportionally by its
    /// raw percentage.
    ///
    /// Returns a map from `EntityId` (unit ID) to the allocated `Money` share.
    /// Exempt units receive `Money::zero()`. The sum of returned shares always
    /// equals `total_cost` (modulo rounding handled via largest-share adjustment).
    #[instrument(skip_all)]
    pub fn distribute(
        total_cost: Money,
        units: &[UnidadFuncional],
        expense_group: Option<&str>,
    ) -> Result<HashMap<EntityId, Money>, DebtError> {
        let mut shares: HashMap<EntityId, Money> = HashMap::new();

        let active_units: Vec<&UnidadFuncional> =
            units.iter().filter(|u| u.status == UfStatus::Active).collect();

        if active_units.is_empty() {
            return Ok(shares);
        }

        match expense_group {
            Some(group) => {
                Self::distribute_with_exemptions(&total_cost, &active_units, group, &mut shares)?;
            }
            None => {
                Self::distribute_proportional(&total_cost, &active_units, &mut shares)?;
            }
        }

        Ok(shares)
    }

    /// Proportional distribution accounting for per-unit exemptions on a
    /// specific expense group.
    fn distribute_with_exemptions(
        total_cost: &Money,
        active_units: &[&UnidadFuncional],
        group: &str,
        shares: &mut HashMap<EntityId, Money>,
    ) -> Result<(), DebtError> {
        let mut non_exempt: Vec<&UnidadFuncional> = Vec::new();
        let mut total_non_exempt_pct = Decimal::ZERO;

        for unit in active_units {
            let is_exempt = unit
                .expense_exemptions
                .iter()
                .any(|e| e.expense_group == group);
            if is_exempt {
                shares.insert(unit.id, Money::zero());
            } else {
                non_exempt.push(unit);
                total_non_exempt_pct += unit.percentage.value();
            }
        }

        if non_exempt.is_empty() || total_non_exempt_pct == Decimal::ZERO {
            return Ok(());
        }

        Self::allocate_and_normalize(total_cost, &non_exempt, total_non_exempt_pct, shares);
        Ok(())
    }

    /// Proportional distribution without exemptions — every active unit
    /// participates according to its raw percentage.
    fn distribute_proportional(
        total_cost: &Money,
        active_units: &[&UnidadFuncional],
        shares: &mut HashMap<EntityId, Money>,
    ) -> Result<(), DebtError> {
        let total_pct: Decimal = active_units.iter().map(|u| u.percentage.value()).sum();

        if total_pct == Decimal::ZERO {
            return Ok(());
        }

        Self::allocate_and_normalize(total_cost, active_units, total_pct, shares);
        Ok(())
    }

    /// Core allocation loop: for each unit in `pool`, compute its share via
    /// `effective_percentage_factor` and `compute_percentage_share`, then
    /// adjust the largest share by any rounding difference so that the sum of
    /// distributed amounts equals `total_cost` exactly.
    fn allocate_and_normalize(
        total_cost: &Money,
        pool: &[&UnidadFuncional],
        total_pool_pct: Decimal,
        shares: &mut HashMap<EntityId, Money>,
    ) {
        let mut total_distributed = Decimal::ZERO;
        let mut max_share = Decimal::ZERO;
        let mut max_unit_id = pool[0].id;

        for unit in pool {
            let factor =
                effective_percentage_factor(unit.percentage.value(), total_pool_pct);
            let effective_pct_value = factor * Decimal::ONE_HUNDRED;
            let effective_pct = Percentage::new(effective_pct_value.round_dp(2))
                .unwrap_or_else(|_| Percentage::new(Decimal::ZERO).unwrap());
            let share = compute_percentage_share(total_cost, &effective_pct);

            let share_amount = share.amount;
            shares.insert(unit.id, share);
            total_distributed += share_amount;

            if share_amount > max_share {
                max_share = share_amount;
                max_unit_id = unit.id;
            }
        }

        // Normalize: give the rounding difference to the unit with the largest share.
        let rounding_diff = total_cost.amount - total_distributed;
        if rounding_diff != Decimal::ZERO {
            if let Some(existing) = shares.get_mut(&max_unit_id) {
                existing.amount = (existing.amount + rounding_diff).round_dp(2);
            }
        }
    }

    /// Compute an equal share per unit across `num_units` non-exempt units.
    /// Delegates to the domain function `compute_equal_share`.
    pub fn distribute_equal(total_cost: &Money, num_units: u32) -> Money {
        compute_equal_share(total_cost, num_units)
    }
}

// ─── InterestCalculator ──────────────────────────────────────────────────────

/// Calculates punitive and compensatory interest for a liquidación.
pub struct InterestCalculator;

impl InterestCalculator {
    /// Compute punitive (moratory) interest on the previous balance using the
    /// applicable `InterestTable`. Returns `Money::zero()` when the balance is
    /// not positive (I8).
    #[instrument(skip_all)]
    pub fn calculate_punitive(
        previous_balance: &Money,
        interest_table: &InterestTable,
    ) -> Money {
        interest_table.compute_interest(previous_balance)
    }

    /// Compute compensatory interest on `total_unit_expenses` according to the
    /// per-unit `CompensatoryInterest` configuration (I9).
    #[instrument(skip_all)]
    pub fn calculate_compensatory(
        total_unit_expenses: &Money,
        config: &CompensatoryInterest,
    ) -> Money {
        config.compute_interest(total_unit_expenses)
    }
}

// ─── LiquidacionService ──────────────────────────────────────────────────────

/// Orchestrator that generates [`Liquidacion`] documents for one or all units
/// in a consorcio for a given fiscal period.
pub struct LiquidacionService {
    expense_repo: Arc<dyn ExpenseRepository>,
    concept_repo: Arc<dyn ConceptRepository>,
    uf_repo: Arc<dyn UnidadFuncionalRepository>,
    liquidacion_repo: Arc<dyn LiquidacionRepository>,
    interest_table_repo: Arc<dyn InterestTableRepository>,
    compensatory_interest_repo: Arc<dyn CompensatoryInterestRepository>,
    round_off_limit: Money,
}

impl LiquidacionService {
    /// Create a new `LiquidacionService` with all required repository
    /// dependencies and the consorcio-level `round_off_limit`.
    pub fn new(
        expense_repo: Arc<dyn ExpenseRepository>,
        concept_repo: Arc<dyn ConceptRepository>,
        uf_repo: Arc<dyn UnidadFuncionalRepository>,
        liquidacion_repo: Arc<dyn LiquidacionRepository>,
        interest_table_repo: Arc<dyn InterestTableRepository>,
        compensatory_interest_repo: Arc<dyn CompensatoryInterestRepository>,
        round_off_limit: Money,
    ) -> Self {
        Self {
            expense_repo,
            concept_repo,
            uf_repo,
            liquidacion_repo,
            interest_table_repo,
            compensatory_interest_repo,
            round_off_limit,
        }
    }

    /// Generate a single [`Liquidacion`] for one unit in the given period.
    ///
    /// Steps:
    /// 1. Load approved expenses for the period.
    /// 2. Load unidad funcional list with percentages.
    /// 3. Distribute expenses per unit via [`ProrrateoEngine`].
    /// 4. Load previous balance from the latest issued liquidación.
    /// 5. Calculate punitive and compensatory interest.
    /// 6. Compute `total_debt` and `current_balance` using domain helpers.
    /// 7. Create and persist the `Liquidacion` entity in DRAFT status.
    #[instrument(skip(self))]
    pub async fn generate_liquidacion(
        &self,
        consorcio_id: EntityId,
        period_code: &YYYYMM,
        unit_id: EntityId,
    ) -> Result<Liquidacion, DebtError> {
        let expenses = self.load_approved_expenses(period_code).await?;
        let concept_map = self.build_concept_group_map().await?;
        let units = self.load_active_units(consorcio_id).await?;

        let (breakdown, total_unit_expenses) = self
            .build_expense_breakdown_for_unit(
                &expenses,
                &concept_map,
                &units,
                unit_id,
            )
            .await?;

        let previous_balance = self
            .liquidacion_repo
            .find_previous_balance(consorcio_id, unit_id, period_code)
            .await?
            .unwrap_or_else(Money::zero);

        let punitive_interest = self
            .calculate_punitive_interest(consorcio_id, period_code, &previous_balance)
            .await?;

        let compensatory_interest = self
            .calculate_compensatory_interest(
                consorcio_id,
                period_code,
                unit_id,
                &total_unit_expenses,
            )
            .await?;

        let (total_debt, round_off) = compute_total_debt(
            &previous_balance,
            &total_unit_expenses,
            &punitive_interest,
            &compensatory_interest,
            &self.round_off_limit,
        )?;

        let payments_applied = Money::zero();
        let current_balance = compute_current_balance(&total_debt, &payments_applied);

        let now = Utc::now();

        let liquidacion = Liquidacion {
            id: Uuid::now_v7(),
            consorcio_id,
            period_code: period_code.clone(),
            unit_id,
            previous_balance,
            expenses_breakdown: breakdown,
            total_unit_expenses,
            compensatory_interest,
            punitive_interest,
            round_off,
            total_debt,
            payments_applied,
            current_balance,
            liquidacion_number: format!(
                "LC-{}-{}",
                period_code.as_str(),
                &unit_id.to_string()[..8]
            ),
            qr_code: String::new(),
            status: LiquidacionStatus::Draft,
            hash: Uuid::new_v4().to_string(),
            version: 0,
            generated_at: now,
            issued_at: None,
            created_at: now,
            tombstone: false,
        };

        liquidacion.validate_total_debt()?;
        liquidacion.validate_expenses_breakdown_sum()?;
        liquidacion.validate_current_balance()?;

        let saved = self.liquidacion_repo.save(&liquidacion).await?;
        Ok(saved)
    }

    /// Generate liquidaciones for every active unidad funcional in the
    /// consorcio for the given period.
    ///
    /// Loads shared data (expenses, concepts, units) once, then iterates
    /// over all active units to produce individual liquidaciones.
    #[instrument(skip(self))]
    pub async fn generate_for_all_units(
        &self,
        consorcio_id: EntityId,
        period_code: &YYYYMM,
    ) -> Result<Vec<Liquidacion>, DebtError> {
        let expenses = self.load_approved_expenses(period_code).await?;
        let concept_map = self.build_concept_group_map().await?;
        let units = self.load_active_units(consorcio_id).await?;

        let mut results = Vec::with_capacity(units.len());

        for unit in &units {
            let liquidacion = self
                .generate_liquidacion_for_unit(
                    consorcio_id,
                    period_code,
                    unit,
                    &expenses,
                    &concept_map,
                    &units,
                )
                .await?;
            results.push(liquidacion);
        }

        Ok(results)
    }

    // ─── private helpers ─────────────────────────────────────────────────

    /// Load all approved, non-deleted expenses for a period.
    async fn load_approved_expenses(
        &self,
        period_code: &YYYYMM,
    ) -> Result<Vec<Expense>, DebtError> {
        let filters = ExpenseFilters {
            period_code: Some(period_code.clone()),
            approval_status: Some(ApprovalStatus::Approved),
            include_deleted: false,
            ..Default::default()
        };
        self.expense_repo
            .list(&filters)
            .await
            .map_err(|e| DebtError::Internal(format!("expense_repo.list: {e}")))
    }

    /// Build a lookup map from concept ID to its group name (as String).
    async fn build_concept_group_map(&self) -> Result<HashMap<Uuid, String>, DebtError> {
        let concepts = self
            .concept_repo
            .list_all()
            .await
            .map_err(|e| DebtError::Internal(format!("concept_repo.list_all: {e}")))?;
        let map: HashMap<Uuid, String> = concepts
            .into_iter()
            .map(|c| (c.id, c.group.to_string()))
            .collect();
        Ok(map)
    }

    /// Load active unidades funcionales for a consorcio.
    async fn load_active_units(
        &self,
        consorcio_id: EntityId,
    ) -> Result<Vec<UnidadFuncional>, DebtError> {
        self.uf_repo
            .find_by_consorcio(consorcio_id)
            .await
            .map_err(|e| DebtError::Internal(format!("uf_repo.find_by_consorcio: {e}")))
    }

    /// Build the expense breakdown for a single unit: for each expense,
    /// determine its group, distribute via [`ProrrateoEngine`], and extract
    /// the relevant [`ExpenseAllocation`].
    async fn build_expense_breakdown_for_unit(
        &self,
        expenses: &[Expense],
        concept_map: &HashMap<Uuid, String>,
        units: &[UnidadFuncional],
        unit_id: EntityId,
    ) -> Result<(Vec<ExpenseAllocation>, Money), DebtError> {
        let mut breakdown = Vec::with_capacity(expenses.len());
        let mut total = Decimal::ZERO;

        for expense in expenses {
            let group = concept_map
                .get(&expense.concept_id)
                .cloned()
                .unwrap_or_default();

            let dist_map =
                ProrrateoEngine::distribute(expense.cost.clone(), units, Some(&group))?;

            let unit_share = dist_map
                .get(&unit_id)
                .cloned()
                .unwrap_or_else(Money::zero);

            let unit_share_amount = unit_share.amount;

            let unit_pct = units
                .iter()
                .find(|u| u.id == unit_id)
                .map(|u| u.percentage)
                .unwrap_or_else(|| Percentage::new(Decimal::ZERO).unwrap());

            let effective_pct = Self::compute_effective_percentage_for_unit(
                units,
                unit_id,
                &group,
                unit_pct,
            );

            breakdown.push(ExpenseAllocation {
                expense_id: expense.id,
                expense_group: group,
                description: expense.item.clone(),
                total_cost: expense.cost.clone(),
                distribution_type: DistributionType::Percentage,
                unit_percentage_applied: effective_pct,
                unit_share,
            });

            total += unit_share_amount;
        }

        let total_unit_expenses = Money::ars(total.round_dp(2));
        Ok((breakdown, total_unit_expenses))
    }

    /// Compute the effective [`Percentage`] that was applied to a unit given
    /// the exemption context for a specific expense group.
    fn compute_effective_percentage_for_unit(
        units: &[UnidadFuncional],
        unit_id: EntityId,
        group: &str,
        unit_raw_pct: Percentage,
    ) -> Percentage {
        let is_exempt = units
            .iter()
            .find(|u| u.id == unit_id)
            .map(|u| {
                u.expense_exemptions
                    .iter()
                    .any(|e| e.expense_group == group)
            })
            .unwrap_or(false);

        if is_exempt {
            return Percentage::new(Decimal::ZERO).unwrap();
        }

        let non_exempt_pct: Decimal = units
            .iter()
            .filter(|u| {
                u.status == UfStatus::Active
                    && !u
                        .expense_exemptions
                        .iter()
                        .any(|e| e.expense_group == group)
            })
            .map(|u| u.percentage.value())
            .sum();

        if non_exempt_pct == Decimal::ZERO {
            return Percentage::new(Decimal::ZERO).unwrap();
        }

        let factor = effective_percentage_factor(unit_raw_pct.value(), non_exempt_pct);
        let pct_value = (factor * Decimal::ONE_HUNDRED).round_dp(2);
        Percentage::new(pct_value).unwrap_or_else(|_| Percentage::new(Decimal::ZERO).unwrap())
    }

    /// Generate a single liquidación reusing pre-loaded data (for batch
    /// generation in `generate_for_all_units`).
    async fn generate_liquidacion_for_unit(
        &self,
        consorcio_id: EntityId,
        period_code: &YYYYMM,
        unit: &UnidadFuncional,
        expenses: &[Expense],
        concept_map: &HashMap<Uuid, String>,
        units: &[UnidadFuncional],
    ) -> Result<Liquidacion, DebtError> {
        let unit_id = unit.id;

        let (breakdown, total_unit_expenses) = self
            .build_expense_breakdown_for_unit(expenses, concept_map, units, unit_id)
            .await?;

        let previous_balance = self
            .liquidacion_repo
            .find_previous_balance(consorcio_id, unit_id, period_code)
            .await?
            .unwrap_or_else(Money::zero);

        let punitive_interest = self
            .calculate_punitive_interest(consorcio_id, period_code, &previous_balance)
            .await?;

        let compensatory_interest = self
            .calculate_compensatory_interest(
                consorcio_id,
                period_code,
                unit_id,
                &total_unit_expenses,
            )
            .await?;

        let (total_debt, round_off) = compute_total_debt(
            &previous_balance,
            &total_unit_expenses,
            &punitive_interest,
            &compensatory_interest,
            &self.round_off_limit,
        )?;

        let payments_applied = Money::zero();
        let current_balance = compute_current_balance(&total_debt, &payments_applied);

        let now = Utc::now();

        let liquidacion = Liquidacion {
            id: Uuid::now_v7(),
            consorcio_id,
            period_code: period_code.clone(),
            unit_id,
            previous_balance,
            expenses_breakdown: breakdown,
            total_unit_expenses,
            compensatory_interest,
            punitive_interest,
            round_off,
            total_debt,
            payments_applied,
            current_balance,
            liquidacion_number: format!(
                "LC-{}-{}",
                period_code.as_str(),
                &unit_id.to_string()[..8]
            ),
            qr_code: String::new(),
            status: LiquidacionStatus::Draft,
            hash: Uuid::new_v4().to_string(),
            version: 0,
            generated_at: now,
            issued_at: None,
            created_at: now,
            tombstone: false,
        };

        liquidacion.validate_total_debt()?;
        liquidacion.validate_expenses_breakdown_sum()?;
        liquidacion.validate_current_balance()?;

        let saved = self.liquidacion_repo.save(&liquidacion).await?;
        Ok(saved)
    }

    /// Compute punitive interest for a consorcio in a given period.
    /// Returns `Money::zero()` if no interest table is configured or the
    /// previous balance is not positive.
    async fn calculate_punitive_interest(
        &self,
        consorcio_id: EntityId,
        period_code: &YYYYMM,
        previous_balance: &Money,
    ) -> Result<Money, DebtError> {
        if !previous_balance.is_positive() {
            return Ok(Money::zero());
        }

        let table = self
            .interest_table_repo
            .find_effective_rate(consorcio_id, period_code)
            .await
            .map_err(|e| DebtError::Internal(format!("interest_table_repo: {e}")))?;

        match table {
            Some(t) => Ok(InterestCalculator::calculate_punitive(previous_balance, &t)),
            None => Ok(Money::zero()),
        }
    }

    /// Compute compensatory interest for one unit.
    /// Returns `Money::zero()` if no compensatory config exists or the
    /// total unit expenses are not positive.
    async fn calculate_compensatory_interest(
        &self,
        consorcio_id: EntityId,
        period_code: &YYYYMM,
        unit_id: EntityId,
        total_unit_expenses: &Money,
    ) -> Result<Money, DebtError> {
        if !total_unit_expenses.is_positive() {
            return Ok(Money::zero());
        }

        let config = self
            .compensatory_interest_repo
            .find_by_unit_and_period(consorcio_id, unit_id, period_code)
            .await
            .map_err(|e| DebtError::Internal(format!("compensatory_interest_repo: {e}")))?;

        match config {
            Some(c) => Ok(InterestCalculator::calculate_compensatory(total_unit_expenses, &c)),
            None => Ok(Money::zero()),
        }
    }
}

// ─── CertificadoDeudaService ─────────────────────────────────────────────────

/// Generates [`CertificadoDeuda`] documents that can serve as executive titles
/// under CCC Art. 2048 ¶4.
pub struct CertificadoDeudaService {
    liquidacion_repo: Arc<dyn LiquidacionRepository>,
    certificado_repo: Arc<dyn CertificadoDeudaRepository>,
    /// Minimum debt amount required for a certificado to qualify as an
    /// executive title. Below this threshold the certificado is still issued
    /// but `is_executive_title` remains `false`.
    min_executive_amount: Money,
}

impl CertificadoDeudaService {
    /// Create a new `CertificadoDeudaService`.
    pub fn new(
        liquidacion_repo: Arc<dyn LiquidacionRepository>,
        certificado_repo: Arc<dyn CertificadoDeudaRepository>,
        min_executive_amount: Money,
    ) -> Self {
        Self {
            liquidacion_repo,
            certificado_repo,
            min_executive_amount,
        }
    }

    /// Generate a debt certificate from a liquidación.
    ///
    /// Steps:
    /// 1. Load the source liquidación.
    /// 2. Validate that the liquidación is in ISSUED status.
    /// 3. Build period breakdown and executive title metadata.
    /// 4. Determine if the debt meets the minimum amount for executive action.
    /// 5. Create and persist the `CertificadoDeuda`.
    #[instrument(skip(self))]
    pub async fn generate_certificado(
        &self,
        consorcio_id: EntityId,
        unit_id: EntityId,
        liquidacion_id: EntityId,
        administrator_signature: String,
        consejo_approval: Option<String>,
    ) -> Result<CertificadoDeuda, DebtError> {
        let liquidacion = self
            .liquidacion_repo
            .find_by_id(liquidacion_id)
            .await?
            .ok_or_else(|| {
                DebtError::NotFound(format!("Liquidacion {liquidacion_id} not found"))
            })?;

        if liquidacion.consorcio_id != consorcio_id {
            return Err(DebtError::Validation(format!(
                "Liquidacion {liquidacion_id} does not belong to consorcio {consorcio_id}"
            )));
        }

        if liquidacion.unit_id != unit_id {
            return Err(DebtError::Validation(format!(
                "Liquidacion {liquidacion_id} does not belong to unit {unit_id}"
            )));
        }

        if liquidacion.status != LiquidacionStatus::Issued {
            return Err(DebtError::Validation(
                "Only ISSUED liquidaciones can be certified".into(),
            ));
        }

        if !liquidacion.total_debt.is_positive() {
            return Err(DebtError::UnitInCredit);
        }

        let issue_date = Utc::now().date_naive();
        let expires_at = CertificadoDeuda::compute_expiry(issue_date);

        let consejo_required = consejo_approval.is_some();

        let is_executive_title = administrator_signature.trim().len() > 0
            && liquidacion.total_debt.amount >= self.min_executive_amount.amount;

        let period_breakdown = vec![PeriodBreakdownItem {
            period_code: liquidacion.period_code.clone(),
            amount: liquidacion.total_debt.clone(),
        }];

        let mut certificado = CertificadoDeuda {
            id: Uuid::now_v7(),
            consorcio_id,
            unit_id,
            total_debt: liquidacion.total_debt.clone(),
            period_breakdown,
            issue_date,
            expires_at,
            administrator_signature,
            consejo_approval,
            status: CertStatus::Vigente,
            is_executive_title,
            consejo_required,
            source_liquidacion_hashes: vec![liquidacion.hash.clone()],
            hash: String::new(),
        };

        certificado.hash = Self::compute_cert_hash(&certificado);

        let saved = self.certificado_repo.save(&certificado).await?;
        Ok(saved)
    }

    /// Compute a deterministic hash for a certificado (placeholder using a
    /// canonical JSON representation in production).
    fn compute_cert_hash(cert: &CertificadoDeuda) -> String {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        hasher.update(cert.id.as_bytes());
        hasher.update(cert.consorcio_id.as_bytes());
        hasher.update(cert.unit_id.as_bytes());
        hasher.update(cert.total_debt.amount.to_string().as_bytes());
        hasher.update(cert.issue_date.format("%Y-%m-%d").to_string().as_bytes());
        hasher.update(cert.administrator_signature.as_bytes());
        if let Some(ref a) = cert.consejo_approval {
            hasher.update(a.as_bytes());
        }
        hasher.update(cert.is_executive_title.to_string().as_bytes());
        for lh in &cert.source_liquidacion_hashes {
            hasher.update(lh.as_bytes());
        }
        hex::encode(hasher.finalize())
    }
}

// ─── Unit Tests ──────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::consorcio::domain::Exemption;
    use rust_decimal_macros::dec;

    fn make_unit(
        id: Uuid,
        percentage: Decimal,
        status: UfStatus,
        exemptions: Vec<Exemption>,
    ) -> UnidadFuncional {
        UnidadFuncional {
            id,
            consorcio_id: Uuid::now_v7(),
            code: crate::consorcio::domain::UfCode::new(format!("UF-{id}"))
                .unwrap_or_else(|_| crate::consorcio::domain::UfCode::new("UF-0".into()).unwrap()),
            percentage: Percentage::new(percentage).unwrap(),
            floor: None,
            apartment: None,
            current_owner_id: None,
            current_tenant_id: None,
            expense_exemptions: exemptions,
            status,
        }
    }

    fn exemption(group: &str) -> Exemption {
        Exemption::new(group.into(), "test exemption".into()).unwrap()
    }

    // ─── ProrrateoEngine ─────────────────────────────────────────────────

    #[test]
    fn distribute_empty_units() {
        let result = ProrrateoEngine::distribute(
            Money::ars(dec!(1000)),
            &[],
            None,
        )
        .unwrap();
        assert!(result.is_empty());
    }

    #[test]
    fn distribute_single_unit_no_exemptions() {
        let u1 = make_unit(Uuid::now_v7(), dec!(100), UfStatus::Active, vec![]);
        let result = ProrrateoEngine::distribute(
            Money::ars(dec!(1000)),
            &[u1.clone()],
            None,
        )
        .unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[&u1.id].amount, dec!(1000));
    }

    #[test]
    fn distribute_two_units_proportional() {
        let u1 = make_unit(Uuid::now_v7(), dec!(40), UfStatus::Active, vec![]);
        let u2 = make_unit(Uuid::now_v7(), dec!(60), UfStatus::Active, vec![]);
        let result = ProrrateoEngine::distribute(
            Money::ars(dec!(1000)),
            &[u1.clone(), u2.clone()],
            None,
        )
        .unwrap();
        assert_eq!(result.len(), 2);
        assert_eq!(result[&u1.id].amount, dec!(400));
        assert_eq!(result[&u2.id].amount, dec!(600));
    }

    #[test]
    fn distribute_skips_inactive_units() {
        let u1 = make_unit(Uuid::now_v7(), dec!(100), UfStatus::Active, vec![]);
        let u2 = make_unit(Uuid::now_v7(), dec!(100), UfStatus::Inactive, vec![]);
        let result = ProrrateoEngine::distribute(
            Money::ars(dec!(1000)),
            &[u1.clone(), u2],
            None,
        )
        .unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[&u1.id].amount, dec!(1000));
    }

    #[test]
    fn distribute_with_exemptions_exempt_unit_gets_zero() {
        let u1 = make_unit(
            Uuid::now_v7(),
            dec!(50),
            UfStatus::Active,
            vec![exemption("SERVICIOS")],
        );
        let u2 = make_unit(Uuid::now_v7(), dec!(50), UfStatus::Active, vec![]);
        let result = ProrrateoEngine::distribute(
            Money::ars(dec!(1000)),
            &[u1.clone(), u2.clone()],
            Some("SERVICIOS"),
        )
        .unwrap();
        assert_eq!(result[&u1.id].amount, dec!(0));
        assert_eq!(result[&u2.id].amount, dec!(1000));
    }

    #[test]
    fn distribute_exemption_only_applies_to_specified_group() {
        let u1 = make_unit(
            Uuid::now_v7(),
            dec!(50),
            UfStatus::Active,
            vec![exemption("SERVICIOS")],
        );
        let u2 = make_unit(Uuid::now_v7(), dec!(50), UfStatus::Active, vec![]);
        let result = ProrrateoEngine::distribute(
            Money::ars(dec!(1000)),
            &[u1.clone(), u2.clone()],
            Some("MANTENIMIENTO"),
        )
        .unwrap();
        assert_eq!(result[&u1.id].amount, dec!(500));
        assert_eq!(result[&u2.id].amount, dec!(500));
    }

    #[test]
    fn distribute_normalizes_rounding() {
        let u1 = make_unit(Uuid::now_v7(), dec!(33.33), UfStatus::Active, vec![]);
        let u2 = make_unit(Uuid::now_v7(), dec!(33.33), UfStatus::Active, vec![]);
        let u3 = make_unit(Uuid::now_v7(), dec!(33.34), UfStatus::Active, vec![]);
        let result = ProrrateoEngine::distribute(
            Money::ars(dec!(1000)),
            &[u1.clone(), u2.clone(), u3.clone()],
            None,
        )
        .unwrap();
        let sum: Decimal = result.values().map(|v| v.amount).sum();
        assert_eq!(sum, dec!(1000));
    }

    #[test]
    fn distribute_all_units_exempt_returns_zeroes() {
        let u1 = make_unit(
            Uuid::now_v7(),
            dec!(50),
            UfStatus::Active,
            vec![exemption("SERVICIOS")],
        );
        let u2 = make_unit(
            Uuid::now_v7(),
            dec!(50),
            UfStatus::Active,
            vec![exemption("SERVICIOS")],
        );
        let result = ProrrateoEngine::distribute(
            Money::ars(dec!(1000)),
            &[u1, u2],
            Some("SERVICIOS"),
        )
        .unwrap();
        for (_, amount) in &result {
            assert_eq!(amount.amount, dec!(0));
        }
    }

    // ─── InterestCalculator ──────────────────────────────────────────────

    #[test]
    fn punitive_interest_on_positive_balance() {
        let table = InterestTable {
            id: Uuid::now_v7(),
            consorcio_id: Uuid::now_v7(),
            period_code: YYYYMM::new("202601".into()).unwrap(),
            annual_percentage: Percentage::new(dec!(60)).unwrap(),
            created_at: Utc::now(),
            created_by: Uuid::now_v7(),
        };
        let balance = Money::ars(dec!(10000));
        let result = InterestCalculator::calculate_punitive(&balance, &table);
        // monthly rate = 60/12 = 5%; interest = 10000 * 5 / 100 = 500
        assert_eq!(result.amount, dec!(500));
    }

    #[test]
    fn punitive_interest_zero_when_balance_zero() {
        let table = InterestTable {
            id: Uuid::now_v7(),
            consorcio_id: Uuid::now_v7(),
            period_code: YYYYMM::new("202601".into()).unwrap(),
            annual_percentage: Percentage::new(dec!(60)).unwrap(),
            created_at: Utc::now(),
            created_by: Uuid::now_v7(),
        };
        let balance = Money::zero();
        let result = InterestCalculator::calculate_punitive(&balance, &table);
        assert_eq!(result.amount, dec!(0));
    }

    #[test]
    fn punitive_interest_zero_when_balance_negative() {
        let table = InterestTable {
            id: Uuid::now_v7(),
            consorcio_id: Uuid::now_v7(),
            period_code: YYYYMM::new("202601".into()).unwrap(),
            annual_percentage: Percentage::new(dec!(60)).unwrap(),
            created_at: Utc::now(),
            created_by: Uuid::now_v7(),
        };
        let balance = Money::ars(dec!(-500));
        let result = InterestCalculator::calculate_punitive(&balance, &table);
        assert_eq!(result.amount, dec!(0));
    }

    #[test]
    fn compensatory_interest_computation() {
        let config = CompensatoryInterest {
            id: Uuid::now_v7(),
            consorcio_id: Uuid::now_v7(),
            period_code: YYYYMM::new("202601".into()).unwrap(),
            unit_id: Uuid::now_v7(),
            percentage: Percentage::new(dec!(3)).unwrap(),
            description: "test".into(),
            comments: None,
            created_at: Utc::now(),
            created_by: Uuid::now_v7(),
        };
        let expenses = Money::ars(dec!(50000));
        let result = InterestCalculator::calculate_compensatory(&expenses, &config);
        // 50000 * 3 / 100 = 1500
        assert_eq!(result.amount, dec!(1500));
    }

    #[test]
    fn compensatory_interest_zero_percentage() {
        let config = CompensatoryInterest {
            id: Uuid::now_v7(),
            consorcio_id: Uuid::now_v7(),
            period_code: YYYYMM::new("202601".into()).unwrap(),
            unit_id: Uuid::now_v7(),
            percentage: Percentage::new(dec!(0)).unwrap(),
            description: "test".into(),
            comments: None,
            created_at: Utc::now(),
            created_by: Uuid::now_v7(),
        };
        let expenses = Money::ars(dec!(50000));
        let result = InterestCalculator::calculate_compensatory(&expenses, &config);
        assert_eq!(result.amount, dec!(0));
    }

    // ─── ProrrateoEngine::distribute_equal ───────────────────────────────

    #[test]
    fn distribute_equal_basic() {
        let share = ProrrateoEngine::distribute_equal(&Money::ars(dec!(1000)), 4);
        assert_eq!(share.amount, dec!(250));
    }

    #[test]
    fn distribute_equal_zero_units() {
        let share = ProrrateoEngine::distribute_equal(&Money::ars(dec!(1000)), 0);
        assert_eq!(share.amount, dec!(0));
    }

    #[test]
    fn distribute_equal_rounding() {
        let share = ProrrateoEngine::distribute_equal(&Money::ars(dec!(1000)), 3);
        // 1000/3 ≈ 333.33, rounded to 2dp = 333.33
        assert_eq!(share.amount, dec!(333.33));
    }
}
