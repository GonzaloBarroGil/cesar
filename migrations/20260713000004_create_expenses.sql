-- ============================================================================
-- Expenses module: concepts, categories, providers, expenses
-- Depends on: consorcios (20260622000002), periodos (20260713000003)
-- ============================================================================

-- Enums
CREATE TYPE concept_group AS ENUM (
    'SERVICIOS',
    'MANTENIMIENTO',
    'PERSONAL',
    'IMPUESTOS',
    'SEGUROS',
    'OTROS'
);

CREATE TYPE expense_type AS ENUM (
    'ORDINARIA',
    'EXTRAORDINARIA'
);

CREATE TYPE approval_status AS ENUM (
    'PENDING',
    'APPROVED',
    'REJECTED'
);

CREATE TYPE provider_type AS ENUM (
    'INDIVIDUAL',
    'COMPANY'
);

-- ─── Concepts ────────────────────────────────────────────────────────────────

CREATE TABLE concepts (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    name VARCHAR(255) NOT NULL,
    "group" concept_group NOT NULL,
    UNIQUE (name, "group")
);

CREATE INDEX idx_concepts_group ON concepts("group");

-- ─── Categories ──────────────────────────────────────────────────────────────

CREATE TABLE categories (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    name VARCHAR(255) NOT NULL UNIQUE,
    default_concept_id UUID REFERENCES concepts(id)
);

-- ─── Providers ───────────────────────────────────────────────────────────────

CREATE TABLE providers (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    cuit VARCHAR(11) NOT NULL UNIQUE,
    name VARCHAR(255) NOT NULL,
    iva_condition VARCHAR(20) NOT NULL CHECK (
        iva_condition IN ('RI', 'EXENTO', 'MONOTRIBUTISTA', 'CF', 'NO_RESPONSABLE')
    ),
    provider_type provider_type NOT NULL,
    contact_email VARCHAR(255),
    contact_phone VARCHAR(50),
    tombstone BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_providers_cuit ON providers(cuit);
CREATE INDEX idx_providers_active ON providers(id) WHERE tombstone = FALSE;

-- ─── Expenses (append-only with hash chain) ──────────────────────────────────

CREATE TABLE expenses (
    id UUID NOT NULL,
    version INTEGER NOT NULL,
    consorcio_id UUID NOT NULL REFERENCES consorcios(id),
    period_code VARCHAR(6) NOT NULL,
    category_id UUID NOT NULL REFERENCES categories(id),
    concept_id UUID NOT NULL REFERENCES concepts(id),
    item TEXT NOT NULL,
    term SMALLINT NOT NULL CHECK (term >= 1),
    total_terms SMALLINT NOT NULL CHECK (total_terms >= 1),
    provider_id UUID NOT NULL REFERENCES providers(id),
    invoice_id UUID,
    cost_cents BIGINT NOT NULL CHECK (cost_cents > 0),
    currency VARCHAR(3) NOT NULL DEFAULT 'ARS',
    expense_type expense_type NOT NULL,
    approval_status approval_status NOT NULL,
    hash VARCHAR(64) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    created_by UUID NOT NULL,
    tombstone BOOLEAN NOT NULL DEFAULT FALSE,
    PRIMARY KEY (id, version),
    CHECK (term <= total_terms)
);

CREATE INDEX idx_expenses_consorcio ON expenses(consorcio_id);
CREATE INDEX idx_expenses_period ON expenses(consorcio_id, period_code);
CREATE INDEX idx_expenses_category ON expenses(category_id);
CREATE INDEX idx_expenses_concept ON expenses(concept_id);
CREATE INDEX idx_expenses_provider ON expenses(provider_id);
CREATE INDEX idx_expenses_invoice ON expenses(invoice_id) WHERE invoice_id IS NOT NULL;
CREATE INDEX idx_expenses_status ON expenses(approval_status);
CREATE INDEX idx_expenses_tombstone ON expenses(tombstone) WHERE tombstone = FALSE;
CREATE INDEX idx_expenses_latest ON expenses(id, version DESC);
