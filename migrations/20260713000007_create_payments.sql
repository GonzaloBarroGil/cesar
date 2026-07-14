-- ============================================================================
-- Payments module: payments, payment_history
-- Depends on: consorcios (20260622000002), unidades_funcionales (20260713000003),
--             liquidaciones (20260713000006), recibos (20260713000005)
-- ============================================================================

-- Enums
CREATE TYPE payment_method AS ENUM ('CASH', 'TRANSFER', 'DEPOSIT', 'MERCADOPAGO', 'OTHER');
CREATE TYPE payment_status AS ENUM ('ACTIVE', 'REVERSED');

-- ─── Payments ────────────────────────────────────────────────────────────────

CREATE TABLE payments (
    id UUID NOT NULL,
    version INTEGER NOT NULL,
    consorcio_id UUID NOT NULL REFERENCES consorcios(id),
    unit_id UUID NOT NULL REFERENCES unidades_funcionales(id),
    period_code VARCHAR(6) NOT NULL,
    payment_date DATE NOT NULL,
    amount_cents BIGINT NOT NULL CHECK (amount_cents > 0),
    method payment_method NOT NULL,
    has_voucher BOOLEAN NOT NULL DEFAULT FALSE,
    voucher_ref VARCHAR(100),
    recibo_id UUID,
    notes TEXT,
    status payment_status NOT NULL DEFAULT 'ACTIVE',
    reversed_from UUID,
    hash VARCHAR(64) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    created_by UUID NOT NULL,
    tombstone BOOLEAN NOT NULL DEFAULT FALSE,

    PRIMARY KEY (id, version)
);

CREATE INDEX idx_payments_consorcio ON payments(consorcio_id);
CREATE INDEX idx_payments_unit ON payments(consorcio_id, unit_id);
CREATE INDEX idx_payments_period ON payments(consorcio_id, period_code);
CREATE INDEX idx_payments_status ON payments(consorcio_id, status);
CREATE INDEX idx_payments_active ON payments(consorcio_id) WHERE status = 'ACTIVE' AND tombstone = FALSE;
CREATE INDEX idx_payments_recibo ON payments(recibo_id) WHERE recibo_id IS NOT NULL;
CREATE INDEX idx_payments_reversed_from ON payments(reversed_from) WHERE reversed_from IS NOT NULL;
CREATE INDEX idx_payments_date ON payments(consorcio_id, payment_date);

-- ─── Payment History (audit trail) ───────────────────────────────────────────

CREATE TABLE payment_history (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    payment_id UUID NOT NULL,
    action VARCHAR(50) NOT NULL,
    previous_status payment_status,
    new_status payment_status,
    changed_by UUID,
    change_reason TEXT,
    snapshot JSONB,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_payment_history_payment ON payment_history(payment_id);
CREATE INDEX idx_payment_history_timestamp ON payment_history(payment_id, created_at);
