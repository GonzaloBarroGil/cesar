-- ============================================================================
-- Debt module: liquidaciones, allocations, interest, certificados
-- Depends on: consorcios (20260622000002), periodos (20260713000003),
--             unidades_funcionales (20260713000003), expenses (20260713000004)
-- ============================================================================

-- Enums
CREATE TYPE liquidacion_status AS ENUM ('DRAFT', 'ISSUED', 'SETTLED', 'CANCELLED');
CREATE TYPE distribution_type AS ENUM ('PERCENTAGE', 'EQUAL', 'INDIVIDUAL');
CREATE TYPE cert_status AS ENUM ('VIGENTE', 'VENCIDO', 'EJECUTADO');

-- ─── Liquidaciones ───────────────────────────────────────────────────────────

CREATE TABLE liquidaciones (
    id UUID NOT NULL,
    version INTEGER NOT NULL,
    consorcio_id UUID NOT NULL REFERENCES consorcios(id),
    period_code VARCHAR(6) NOT NULL,
    unit_id UUID NOT NULL REFERENCES unidades_funcionales(id),
    previous_balance_cents BIGINT NOT NULL DEFAULT 0,
    total_unit_expenses_cents BIGINT NOT NULL DEFAULT 0,
    compensatory_interest_cents BIGINT NOT NULL DEFAULT 0,
    punitive_interest_cents BIGINT NOT NULL DEFAULT 0,
    round_off_cents BIGINT NOT NULL DEFAULT 0,
    total_debt_cents BIGINT NOT NULL,
    payments_applied_cents BIGINT NOT NULL DEFAULT 0,
    current_balance_cents BIGINT NOT NULL,
    liquidacion_number VARCHAR(50) NOT NULL,
    qr_code TEXT NOT NULL DEFAULT '',
    status liquidacion_status NOT NULL DEFAULT 'DRAFT',
    hash VARCHAR(64) NOT NULL,
    generated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    issued_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    tombstone BOOLEAN NOT NULL DEFAULT FALSE,

    PRIMARY KEY (id, version),
    UNIQUE (consorcio_id, period_code, unit_id, version)
);

CREATE INDEX idx_liquidaciones_consorcio ON liquidaciones(consorcio_id);
CREATE INDEX idx_liquidaciones_period ON liquidaciones(consorcio_id, period_code);
CREATE INDEX idx_liquidaciones_unit ON liquidaciones(consorcio_id, unit_id);
CREATE INDEX idx_liquidaciones_status ON liquidaciones(consorcio_id, status);
CREATE INDEX idx_liquidaciones_period_unit ON liquidaciones(consorcio_id, period_code, unit_id);

-- ─── Expense Allocations ─────────────────────────────────────────────────────

CREATE TABLE expense_allocations (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    liquidacion_id UUID NOT NULL,
    expense_id UUID NOT NULL,
    expense_group VARCHAR(100) NOT NULL,
    description TEXT NOT NULL,
    total_cost_cents BIGINT NOT NULL,
    distribution_type distribution_type NOT NULL DEFAULT 'PERCENTAGE',
    unit_percentage_applied DECIMAL(5,2) NOT NULL CHECK (unit_percentage_applied >= 0 AND unit_percentage_applied <= 100),
    unit_share_cents BIGINT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_exp_alloc_liquidacion ON expense_allocations(liquidacion_id);
CREATE INDEX idx_exp_alloc_expense ON expense_allocations(expense_id);

-- ─── Interest Tables ─────────────────────────────────────────────────────────

CREATE TABLE interest_tables (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    consorcio_id UUID NOT NULL REFERENCES consorcios(id),
    period_code VARCHAR(6) NOT NULL,
    annual_percentage DECIMAL(5,2) NOT NULL CHECK (annual_percentage >= 0 AND annual_percentage <= 100),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    created_by UUID NOT NULL,
    UNIQUE (consorcio_id, period_code)
);

CREATE INDEX idx_interest_tables_consorcio ON interest_tables(consorcio_id);
CREATE INDEX idx_interest_tables_period ON interest_tables(consorcio_id, period_code);

-- ─── Compensatory Interests ──────────────────────────────────────────────────

CREATE TABLE compensatory_interests (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    consorcio_id UUID NOT NULL REFERENCES consorcios(id),
    period_code VARCHAR(6) NOT NULL,
    unit_id UUID NOT NULL REFERENCES unidades_funcionales(id),
    percentage DECIMAL(5,2) NOT NULL CHECK (percentage >= 0 AND percentage <= 100),
    description TEXT NOT NULL,
    comments TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    created_by UUID NOT NULL,
    UNIQUE (consorcio_id, period_code, unit_id)
);

CREATE INDEX idx_comp_int_consorcio ON compensatory_interests(consorcio_id);
CREATE INDEX idx_comp_int_period ON compensatory_interests(consorcio_id, period_code);
CREATE INDEX idx_comp_int_unit ON compensatory_interests(consorcio_id, unit_id);

-- ─── Certificados de Deuda ───────────────────────────────────────────────────

CREATE TABLE certificados_deuda (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    consorcio_id UUID NOT NULL REFERENCES consorcios(id),
    unit_id UUID NOT NULL REFERENCES unidades_funcionales(id),
    total_debt_cents BIGINT NOT NULL,
    period_breakdown JSONB NOT NULL DEFAULT '[]',
    issue_date DATE NOT NULL,
    expires_at DATE NOT NULL,
    administrator_signature VARCHAR(255) NOT NULL,
    consejo_approval VARCHAR(255),
    status cert_status NOT NULL DEFAULT 'VIGENTE',
    is_executive_title BOOLEAN NOT NULL DEFAULT FALSE,
    consejo_required BOOLEAN NOT NULL DEFAULT FALSE,
    source_liquidacion_hashes JSONB NOT NULL DEFAULT '[]',
    hash VARCHAR(64) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_cert_deuda_consorcio ON certificados_deuda(consorcio_id);
CREATE INDEX idx_cert_deuda_unit ON certificados_deuda(consorcio_id, unit_id);
CREATE INDEX idx_cert_deuda_status ON certificados_deuda(status) WHERE status = 'VIGENTE';
