-- ============================================================================
-- Consorcio sub-entities: UFs, propietarios, periodos, governance
-- Depends on: consorcios (20260622000002)
-- ============================================================================

-- Enums
CREATE TYPE uf_status AS ENUM ('ACTIVE', 'INACTIVE');
CREATE TYPE period_status AS ENUM ('OPEN', 'CLOSED', 'ARCHIVED');

-- ─── Unidades Funcionales ───────────────────────────────────────────────────

CREATE TABLE unidades_funcionales (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    consorcio_id UUID NOT NULL REFERENCES consorcios(id),
    code VARCHAR(50) NOT NULL,
    percentage DECIMAL(5,2) NOT NULL CHECK (percentage >= 0 AND percentage <= 100),
    floor SMALLINT,
    apartment VARCHAR(20),
    current_owner_id UUID,
    current_tenant_id UUID,
    expense_exemptions JSONB NOT NULL DEFAULT '[]',
    status uf_status NOT NULL DEFAULT 'ACTIVE',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (consorcio_id, code)
);

CREATE INDEX idx_uf_consorcio_id ON unidades_funcionales(consorcio_id);
CREATE INDEX idx_uf_code ON unidades_funcionales(consorcio_id, code);
CREATE INDEX idx_uf_status ON unidades_funcionales(status) WHERE status = 'ACTIVE';

-- ─── Propietarios ────────────────────────────────────────────────────────────

CREATE TABLE propietarios (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    consorcio_id UUID NOT NULL REFERENCES consorcios(id),
    tax_id VARCHAR(20) NOT NULL,
    name VARCHAR(255) NOT NULL,
    email VARCHAR(255) NOT NULL,
    phone VARCHAR(50),
    iva_condition VARCHAR(20) NOT NULL CHECK (
        iva_condition IN ('RI', 'EXENTO', 'MONOTRIBUTISTA', 'CF', 'NO_RESPONSABLE')
    ),
    signature_hash VARCHAR(64),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (consorcio_id, tax_id)
);

CREATE INDEX idx_propietarios_consorcio_id ON propietarios(consorcio_id);
CREATE INDEX idx_propietarios_tax_id ON propietarios(consorcio_id, tax_id);
CREATE INDEX idx_propietarios_iva ON propietarios(consorcio_id, iva_condition);

-- Add foreign keys after both tables exist
ALTER TABLE unidades_funcionales
    ADD CONSTRAINT fk_uf_owner FOREIGN KEY (current_owner_id) REFERENCES propietarios(id),
    ADD CONSTRAINT fk_uf_tenant FOREIGN KEY (current_tenant_id) REFERENCES propietarios(id);

-- ─── Periodos ────────────────────────────────────────────────────────────────

CREATE TABLE periodos (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    consorcio_id UUID NOT NULL REFERENCES consorcios(id),
    code VARCHAR(6) NOT NULL,
    start_date DATE NOT NULL,
    end_date DATE NOT NULL,
    due_date DATE NOT NULL,
    status period_status NOT NULL DEFAULT 'OPEN',
    closed_at TIMESTAMPTZ,
    cuentas_rendidas_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (consorcio_id, code),
    CHECK (end_date > start_date),
    CHECK (due_date >= end_date)
);

CREATE INDEX idx_periodos_consorcio_id ON periodos(consorcio_id);
CREATE INDEX idx_periodos_code ON periodos(consorcio_id, code);
CREATE INDEX idx_periodos_status ON periodos(consorcio_id, status);
CREATE INDEX idx_periodos_open ON periodos(consorcio_id) WHERE status = 'OPEN';

-- ─── Reglamento de Propiedad Horizontal ──────────────────────────────────────

CREATE TABLE reglamentos (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    consorcio_id UUID NOT NULL REFERENCES consorcios(id),
    escritura_numero VARCHAR(100) NOT NULL,
    fecha_escritura DATE NOT NULL,
    escribano VARCHAR(255) NOT NULL,
    registro VARCHAR(100) NOT NULL,
    fecha_inscripcion DATE NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (fecha_inscripcion >= fecha_escritura)
);

CREATE INDEX idx_reglamentos_consorcio_id ON reglamentos(consorcio_id);

-- ─── Reglamento Modifications ────────────────────────────────────────────────

CREATE TABLE reglamento_modifications (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    consorcio_id UUID NOT NULL REFERENCES consorcios(id),
    reglamento_id UUID NOT NULL REFERENCES reglamentos(id),
    proposed_changes TEXT NOT NULL,
    votes_for INTEGER NOT NULL,
    total_units INTEGER NOT NULL,
    approved BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (votes_for <= total_units),
    CHECK (total_units > 0)
);

CREATE INDEX idx_reglamento_mod_consorcio ON reglamento_modifications(consorcio_id);
CREATE INDEX idx_reglamento_mod_reglamento ON reglamento_modifications(reglamento_id);

-- ─── Admin Changes ───────────────────────────────────────────────────────────

CREATE TABLE admin_changes (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    consorcio_id UUID NOT NULL REFERENCES consorcios(id),
    previous_admin VARCHAR(255) NOT NULL,
    new_admin VARCHAR(255) NOT NULL,
    change_date DATE NOT NULL,
    transfer_deadline DATE NOT NULL,
    transfer_completed_at TIMESTAMPTZ
);

CREATE INDEX idx_admin_changes_consorcio ON admin_changes(consorcio_id);

-- ─── Certificate Requests ────────────────────────────────────────────────────

CREATE TABLE certificate_requests (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    consorcio_id UUID NOT NULL REFERENCES consorcios(id),
    unit_id UUID NOT NULL REFERENCES unidades_funcionales(id),
    requested_at DATE NOT NULL,
    response_due DATE NOT NULL,
    responded_at TIMESTAMPTZ,
    certificado_id UUID
);

CREATE INDEX idx_cert_req_consorcio ON certificate_requests(consorcio_id);
CREATE INDEX idx_cert_req_unit ON certificate_requests(unit_id);

-- ─── Actas de Asamblea ──────────────────────────────────────────────────────

CREATE TABLE actas_asamblea (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    consorcio_id UUID NOT NULL REFERENCES consorcios(id),
    fecha DATE NOT NULL,
    orden_del_dia JSONB NOT NULL DEFAULT '[]',
    presentes JSONB NOT NULL DEFAULT '[]',
    decisiones JSONB NOT NULL DEFAULT '[]',
    firmas JSONB NOT NULL DEFAULT '[]',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_actas_consorcio ON actas_asamblea(consorcio_id);
CREATE INDEX idx_actas_fecha ON actas_asamblea(consorcio_id, fecha);

-- ─── Votaciones ─────────────────────────────────────────────────────────────

CREATE TABLE votaciones (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    acta_id UUID NOT NULL REFERENCES actas_asamblea(id),
    propuesta TEXT NOT NULL,
    votes_for_count INTEGER NOT NULL DEFAULT 0,
    votes_against_count INTEGER NOT NULL DEFAULT 0,
    votes_abstain_count INTEGER NOT NULL DEFAULT 0,
    votes_for_percentage_sum DECIMAL(7,2) NOT NULL DEFAULT 0,
    total_units INTEGER NOT NULL,
    total_percentage DECIMAL(5,2) NOT NULL,
    CHECK ((votes_for_count + votes_against_count + votes_abstain_count) <= total_units)
);

CREATE INDEX idx_votaciones_acta ON votaciones(acta_id);
