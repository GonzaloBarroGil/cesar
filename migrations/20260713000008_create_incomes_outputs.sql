-- ============================================================================
-- Incomes/Outputs module: cash movement entries
-- Depends on: consorcios (20260622000002), periodos (20260713000003),
--             invoices (20260713000005), recibos (20260713000005)
-- ============================================================================

-- Enums
CREATE TYPE io_direction AS ENUM ('INCOME', 'OUTPUT');

CREATE TYPE io_subtype AS ENUM (
    'INCOME_RENT',
    'INCOME_ON_DEMAND_SERVICE',
    'INCOME_INSURANCE',
    'INCOME_EXTRAORDINARY_CONTRIBUTION',
    'INCOME_OTHER',
    'OUTPUT_SALARY_TEMP',
    'OUTPUT_INVESTMENT_TEMP',
    'OUTPUT_LEGAL_TEMP',
    'OUTPUT_OTHER'
);

CREATE TYPE io_status AS ENUM ('ACTIVE', 'CANCELLED');

-- ─── Incomes / Outputs ───────────────────────────────────────────────────────

CREATE TABLE incomes_outputs (
    id UUID NOT NULL,
    version INTEGER NOT NULL,
    consorcio_id UUID NOT NULL REFERENCES consorcios(id),
    period_code VARCHAR(6) NOT NULL,
    direction io_direction NOT NULL,
    sub_type io_subtype NOT NULL,
    date DATE NOT NULL,
    amount_cents BIGINT NOT NULL CHECK (amount_cents > 0),
    description TEXT NOT NULL,
    invoice_id UUID,
    recibo_id UUID,
    tags JSONB NOT NULL DEFAULT '[]',
    status io_status NOT NULL DEFAULT 'ACTIVE',
    hash VARCHAR(64) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    created_by UUID NOT NULL,
    tombstone BOOLEAN NOT NULL DEFAULT FALSE,

    PRIMARY KEY (id, version)
);

CREATE INDEX idx_io_consorcio ON incomes_outputs(consorcio_id);
CREATE INDEX idx_io_period ON incomes_outputs(consorcio_id, period_code);
CREATE INDEX idx_io_direction ON incomes_outputs(consorcio_id, direction);
CREATE INDEX idx_io_subtype ON incomes_outputs(consorcio_id, sub_type);
CREATE INDEX idx_io_date ON incomes_outputs(consorcio_id, date);
CREATE INDEX idx_io_active ON incomes_outputs(consorcio_id) WHERE status = 'ACTIVE' AND tombstone = FALSE;
CREATE INDEX idx_io_invoice ON incomes_outputs(invoice_id) WHERE invoice_id IS NOT NULL;
CREATE INDEX idx_io_recibo ON incomes_outputs(recibo_id) WHERE recibo_id IS NOT NULL;
